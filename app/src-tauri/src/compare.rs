//! 두 기록을 견준다. 같은 드라이브의 두 날짜면 무엇이 바뀌었는지, 서로 다른 드라이브면 무엇이 한쪽에만 있는지 찾는다.
use crate::analyze::{Analysis, DATE_TOLERANCE, ROOT};
use std::collections::{HashMap, HashSet};

/// 모두 A와 B 가운데 한쪽의 항목 번호다. 통째로 같은 처지인 폴더는 폴더 하나로 적는다.
pub struct Row {
    pub i: usize,
    /// 반대쪽의 짝
    pub other: Option<usize>,
}

/// rows: [B에만, A에만, 같은 자리인데 다른 것, 옮긴 것 또는 둘 다 있는 것]
pub struct Diff {
    pub rows: [Vec<Row>; 4],
    /// 자리까지 그대로인 파일 수
    pub same: i64,
}

#[derive(Clone, Copy, PartialEq)]
enum St {
    Same,
    Only,
    Changed(usize),
    Moved(usize),
    Mixed,
}

/// across면 서로 다른 드라이브다. 자리가 달라도 내용이 같으면 둘 다 있는 것으로 본다.
pub fn diff(a: &Analysis, from: i64, to: i64, across: bool) -> Diff {
    let side = |scan: i64| a.drives.iter().find(|d| d.scan == scan).unwrap().range.clone();
    let (ra, rb) = (side(from), side(to));
    let n = a.items.len();
    // 같은 자리에 있는 짝. 위에서부터 이름으로 따라 내려간다.
    let mut at: Vec<Option<usize>> = vec![None; n];
    let mut names: HashMap<(u32, &str, bool), usize> = HashMap::new();
    for i in ra.clone() {
        names.insert((a.up[i], &a.items[i].name, a.items[i].kind == 0), i);
    }
    for i in rb.clone() {
        let up = match a.up[i] {
            ROOT => ROOT,
            p => match at[p as usize] {
                Some(p) => p as u32,
                None => continue,
            },
        };
        if let Some(o) = names.get(&(up, &a.items[i].name, a.items[i].kind == 0)) {
            (at[i], at[*o]) = (Some(*o), Some(i));
        }
    }
    let close = |i: usize, o: usize| {
        let (x, y) = (&a.items[i], &a.items[o]);
        x.size == y.size && !a.differ(i, o) && (x.size == 0 || a.same(i, o) || a.hashed(i, o) || (x.mtime - y.mtime).abs() <= DATE_TOLERANCE)
    };
    let mut st = vec![St::Mixed; n];
    let file = |i: usize| a.items[i].kind != 0;
    for i in ra.clone().chain(rb.clone()).filter(|i| file(*i)) {
        st[i] = match at[i] {
            Some(o) if close(i, o) => St::Same,
            _ if across && a.items[i].size == 0 => St::Same,
            _ if across && a.group(i).iter().any(|o| ra.contains(&(*o as usize)) != ra.contains(&i)) => St::Same,
            Some(o) => St::Changed(o),
            None => St::Only,
        };
    }
    if !across {
        // 없어진 것과 새로 생긴 것 가운데 내용이 같은 것을 하나씩 짝짓는다. 이름이 같은 것부터 본다.
        let mut used: HashSet<usize> = HashSet::new();
        for by_name in [true, false] {
            for i in rb.clone().filter(|i| file(*i)) {
                if st[i] != St::Only {
                    continue;
                }
                let fits = |o: &usize| ra.contains(o) && st[*o] == St::Only && !used.contains(o) && (!by_name || a.items[*o].name == a.items[i].name);
                if let Some(o) = a.group(i).iter().map(|o| *o as usize).find(fits) {
                    used.insert(o);
                    (st[i], st[o]) = (St::Moved(o), St::Moved(i));
                }
            }
        }
    }
    // 폴더는 안의 것이 모두 같은 처지일 때만 하나로 묶는다. 부모의 번호는 항상 자식보다 작다.
    let mut inside: HashMap<usize, Vec<usize>> = HashMap::new();
    for r in [ra.clone(), rb.clone()] {
        for i in r.rev() {
            if !file(i) {
                let v = inside.remove(&i).unwrap_or_default();
                st[i] = if at[i].is_some() && v.is_empty() || across && a.items[i].files == 0 || !v.is_empty() && v.iter().all(|x| st[*x] == St::Same) {
                    St::Same
                } else if at[i].is_none() && v.iter().all(|x| st[*x] == St::Only) {
                    St::Only
                } else {
                    home(a, &v, &st, &at).filter(|_| at[i].is_none()).map_or(St::Mixed, St::Moved)
                };
            }
            if a.up[i] != ROOT {
                inside.entry(a.up[i] as usize).or_default().push(i);
            }
        }
    }
    let mut d = Diff { rows: Default::default(), same: 0 };
    for (r, right) in [(ra.clone(), false), (rb, true)] {
        // 묶은 폴더의 안쪽은 다시 적지 않는다.
        let mut shut = vec![false; r.len()];
        for i in r.clone() {
            let covered = a.up[i] != ROOT && shut[a.up[i] as usize - r.start];
            shut[i - r.start] = covered || st[i] != St::Mixed;
            if covered {
                continue;
            }
            match st[i] {
                St::Only => d.rows[if right { 0 } else { 1 }].push(Row { i, other: None }),
                St::Changed(o) if right => d.rows[2].push(Row { i, other: Some(o) }),
                St::Moved(o) if right => d.rows[3].push(Row { i, other: Some(o) }),
                St::Same if across && !right && a.items[i].files > 0 && a.items[i].size > 0 => {
                    let o = at[i].or_else(|| a.group(i).iter().map(|o| *o as usize).find(|o| !ra.contains(o)));
                    d.rows[3].push(Row { i, other: o });
                }
                St::Same if right => d.same += a.items[i].files,
                _ => {}
            }
        }
    }
    d
}

