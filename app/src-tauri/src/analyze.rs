//! 드라이브마다 가장 최근 기록을 견줘 중복, 큰 파일, 한 곳에만 있는 파일을 찾는다.
//! 크기와 해시가 같으면 이름이 달라도 같은 파일로 본다. 해시가 없거나 해시만으로 모자란 형식은 이름, 크기, 수정일이 모두 같아야 한다.
//! 해시가 서로 다르면 나머지가 같아도 다른 파일이다. 폴더의 해시는 안에 든 것들의 이름과 해시로 만든다.
use crate::prints::{self, Print};
use crate::{e2s, rows, Res};
use rusqlite::Connection;
use std::collections::{HashMap, HashSet};
use std::ops::Range;

pub const DATE_TOLERANCE: i64 = 2; // 디스크 형식에 따라 수정일이 2초 단위로 저장된다.
pub const ROOT: u32 = u32::MAX;

pub struct Drive {
    pub scan: i64,
    pub id: i64,
    pub uuid: String,
    pub name: String,
    pub at: i64,
    pub total: i64,
    pub used: i64,
    pub range: Range<usize>,
}

pub struct Item {
    pub drive: usize,
    pub id: i64,
    pub parent: i64,
    pub name: String,
    pub kind: i64,
    pub size: i64,
    pub files: i64,
    pub mtime: i64,
    pub blocked: bool,
    pub print: Option<Print>,
    /// 크기와 해시만으로 같은지 알 수 있다.
    sure: bool,
}

pub struct Analysis {
    pub drives: Vec<Drive>,
    pub items: Vec<Item>,
    pub up: Vec<u32>,
    /// 같은 것끼리 묶은 항목 번호. 둘 이상인 것만 있다.
    pub groups: Vec<Vec<u32>>,
    of: Vec<u32>,
    /// 이름과 크기가 같은 것끼리 묶은 항목 번호. 수정일이나 해시는 다를 수 있다.
    alike: Vec<Vec<u32>>,
    alike_of: Vec<u32>,
    /// 다른 드라이브에 사본이 있는 용량. 폴더는 하위 파일의 합이다.
    pub safe: Vec<i64>,
}

impl Analysis {
    /// 드라이브마다 가장 최근 기록을 본다. uuids가 비어 있으면 모든 드라이브다.
    pub fn new(con: &Connection, uuids: &[String]) -> Res<Self> {
        Self::of(con, "SELECT MAX(id) FROM scans GROUP BY drive_id", uuids)
    }

    /// 두 기록만 본다. 같은 드라이브여도 된다.
    pub fn pair(con: &Connection, a: i64, b: i64) -> Res<Self> {
        Self::of(con, &format!("{a}, {b}"), &[])
    }

