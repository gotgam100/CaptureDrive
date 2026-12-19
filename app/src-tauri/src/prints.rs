//! 파일마다의 짧은 해시와 촬영 정보. 목록과 미리보기를 담은 뒤에 채운다.
use crate::{dirs_of, e2s, ext, kind_of, rows, Res};
use rusqlite::Connection;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

pub const SCHEMA: &str = "
-- id: 전체 경로, 크기, 수정일로 만든 번호(id_of). 바뀌지 않은 파일은 다시 읽지 않는다.
-- hash: 앞뒤 64 KB로 만든 값. 비어 있으면 읽지 못한 파일이다. info: 촬영 정보(JSON)
CREATE TABLE IF NOT EXISTS pv.prints (drive_id INTEGER NOT NULL, id INTEGER NOT NULL, hash BLOB NOT NULL, info TEXT,
  PRIMARY KEY (drive_id, id)) WITHOUT ROWID;
";
const PART: i64 = 64 * 1024;

pub type Print = [u8; 16];

pub fn digest(parts: &[&[u8]]) -> Print {
    let mut h = Sha256::new();
    parts.iter().for_each(|p| h.update(p));
    h.finalize()[..16].try_into().unwrap()
}

/// path는 '폴더/이름'처럼 이은 전체 경로다.
pub fn id_of(path: &str, size: i64, mtime: i64) -> i64 {
    i64::from_le_bytes(digest(&[path.as_bytes(), &size.to_le_bytes(), &mtime.to_le_bytes()])[..8].try_into().unwrap())
}

/// 앞뒤 64 KB씩만 읽는다. 128 KB까지는 전체를 읽는 셈이다.
pub fn read(path: &Path, size: i64) -> Option<Print> {
    let mut f = File::open(path).ok()?;
    let mut data = vec![0; size.min(2 * PART) as usize];
    if size <= 2 * PART {
        f.read_exact(&mut data).ok()?;
    } else {
        let (a, b) = data.split_at_mut(PART as usize);
        f.read_exact(a).ok()?;
        f.seek(SeekFrom::Start((size - PART) as u64)).ok()?;
        f.read_exact(b).ok()?;
    }
    Some(digest(&[&size.to_le_bytes(), &data]))
}

/// 크기와 해시만으로 같은 파일이라고 볼 수 있는지. 압축하지 않는 형식은 앞뒤가 같아도 가운데가 다를 수 있다.
/// 검은 여백이 있는 TGA나 앞뒤가 조용한 WAV가 그렇다.
pub fn sure(name: &str, size: i64) -> bool {
    let e = ext(name);
    size <= 2 * PART
        || kind_of(name) == 2 && e != "avi"
        || matches!(e.as_str(), "jpg" | "jpeg" | "png" | "heic" | "heif" | "gif" | "webp" | "cr2" | "cr3" | "nef" | "arw" | "raf" | "dng" | "orf"
            | "rw2" | "pdf" | "docx" | "pptx" | "xlsx" | "hwpx" | "pages" | "key" | "numbers" | "mp3" | "m4a" | "aac" | "flac" | "ogg" | "wma"
            | "zip" | "7z" | "rar" | "gz")
}

pub struct Todo {
    pub id: i64,
    pub path: Vec<String>,
    pub kind: i64,
    pub size: i64,
    pub mtime: i64,
}

/// (전체 수, 아직 읽지 않은 것)
pub fn todo(con: &Connection, scan: i64, drive: i64) -> Res<(i64, Vec<Todo>)> {
    let dirs = dirs_of(con, scan)?;
    let have: HashSet<i64> = rows(con, "SELECT id FROM pv.prints WHERE drive_id=?", [drive], |r| r.get(0))?.into_iter().collect();
    let all = files(con, scan, &dirs)?;
    Ok((all.len() as i64, all.into_iter().filter(|t| !have.contains(&t.id)).collect()))
}

fn files(con: &Connection, scan: i64, dirs: &HashMap<i64, Vec<String>>) -> Res<Vec<Todo>> {
    rows(con, "SELECT parent, name, kind, size, mtime FROM nodes WHERE scan_id=? AND kind>0 AND size>0 ORDER BY parent, name", [scan], |r| {
        let mut path = dirs[&r.get(0)?].clone();
        path.push(r.get(1)?);
        let (size, mtime) = (r.get(3)?, r.get::<_, Option<i64>>(4)?.unwrap_or(0));
        Ok(Todo { id: id_of(&path.join("/"), size, mtime), path, kind: r.get(2)?, size, mtime })
    })
}

/// 남은 기록 어디에서도 쓰지 않는 것을 지운다.
pub fn clean_up(con: &Connection, drive: i64) -> Res<()> {
    let mut keep = HashSet::new();
    for scan in rows(con, "SELECT id FROM scans WHERE drive_id=?", [drive], |r| r.get::<_, i64>(0))? {
        keep.extend(files(con, scan, &dirs_of(con, scan)?)?.iter().map(|t| t.id));
    }
    let mut cut = con.prepare("DELETE FROM pv.prints WHERE drive_id=? AND id=?").map_err(e2s)?;
    for id in rows(con, "SELECT id FROM pv.prints WHERE drive_id=?", [drive], |r| r.get::<_, i64>(0))?.iter().filter(|i| !keep.contains(i)) {
        cut.execute([drive, *id]).map_err(e2s)?;
    }
    Ok(())
}
