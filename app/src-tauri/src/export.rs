//! 기록을 다른 프로그램이나 AI에서 읽을 수 있는 파일로 적는다.
use crate::analyze::{Analysis, Drive};
use crate::prints::id_of;
use crate::{e2s, rows, Res};
use rusqlite::{Connection, OptionalExtension};
use std::collections::HashMap;
use std::fmt::Write;

const TOP: usize = 50;
fn kinds() -> [String; 6] {
    [tl!("폴더", "Folder"), tl!("사진", "Photo"), tl!("영상", "Video"), tl!("문서", "Document"), tl!("소리", "Audio"), tl!("그 밖", "Other")]
}

fn day(con: &Connection, t: i64) -> Res<String> {
    con.prepare_cached("SELECT date(?, 'unixepoch', 'localtime')").and_then(|mut s| s.query_row([t], |r| r.get::<_, Option<String>>(0)))
        .map(Option::unwrap_or_default).map_err(e2s)
}

fn size(n: i64) -> String {
    let n = n as f64;
    match n {
        n if n >= 999.5e9 => format!("{:.2} TB", n / 1e12),
        n if n >= 999.5e6 => format!("{:.1} GB", n / 1e9),
        n if n >= 1e6 => format!("{:.0} MB", n / 1e6),
        _ => format!("{:.0} KB", n / 1e3),
    }
}

fn num(n: i64) -> String {
    let s = n.to_string();
    s.as_bytes().rchunks(3).rev().map(|c| std::str::from_utf8(c).unwrap()).collect::<Vec<_>>().join(",")
}

/// 표의 칸과 글의 줄이 이름 때문에 깨지지 않게 한다.
fn cell(s: &str) -> String {
    s.replace('|', "\\|").replace(['\n', '\r'], " ")
}

fn memos(con: &Connection, uuid: &str) -> Res<Vec<(String, String)>> {
    rows(con, "SELECT path, text FROM user.memos WHERE uuid=? ORDER BY path", [uuid], |r| Ok((r.get(0)?, r.get(1)?)))
}