    fn of(con: &Connection, scans: &str, uuids: &[String]) -> Res<Self> {
        let mut drives = rows(con, &format!("SELECT s.id, d.uuid, d.name, s.scanned_at, s.total, s.used, d.id FROM scans s JOIN drives d ON d.id = s.drive_id
            WHERE s.id IN ({scans}) ORDER BY d.name COLLATE NOCASE, s.id"), [], |r| {
            Ok(Drive { scan: r.get(0)?, uuid: r.get(1)?, name: r.get(2)?, at: r.get(3)?, total: r.get(4)?, used: r.get(5)?, range: 0..0, id: r.get(6)? })
        })?;
        drives.retain(|d| uuids.is_empty() || uuids.contains(&d.uuid));
        let mut items: Vec<Item> = Vec::new();
        let mut up = Vec::new();
        for (i, d) in drives.iter_mut().enumerate() {
            let start = items.len();
            let have: HashMap<i64, Vec<u8>> = rows(con, "SELECT id, hash FROM pv.prints WHERE drive_id=?", [d.id], |r| Ok((r.get(0)?, r.get(1)?)))?.into_iter().collect();
            let mut dirs: HashMap<i64, String> = HashMap::from([(0, String::new())]);
            let mut st = con.prepare("SELECT id, parent, name, kind, size, files, mtime, blocked FROM nodes WHERE scan_id=? ORDER BY id").map_err(e2s)?;
            let list = st.query_map([d.scan], |r| {
                Ok(Item { drive: i, id: r.get(0)?, parent: r.get(1)?, name: r.get(2)?, kind: r.get(3)?, size: r.get(4)?, files: r.get(5)?,
                          mtime: r.get::<_, Option<i64>>(6)?.unwrap_or(0), blocked: r.get(7)?, print: None, sure: false })
            }).map_err(e2s)?;
            for x in list {
                let mut x = x.map_err(e2s)?;
                let path = format!("{}{}", dirs[&x.parent], x.name); // 부모의 번호는 항상 자식보다 작다.
                if x.kind == 0 {
                    dirs.insert(x.id, path + "/");
                } else {
                    x.print = if x.size == 0 { Some([0; 16]) } else { have.get(&prints::id_of(&path, x.size, x.mtime)).and_then(|h| h[..].try_into().ok()) };
                    x.sure = x.print.is_some() && prints::sure(&x.name, x.size);
                }
                items.push(x);
            }
            for x in &items[start..] {
                let p = items[start..].binary_search_by_key(&x.parent, |p| p.id);
                up.push(p.map_or(ROOT, |p| (start + p) as u32));
            }
            d.range = start..items.len();
        }

        hash_folders(&mut items, &up);
        let mut by: Vec<u32> = (0..items.len() as u32).filter(|i| items[*i as usize].size > 0).collect();
        let key = |i: u32| { let x = &items[i as usize]; (x.kind == 0, x.name.as_str(), x.size, x.files) };
        by.sort_unstable_by(|a, b| (key(*a), items[*a as usize].mtime, *a).cmp(&(key(*b), items[*b as usize].mtime, *b)));
        let mut set = Sets((0..items.len() as u32).collect());
        let mut seen: HashMap<(bool, i64, i64, Print), u32> = HashMap::new();
        for i in &by {
            let x = &items[*i as usize];
            if let (Some(p), true) = (x.print, x.sure) {
                set.join(*i, *seen.entry((x.kind == 0, x.size, x.files, p)).or_insert(*i));
            }
        }
        for g in by.chunk_by(|a, b| key(*a) == key(*b) && items[*b as usize].mtime - items[*a as usize].mtime <= DATE_TOLERANCE) {
            let kinds: HashSet<Print> = g.iter().filter_map(|i| items[*i as usize].print).collect();
            let mut first: HashMap<Option<Print>, u32> = HashMap::new();
            for i in g {
                // 해시가 없는 것은 나머지의 해시가 하나뿐일 때만 그것과 묶는다.
                let p = items[*i as usize].print.or(if kinds.len() == 1 { kinds.iter().next().copied() } else { None });
                set.join(*i, *first.entry(p).or_insert(*i));
            }
        }
        let mut found: HashMap<u32, Vec<u32>> = HashMap::new();
        by.iter().for_each(|i| found.entry(set.top(*i)).or_default().push(*i));
        let mut groups: Vec<Vec<u32>> = found.into_values().filter(|g| g.len() > 1).collect();
        groups.sort_unstable_by_key(|g| g[0]);
        let alike: Vec<Vec<u32>> = by.chunk_by(|a, b| key(*a) == key(*b)).filter(|g| g.len() > 1).map(<[u32]>::to_vec).collect();
        let index = |groups: &[Vec<u32>]| {
            let mut of = vec![ROOT; items.len()];
            for (n, g) in groups.iter().enumerate() {
                g.iter().for_each(|i| of[*i as usize] = n as u32);
            }
            of
        };
        let (of, alike_of) = (index(&groups), index(&alike));
        let mut a = Analysis { drives, safe: vec![0; items.len()], items, up, groups, of, alike, alike_of };
        for g in &a.groups {
            if a.items[g[0] as usize].kind != 0 && a.spread(g) > 1 {
                g.iter().for_each(|i| a.safe[*i as usize] = a.items[*i as usize].size);
            }
        }
        // 부모의 번호는 항상 자식보다 작다.
        for i in (0..a.items.len()).rev().filter(|i| a.up[*i] != ROOT).collect::<Vec<_>>() {
            a.safe[a.up[i] as usize] += a.safe[i];
        }
        Ok(a)
    }