/// 통째로 짝이 없는 폴더마다, 안에 있는 가장 큰 파일의 사본이 다른 기록 어디에 있는지 찾는다.
pub fn copies(a: &Analysis, dirs: &[usize]) -> HashMap<usize, usize> {
    let mut best: HashMap<usize, Option<usize>> = dirs.iter().map(|d| (*d, None)).collect();
    for r in a.drives.iter().map(|d| d.range.clone()).filter(|r| dirs.iter().any(|d| r.contains(d))) {
        let away = |i: usize| a.group(i).iter().map(|o| *o as usize).find(|o| !r.contains(o));
        for i in r.clone().filter(|i| a.items[*i].kind != 0) {
            let mut up = a.up[i];
            while up != ROOT {
                if let Some(b) = best.get_mut(&(up as usize)) {
                    if b.is_none_or(|b| a.items[b].size < a.items[i].size) && away(i).is_some() {
                        *b = Some(i);
                    }
                }
                up = a.up[up as usize];
            }
        }
        for b in best.values_mut() {
            *b = b.map(|i| if r.contains(&i) { away(i).unwrap() } else { i });
        }
    }
    best.into_iter().filter_map(|(d, o)| Some((d, o?))).collect()
}

/// 안의 것이 모두 한 폴더에서 이름 그대로 왔으면 그 폴더
fn home(a: &Analysis, v: &[usize], st: &[St], at: &[Option<usize>]) -> Option<usize> {
    let mut from = None;
    for x in v {
        let o = match st[*x] {
            St::Moved(o) => o,
            St::Only if a.items[*x].size == 0 => continue, // 빈 파일은 짝을 알 수 없다.
            _ => return None,
        };
        let p = a.up[o];
        if p == ROOT || a.items[o].name != a.items[*x].name || from.is_some_and(|f| f != p as usize) {
            return None;
        }
        from = Some(p as usize);
    }
    from.filter(|p| at[*p].is_none())
}