pub fn summary(con: &Connection, a: &Analysis, with_memos: bool) -> Res<String> {
    let now = con.query_row("SELECT date('now', 'localtime')", [], |r| r.get::<_, String>(0)).map_err(e2s)?;
    let files = a.items.iter().filter(|x| x.kind != 0).count() as i64;
    let mut o = String::new();
    let many = a.drives.len() > 1;
    macro_rules! line { ($($t:tt)*) => { writeln!(o, $($t)*).unwrap() } }
    line!("{}", tl!("# 외장하드 요약\n\nCaptureDrive에서 {now}에 내보냄. 드라이브 {}개, 파일 {}개.\n", "# External drive summary\n\nExported from CaptureDrive on {now}. Drives: {}. Files: {}.\n", a.drives.len(), num(files)));
    line!("{}", tl!("- 용량은 1 GB = 1,000,000,000바이트 기준이다.", "- Sizes use 1 GB = 1,000,000,000 bytes."));
    line!("{}", tl!("- 드라이브마다 가장 최근 기록을 썼다. 기록일 뒤에 바뀐 것은 들어 있지 않다.", "- Each drive’s latest scan is used. Changes after the scan date are not included."));
    line!("{}", tl!("- 중복과 사본은 크기와 해시가 같은 것이다. 해시는 파일의 앞뒤 64 KB로 만들었다. 해시가 없는 파일과 압축하지 않는 형식(TGA, EXR, WAV 등)은 이름, 크기, 수정일이 모두 같은 것만 셌다. 이 문서에 있는 드라이브끼리만 견줬다.\n", "- Duplicates and copies have the same size and hash. Hashes are made from the first and last 64 KB of each file. Files without a hash and uncompressed formats (TGA, EXR, WAV and so on) count only when name, size and modified date all match. Only drives in this document are compared.\n"));
    line!("{}", tl!("## 드라이브\n\n| 이름 | 모델 | 전체 | 사용 | 남음 | 파일 수 | 영상 | 사진 | 문서 | 소리 | 그 밖 | 기록일 |\n|---|---|---|---|---|---|---|---|---|---|---|---|", "## Drives\n\n| Name | Model | Total | Used | Free | Files | Video | Photo | Document | Audio | Other | Scanned |\n|---|---|---|---|---|---|---|---|---|---|---|---|"));
    for d in &a.drives {
        let info: Option<String> = con.query_row("SELECT info FROM user.drive_extra WHERE uuid=?", [&d.uuid], |r| r.get(0)).optional().map_err(e2s)?;
        let info: serde_json::Value = info.and_then(|i| serde_json::from_str(&i).ok()).unwrap_or_default();
        let mut sum = [0i64; 6];
        let mut n = 0;
        for x in a.items[d.range.clone()].iter().filter(|x| x.kind != 0) {
            sum[x.kind.clamp(1, 5) as usize] += x.size;
            n += 1;
        }
        line!("| {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} | {} |", cell(&d.name), cell(info["product"].as_str().unwrap_or(&tl!("알 수 없음", "Unknown"))),
            size(d.total), size(d.used), size(d.total - d.used), num(n), size(sum[2]), size(sum[1]), size(sum[3]), size(sum[4]), size(sum[5]), day(con, d.at)?);
    }
    line!("{}", tl!("\n## 폴더 구조\n\n드라이브마다 세 단계까지 적었고 작은 폴더는 뺐다. 괄호 안은 용량, 파일 수, 가장 최근 수정일이다.", "\n## Folder structure\n\nUp to three levels per drive, without small folders. In parentheses: size, number of files, latest modified date."));
    for d in &a.drives {
        line!("\n### {}\n", cell(&d.name));
        tree(con, a, d, &mut o)?;
    }
    let place = |i: usize| { let x = &a.items[i]; format!("{} / {}", a.drives[x.drive].name, a.path(i).join(" / ")) };
    line!("{}", tl!("\n## 큰 파일 {TOP}개\n\n| 크기 | 위치 | 수정일 |\n|---|---|---|", "\n## {TOP} largest files\n\n| Size | Location | Modified |\n|---|---|---|"));
    for i in a.big(false, 1, "").into_iter().take(TOP) {
        line!("| {} | {} | {} |", size(a.items[i].size), cell(&place(i)), day(con, a.items[i].mtime)?);
    }
    for (across, title) in [(false, tl!("한 드라이브 안의 중복", "Duplicates within a drive")), (true, tl!("여러 드라이브에 있는 것", "Found on more than one drive"))] {
        if across && !many {
            continue;
        }
        let g = a.dups(across);
        line!("{}", tl!("\n## {title}\n\n모두 {}묶음, 겹친 용량 {}. 큰 것부터 {TOP}묶음까지 적었다.\n\n| 크기 | 이름 | 위치 |\n|---|---|---|", "\n## {title}\n\n{} groups, {} duplicated. The largest {TOP} groups are listed.\n\n| Size | Name | Location |\n|---|---|---|", num(g.len() as i64), size(a.dup_total(across))));
        for n in g.into_iter().take(TOP) {
            let g = &a.groups[n];
            let x = &a.items[g[0] as usize];
            let mut at: Vec<String> = g.iter().take(6).map(|i| cell(&place(*i as usize))).collect();
            if g.len() > 6 {
                at.push(tl!("그 밖 {}곳", "{} more", g.len() - 6));
            }
            line!("| {} | {}{} | {} |", size(x.size), cell(&x.name), if x.kind == 0 { tl!(" (폴더)", " (folder)") } else { String::new() }, at.join("<br>"));
        }
    }
    if many {
        line!("{}", tl!("\n## 한 드라이브에만 있는 용량\n\n다른 드라이브에 사본이 없는 용량이다.\n\n| 드라이브 | 한 곳에만 | 사본 있음 |\n|---|---|---|", "\n## Data on only one drive\n\nData with no copy on another drive.\n\n| Drive | One place | Copied |\n|---|---|---|"));
        for d in &a.drives {
            let (only, safe) = a.split(d);
            line!("| {} | {} | {} |", cell(&d.name), size(only), size(safe));
        }
    }
    if with_memos {
        let mut first = true;
        for d in &a.drives {
            let note: Option<String> = con.query_row("SELECT note FROM user.drive_extra WHERE uuid=? AND note<>''", [&d.uuid], |r| r.get(0)).optional().map_err(e2s)?;
            for (path, text) in note.map(|n| (tl!("(드라이브 전체)", "(whole drive)"), n)).into_iter().chain(memos(con, &d.uuid)?) {
                if std::mem::take(&mut first) {
                    line!("{}", tl!("\n## 메모\n\n| 위치 | 메모 |\n|---|---|", "\n## Notes\n\n| Location | Note |\n|---|---|"));
                }
                line!("| {} / {} | {} |", cell(&d.name), cell(&path.replace('/', " / ")), cell(&text));
            }
        }
    }
    if with_memos {
        let mut tags = Vec::new();
        for d in &a.drives {
            tags.extend(rows(con, "SELECT tag, path FROM user.tags WHERE uuid=?", [&d.uuid], |r| Ok((r.get::<_, String>(0)?, d.name.as_str(), r.get::<_, String>(1)?)))?);
        }
        tags.sort();
        if !tags.is_empty() {
            line!("{}", tl!("\n## 태그\n\n| 태그 | 위치 |\n|---|---|", "\n## Tags\n\n| Tag | Location |\n|---|---|"));
        }
        for (tag, drive, path) in tags {
            line!("| {} | {} / {} |", cell(&tag), cell(drive), cell(&path.replace('/', " / ")));
        }
    }
    Ok(o)
}