    /// 몇 개의 드라이브에 걸쳐 있는지
    pub fn spread(&self, g: &[u32]) -> usize {
        g.iter().map(|i| self.items[*i as usize].drive).collect::<HashSet<_>>().len()
    }

    /// 겹친 용량. across면 드라이브 사이에서, 아니면 한 드라이브 안에서 겹친 것을 센다.
    pub fn extra(&self, g: &[u32], across: bool) -> i64 {
        let n = self.spread(g);
        self.items[g[0] as usize].size * (if across { n - 1 } else { g.len() - n }) as i64
    }

    /// 상위 폴더끼리 이미 같은 묶음이면 그 안의 것은 따로 보여 주지 않는다.
    fn inside(&self, g: &[u32]) -> bool {
        let p = |i: &u32| match self.up[*i as usize] { ROOT => ROOT, p => self.of[p as usize] };
        let first = p(&g[0]);
        first != ROOT && g.iter().all(|i| p(i) == first)
    }

    /// 겹친 용량이 큰 순서로 묶음의 번호를 준다.
    pub fn dups(&self, across: bool) -> Vec<usize> {
        let mut v: Vec<(i64, usize)> = self.groups.iter().enumerate().filter(|(_, g)| !self.inside(g))
            .map(|(n, g)| (self.extra(g, across), n)).filter(|x| x.0 > 0).collect();
        v.sort_unstable_by_key(|x| (-x.0, x.1));
        v.into_iter().map(|x| x.1).collect()
    }

    /// 폴더와 그 안의 파일을 두 번 세지 않도록 파일만 더한다.
    pub fn dup_total(&self, across: bool) -> i64 {
        self.groups.iter().filter(|g| self.items[g[0] as usize].kind != 0).map(|g| self.extra(g, across)).sum()
    }

    pub fn big(&self, folders: bool, min: i64, uuid: &str) -> Vec<usize> {
        let mut v: Vec<usize> = self.drives.iter().filter(|d| uuid.is_empty() || d.uuid == uuid).flat_map(|d| d.range.clone())
            .filter(|i| (self.items[*i].kind == 0) == folders && self.items[*i].size >= min).collect();
        v.sort_unstable_by_key(|i| (-self.items[*i].size, *i));
        v
    }

    /// (한 곳에만 있는 용량, 사본이 있는 용량)
    pub fn split(&self, d: &Drive) -> (i64, i64) {
        let top = d.range.clone().filter(|i| self.up[*i] == ROOT);
        top.fold((0, 0), |(a, b), i| (a + self.items[i].size - self.safe[i], b + self.safe[i]))
    }

    /// 사본이 하나도 없는 폴더와 파일. 폴더가 통째로 그렇다면 폴더만 준다.
    pub fn alone(&self, d: &Drive) -> Vec<usize> {
        let none = |i: usize| self.safe[i] == 0;
        let mut v: Vec<usize> = d.range.clone()
            .filter(|i| none(*i) && self.items[*i].size > 0 && (self.up[*i] == ROOT || !none(self.up[*i] as usize))).collect();
        v.sort_unstable_by_key(|i| (-self.items[*i].size, *i));
        v
    }

    /// 해시가 서로 다르다고 알려진 것
    pub fn differ(&self, a: usize, b: usize) -> bool {
        matches!((self.items[a].print, self.items[b].print), (Some(x), Some(y)) if x != y)
    }

    /// 같은 묶음인지
    pub fn same(&self, a: usize, b: usize) -> bool {
        self.of[a] != ROOT && self.of[a] == self.of[b]
    }

    /// 같은 것들의 번호. 자신도 들어 있고, 하나뿐이면 비어 있다.
    pub fn group(&self, i: usize) -> &[u32] {
        if self.of[i] == ROOT { &[] } else { &self.groups[self.of[i] as usize] }
    }

    /// 해시까지 같은지
    pub fn hashed(&self, a: usize, b: usize) -> bool {
        self.items[a].print.is_some() && self.items[a].print == self.items[b].print
    }