fn tree(con: &Connection, a: &Analysis, d: &Drive, o: &mut String) -> Res<()> {
    let all: i64 = { let (x, y) = a.split(d); x + y };
    let min = (all / 200).clamp(1, 1_000_000_000);
    let mut under: HashMap<i64, Vec<usize>> = HashMap::new();
    for i in d.range.clone().filter(|i| a.items[*i].kind == 0 && a.items[*i].size >= min) {
        under.entry(a.items[i].parent).or_default().push(i);
    }
    under.values_mut().for_each(|v| v.sort_by_key(|i| a.items[*i].size));
    let mut stack = under.get(&0).cloned().unwrap_or_default();
    if stack.is_empty() {
        writeln!(o, "{}", tl!("(폴더 없음)", "(no folders)")).unwrap();
    }
    while let Some(i) = stack.pop() {
        let (x, depth) = (&a.items[i], a.depth(i));
        let files = tl!("{}개", "files: {}", num(x.files));
        writeln!(o, "{}- {} ({}, {files}, {})", "  ".repeat(depth - 1), cell(&x.name), size(x.size), day(con, x.mtime)?).unwrap();
        if depth < 3 {
            stack.extend(under.get(&x.id).into_iter().flatten());
        }
    }
    Ok(())
}

fn quote(s: &str) -> String {
    if s.contains([',', '"', '\n', '\r']) { format!("\"{}\"", s.replace('"', "\"\"")) } else { s.into() }
}

pub fn list(con: &Connection, a: &Analysis, with_memos: bool) -> Res<String> {
    // 맨 앞 표시가 있어야 엑셀에서 한글이 깨지지 않는다.
    let mut o = tl!("\u{feff}드라이브,위치,이름,종류,크기(바이트),수정일,기록일,사본이 있는 드라이브,해시(앞뒤 64KB),찍은 날,카메라,렌즈,해상도,코덱", "\u{feff}Drive,Location,Name,Kind,Size (bytes),Modified,Scanned,Drives with a copy,Hash (first and last 64KB),Taken,Camera,Lens,Resolution,Codec");
    if with_memos {
        o += &tl!(",메모,태그", ",Note,Tags");
    }
    o += "\r\n";
    let kinds = kinds();
    for d in &a.drives {
        let at = day(con, d.at)?;
        let memo: HashMap<String, String> = if with_memos { memos(con, &d.uuid)?.into_iter().collect() } else { HashMap::new() };
        let info: HashMap<i64, String> = rows(con, "SELECT id, info FROM pv.prints WHERE drive_id=? AND info IS NOT NULL", [d.id], |r| Ok((r.get(0)?, r.get(1)?)))?.into_iter().collect();
        let tags: HashMap<String, String> = if with_memos {
            rows(con, "SELECT path, group_concat(tag, ' / ') FROM user.tags WHERE uuid=? GROUP BY path", [&d.uuid], |r| Ok((r.get(0)?, r.get(1)?)))?.into_iter().collect()
        } else {
            HashMap::new()
        };
        let mut dirs: HashMap<i64, String> = HashMap::from([(0, String::new())]);
        for i in d.range.clone() {
            let x = &a.items[i];
            let dir = &dirs[&x.parent];
            let path = format!("{dir}/{}", x.name);
            let note = memo.get(&path[1..]).map_or("", |s| s);
            // 폴더는 메모나 태그가 있을 때만 적는다.
            if x.kind != 0 || !note.is_empty() || tags.contains_key(&path[1..]) {
                write!(o, "{},{},{},{},{},{},{at},{}", quote(&d.name), quote(if dir.is_empty() { "/" } else { dir }), quote(&x.name),
                    kinds[x.kind.clamp(0, 5) as usize], x.size, if x.mtime == 0 { String::new() } else { day(con, x.mtime)? }, quote(&a.copies(i).join(", "))).unwrap();
                let hash = x.print.filter(|_| x.kind != 0 && x.size > 0).map_or(String::new(), |p| p.iter().map(|b| format!("{b:02x}")).collect());
                let v: serde_json::Value = info.get(&id_of(&path[1..], x.size, x.mtime)).and_then(|i| serde_json::from_str(i).ok()).unwrap_or_default();
                let text = |k: &str| quote(v[k].as_str().unwrap_or(""));
                let px = match (v["w"].as_i64(), v["h"].as_i64()) { (Some(w), Some(h)) => format!("{w}x{h}"), _ => String::new() };
                write!(o, ",{hash},{},{},{},{px},{}", text("at"), text("cam"), text("lens"), text("codec")).unwrap();
                if with_memos {
                    write!(o, ",{},{}", quote(note), quote(tags.get(&path[1..]).map_or("", |s| s))).unwrap();
                }
                o.push_str("\r\n");
            }
            if x.kind == 0 {
                dirs.insert(x.id, path);
            }
        }
    }
    Ok(o)
}