    /// 2: 같은 것이 있다. 1: 이름과 크기가 같고 다르다는 증거는 없는 것이 있다. 0: 없다.
    pub fn mark(&self, i: usize) -> u8 {
        match (self.of[i], self.alike_of[i]) {
            (ROOT, ROOT) => 0,
            (ROOT, g) => self.alike[g as usize].iter().any(|x| *x as usize != i && !self.differ(i, *x as usize)) as u8,
            _ => 2,
        }
    }

    /// 겹치는 다른 항목들. 같은 것은 true, 같을 수 있는 것은 false다.
    pub fn twins(&self, i: usize) -> Vec<(usize, bool)> {
        let list = |of: &[u32], groups: &[Vec<u32>]| match of[i] {
            ROOT => vec![],
            g => groups[g as usize].iter().map(|x| *x as usize).filter(|x| *x != i).collect(),
        };
        let same = list(&self.of, &self.groups);
        let may = list(&self.alike_of, &self.alike).into_iter().filter(|x| !same.contains(x) && !self.differ(i, *x)).map(|x| (x, false)).collect::<Vec<_>>();
        same.into_iter().map(|x| (x, true)).chain(may).collect()
    }

    pub fn find(&self, scan: i64, id: i64) -> Option<usize> {
        let r = self.drives.iter().find(|d| d.scan == scan)?.range.clone();
        self.items[r.clone()].binary_search_by_key(&id, |x| x.id).ok().map(|n| r.start + n)
    }

    /// 다른 드라이브의 이름들
    pub fn copies(&self, i: usize) -> Vec<&str> {
        let mut v: Vec<usize> = match self.of[i] {
            ROOT => vec![],
            g => self.groups[g as usize].iter().map(|x| self.items[*x as usize].drive).filter(|d| *d != self.items[i].drive).collect(),
        };
        v.sort_unstable();
        v.dedup();
        v.into_iter().map(|d| self.drives[d].name.as_str()).collect()
    }

    /// 맨 위부터 이 항목까지의 이름
    pub fn path(&self, mut i: usize) -> Vec<&str> {
        let mut v = vec![self.items[i].name.as_str()];
        while self.up[i] != ROOT {
            i = self.up[i] as usize;
            v.push(&self.items[i].name);
        }
        v.reverse();
        v
    }

    pub fn depth(&self, i: usize) -> usize {
        self.path(i).len()
    }
}

/// 서로 같은 것을 이어 묶는다.
struct Sets(Vec<u32>);

impl Sets {
    fn top(&mut self, mut i: u32) -> u32 {
        while self.0[i as usize] != i {
            self.0[i as usize] = self.0[self.0[i as usize] as usize];
            i = self.0[i as usize];
        }
        i
    }

    fn join(&mut self, a: u32, b: u32) {
        let (a, b) = (self.top(a), self.top(b));
        self.0[a.max(b) as usize] = a.min(b);
    }
}

/// 안의 파일에 모두 해시가 있는 폴더에만 해시를 준다. 빈 폴더는 따지지 않는다.
fn hash_folders(items: &mut [Item], up: &[u32]) {
    let mut inside: HashMap<u32, (bool, bool, Vec<Print>)> = HashMap::new(); // (모두 있다, 모두 확실하다, 안의 것들)
    for i in (0..items.len()).rev() {
        if items[i].kind == 0 {
            let (all, sure, mut v) = inside.remove(&(i as u32)).unwrap_or((true, true, vec![]));
            if all && !items[i].blocked && items[i].files > 0 {
                v.sort_unstable();
                items[i].print = Some(prints::digest(&v.iter().map(|p| &p[..]).collect::<Vec<_>>()));
                items[i].sure = sure;
            }
        }
        let x = &items[i];
        if up[i] != ROOT && x.files > 0 {
            let p = inside.entry(up[i]).or_insert((true, true, vec![]));
            match x.print {
                Some(h) => {
                    p.1 &= x.sure;
                    p.2.push(prints::digest(&[&[(x.kind == 0) as u8], x.name.as_bytes(), &h]));
                }
                None => p.0 = false,
            }
        }
    }
}
