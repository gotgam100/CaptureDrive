//! CaptureDrive: 외장하드의 파일 목록과 작은 미리보기를 기록해 두고, 연결하지 않아도 보여 준다.
//! 외장하드는 읽기만 한다.
use std::sync::atomic::AtomicBool as Flag;

static ENGLISH: Flag = Flag::new(false);
/// 안내 문구와 내보내는 문서의 말
pub fn set_english(on: bool) {
    ENGLISH.store(on, std::sync::atomic::Ordering::Relaxed);
}
pub fn english() -> bool {
    ENGLISH.load(std::sync::atomic::Ordering::Relaxed)
}
/// 사용자가 읽는 문구. 한글과 영어를 나란히 적는다.
#[macro_export]
macro_rules! tl {
    ($ko:literal, $en:literal $(, $a:expr)* $(,)?) => { if $crate::english() { format!($en $(, $a)*) } else { format!($ko $(, $a)*) } };
}

mod analyze;
mod compare;
mod export;
pub mod platform;
mod prints;

use analyze::Analysis;
use platform::Volume;
use base64::{engine::general_purpose::STANDARD, Engine};
use rusqlite::{functions::FunctionFlags, params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, UNIX_EPOCH};
use unicode_normalization::UnicodeNormalization;

pub type Res<T> = Result<T, String>;

const MEMO_MAX: usize = 2000;
const TAG_MAX: usize = 30;
const TAG_COLORS: i64 = 7;
const SHOW_MAX: usize = 500; // 한 번에 보여 주는 수
const PLACES_MAX: usize = 50; // 중복 하나에서 보여 주는 위치 수
const SEQ_MIN: usize = 30; // 번호만 다른 연속 이미지가 이만큼 모이면
const SEQ_KEEP: usize = 12; // 이만큼만 고르게 담는다.
const WORKERS: usize = 2; // 실제 외장하드에서 재 보니 더 늘려도 빨라지지 않았다.

const SYSTEM_DIRS: [&str; 7] = [".Spotlight-V100", ".fseventsd", ".Trashes", ".TemporaryItems",
    ".DocumentRevisions-V100", "System Volume Information", "$RECYCLE.BIN"];
const SYSTEM_FILES: [&str; 6] = [".DS_Store", ".localized", ".VolumeIcon.icns", "Icon\r", "Thumbs.db", "desktop.ini"];

/// 미리보기의 상태. 행이 없으면 아직 담지 않은 것이다.
const READY: i64 = 0;
const NONE: i64 = 1; // 만들 수 없는 파일
const SKIPPED: i64 = 2; // 연속 이미지라 건너뜀
const CHANGED: i64 = 3; // 기록한 뒤에 바뀌었거나 없어짐

const SCHEMA: &str = "
PRAGMA journal_mode=WAL;
CREATE TABLE IF NOT EXISTS drives (id INTEGER PRIMARY KEY, uuid TEXT NOT NULL UNIQUE, name TEXT NOT NULL,
  docs_off INTEGER NOT NULL DEFAULT 0);
-- pv_total, pv_done: 미리보기를 담을 파일 수와 끝난 수. NULL이면 아직 시작하지 않았다. fp_total, fp_done은 해시와 촬영 정보의 수다.
CREATE TABLE IF NOT EXISTS scans (id INTEGER PRIMARY KEY, drive_id INTEGER NOT NULL REFERENCES drives(id),
  scanned_at INTEGER NOT NULL, total INTEGER NOT NULL, used INTEGER NOT NULL, files INTEGER NOT NULL DEFAULT 0,
  unreadable INTEGER NOT NULL DEFAULT 0, pv_total INTEGER, pv_done INTEGER);
-- 폴더의 size, files, mtime은 하위 파일 전체의 합, 개수, 가장 최근 수정일이다. 맨 위 항목의 parent는 0이다.
-- kind: 0 폴더, 1 사진, 2 영상, 3 문서, 4 소리, 5 그 밖
CREATE TABLE IF NOT EXISTS nodes (scan_id INTEGER NOT NULL, id INTEGER NOT NULL, parent INTEGER NOT NULL,
  name TEXT NOT NULL, kind INTEGER NOT NULL, size INTEGER NOT NULL, files INTEGER NOT NULL, mtime INTEGER,
  blocked INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (scan_id, id)) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS nodes_parent ON nodes (scan_id, parent);
-- 지운 기록 가운데 가장 큰 번호. 같은 번호를 다시 쓰면 앞서 견준 결과나 그림이 새 기록의 것으로 잘못 보인다.
CREATE TABLE IF NOT EXISTS last_scan (id INTEGER NOT NULL);
";
const USER_SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS user.memos (uuid TEXT NOT NULL, path TEXT NOT NULL, text TEXT NOT NULL, PRIMARY KEY (uuid, path));
-- 예전 앱에서 옮겨 온 외장하드 사진과 제품 정보도 여기에 있다.
-- cover: 대표 이미지. 'photo' 또는 '모양/색'. 비어 있으면 사진이 있을 때 사진, 없으면 기본 아이콘이다.
CREATE TABLE IF NOT EXISTS user.drive_extra (uuid TEXT PRIMARY KEY, info TEXT NOT NULL DEFAULT '{}',
  note TEXT NOT NULL DEFAULT '', photo BLOB, photo_at INTEGER NOT NULL DEFAULT 0,
  cover TEXT NOT NULL DEFAULT '');
-- 태그는 메모처럼 드라이브와 경로에 붙는다. color는 화면에서 정한 색의 번호다.
CREATE TABLE IF NOT EXISTS user.tags (uuid TEXT NOT NULL, path TEXT NOT NULL, tag TEXT NOT NULL, PRIMARY KEY (uuid, path, tag)) WITHOUT ROWID;
CREATE TABLE IF NOT EXISTS user.tag_list (name TEXT PRIMARY KEY, color INTEGER NOT NULL);
";
const PV_SCHEMA: &str = "
PRAGMA pv.journal_mode=WAL;
-- key: '상위 폴더/이름|크기|수정일'. 다시 기록해도 바뀌지 않은 파일은 그대로 쓴다.
CREATE TABLE IF NOT EXISTS pv.previews (id INTEGER PRIMARY KEY, drive_id INTEGER NOT NULL, key TEXT NOT NULL,
  kind INTEGER NOT NULL, status INTEGER NOT NULL, w INTEGER, h INTEGER, seconds REAL, jpeg BLOB, UNIQUE (drive_id, key));
";

fn e2s(e: impl std::fmt::Display) -> String {
    e.to_string()
}

/// 디스크 형식마다 다른 한글 자모 표기를 하나로 맞춘다.
pub fn clean(name: &str) -> String {
    name.nfc().collect()
}

pub fn ext(name: &str) -> String {
    match name.rsplit_once('.') {
        Some((stem, e)) if !stem.is_empty() => e.to_lowercase(),
        _ => String::new(),
    }
}

pub fn kind_of(name: &str) -> i64 {
    match ext(name).as_str() {
        "jpg" | "jpeg" | "png" | "heic" | "heif" | "tif" | "tiff" | "psd" | "psb" | "ai" | "eps" | "gif" | "tga" | "bmp" | "webp"
        | "svg" | "exr" | "hdr" | "dpx" | "cr2" | "cr3" | "nef" | "arw" | "raf" | "dng" | "orf" | "rw2" => 1,
        "mp4" | "mov" | "m4v" | "mxf" | "mts" | "m2ts" | "avi" | "wmv" | "mpg" | "mpeg" | "mkv" | "webm" | "r3d" | "braw" | "3gp" => 2,
        "pdf" | "doc" | "docx" | "ppt" | "pptx" | "xls" | "xlsx" | "csv" | "hwp" | "hwpx" | "txt" | "rtf" | "md" | "pages" | "key"
        | "numbers" => 3,
        "wav" | "mp3" | "aif" | "aiff" | "m4a" | "flac" | "aac" | "ogg" | "wma" => 4,
        _ => 5,
    }
}

fn key_of(parent: &str, name: &str, size: i64, mtime: i64) -> String {
    format!("{parent}/{name}|{size}|{mtime}")
}

#[derive(Clone, Default)]
struct Job {
    running: bool,
    uuid: String,
    phase: &'static str, // list, preview, print
    done: i64,
    total: i64,
    error: Option<String>,
    /// error를 새로 적은 횟수. 다음 드라이브로 넘어간 뒤에도 알릴 수 있다.
    fails: i64,
    /// 차례를 기다리는 것: (uuid, 이름, 목록부터 기록할지)
    queue: Vec<(String, String, bool)>,
}

type Pair = (Analysis, compare::Diff);

pub struct Core {
    dir: PathBuf,
    job: Mutex<Job>,
    stop: AtomicBool,
    vols: Mutex<HashMap<(PathBuf, u64), Option<Volume>>>,
    /// 마지막으로 확인한 외장하드. 디스크 정보를 읽는 데 몇 초 걸릴 수 있어 화면은 이것만 본다.
    known: Mutex<Option<Vec<Volume>>>,
    imported: Mutex<i64>,
    /// 마지막으로 견준 결과와 그때의 기록들
    #[allow(clippy::type_complexity)]
    compared: Mutex<Option<((usize, Vec<(i64, i64)>), Arc<Analysis>)>>,
    /// 해시를 새로 담은 횟수. 바뀌면 다시 견준다.
    printed: AtomicUsize,
    /// 마지막으로 견준 두 기록
    #[allow(clippy::type_complexity)]
    paired: Mutex<Option<((usize, i64, i64), Arc<Pair>)>>,
}

struct Node {
    id: i64,
    parent: i64,
    name: String,
    kind: i64,
    size: i64,
    files: i64,
    mtime: Option<i64>,
    blocked: bool,
}

struct Target {
    key: String,
    dir: i64,
    name: String,
    kind: i64,
    size: i64,
    mtime: i64,
}

impl Core {
    /// old는 예전 앱의 기록 폴더다. 처음 켤 때 한 번 복사해 오고 원본은 건드리지 않는다.
    pub fn new(dir: PathBuf, old: Option<PathBuf>) -> Res<Arc<Self>> {
        fs::create_dir_all(&dir).map_err(e2s)?;
        let core = Core { dir, job: Default::default(), stop: AtomicBool::new(false), vols: Default::default(), known: Default::default(), imported: Mutex::new(0), compared: Default::default(), printed: AtomicUsize::new(0), paired: Default::default() };
        let con = core.open()?;
        con.execute_batch(SCHEMA).map_err(e2s)?;
        con.execute_batch(USER_SCHEMA).map_err(e2s)?;
        // 첫 버전에는 cover가 없었다.
        if con.prepare("SELECT seen_at FROM user.drive_extra").is_err() {
            con.execute_batch("ALTER TABLE user.drive_extra ADD COLUMN seen_at INTEGER").map_err(e2s)?; // 마지막으로 연결되어 있던 때
        }
        if con.prepare("SELECT cover FROM user.drive_extra").is_err() {
            con.execute_batch("ALTER TABLE user.drive_extra ADD COLUMN cover TEXT NOT NULL DEFAULT ''").map_err(e2s)?;
        }
        // 0.4까지는 해시가 없었다.
        if con.prepare("SELECT fp_total FROM scans").is_err() {
            con.execute_batch("ALTER TABLE scans ADD COLUMN fp_total INTEGER; ALTER TABLE scans ADD COLUMN fp_done INTEGER").map_err(e2s)?;
        }
        con.execute_batch(PV_SCHEMA).map_err(e2s)?;
        con.execute_batch(prints::SCHEMA).map_err(e2s)?;
        let fresh: i64 = con.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(e2s)?;
        if fresh == 0 {
            if let Some(old) = old.filter(|o| o.join("catalog.db").is_file()) {
                *core.imported.lock().unwrap() = core.import(&con, &old)?;
            }
            con.execute_batch("PRAGMA user_version=1").map_err(e2s)?;
        }
        Ok(Arc::new(core))
    }

    /// 목록, 사용자가 쓴 것, 미리보기를 파일 셋으로 나눈다. 목록을 기록하는 동안에도 메모를 저장할 수 있다.
    fn open(&self) -> Res<Connection> {
        let con = Connection::open(self.dir.join("catalog.db")).map_err(e2s)?;
        con.busy_timeout(Duration::from_secs(15)).map_err(e2s)?;
        for (file, name) in [("user.db", "user"), ("previews.db", "pv")] {
            con.execute(&format!("ATTACH ? AS {name}"), [self.dir.join(file).to_string_lossy()]).map_err(e2s)?;
        }
        Ok(con)
    }

    fn import(&self, con: &Connection, old: &Path) -> Res<i64> {
        // 원본을 여는 것만으로도 파일이 생길 수 있어 복사본을 연다.
        let tmp = self.dir.join("import-tmp");
        let _ = fs::remove_dir_all(&tmp);
        fs::create_dir_all(&tmp).map_err(e2s)?;
        for base in ["catalog.db", "memos.db"] {
            for tail in ["", "-wal"] {
                let f = format!("{base}{tail}");
                if old.join(&f).exists() {
                    fs::copy(old.join(&f), tmp.join(&f)).map_err(e2s)?;
                }
            }
        }
        con.create_scalar_function("kind_of", 1, FunctionFlags::SQLITE_UTF8 | FunctionFlags::SQLITE_DETERMINISTIC, |c| {
            Ok(kind_of(&c.get::<String>(0)?))
        })
        .map_err(e2s)?;
        let attach = |f: &str, n: &str| con.execute(&format!("ATTACH ? AS {n}"), [tmp.join(f).to_string_lossy()]).map_err(e2s);
        attach("catalog.db", "old")?;
        let memos = tmp.join("memos.db").exists();
        if memos {
            attach("memos.db", "oldm")?;
        }
        let run = || -> rusqlite::Result<i64> {
            con.execute_batch(
                "BEGIN;
                 INSERT INTO drives (id, uuid, name) SELECT id, uuid, name FROM old.drives;
                 INSERT INTO scans (id, drive_id, scanned_at, total, used, files, unreadable)
                   SELECT id, drive_id, scanned_at, total, used, files, unreadable FROM old.scans;
                 INSERT INTO nodes SELECT scan_id, id, parent, name, CASE WHEN is_dir THEN 0 ELSE kind_of(name) END,
                   size, files, mtime, blocked FROM old.nodes;",
            )?;
            if memos {
                con.execute_batch(
                    "INSERT INTO user.memos SELECT uuid, path, text FROM oldm.memos;
                     INSERT INTO user.drive_extra (uuid, info, note, photo, photo_at) SELECT uuid, info, note, photo, photo_at FROM oldm.drive_extra;",
                )?;
            }
            con.execute_batch("COMMIT")?;
            con.query_row("SELECT COUNT(*) FROM scans", [], |r| r.get(0))
        };
        let n = run().map_err(|e| {
            let _ = con.execute_batch("ROLLBACK");
            tl!("예전 기록을 옮기지 못했어요: {e}", "Couldn’t bring over the old scans: {e}")
        })?;
        let _ = con.execute_batch("DETACH old");
        if memos {
            let _ = con.execute_batch("DETACH oldm");
        }
        let _ = fs::remove_dir_all(&tmp);
        Ok(n)
    }

    /// 외장하드가 연결되거나 빠지는 것을 계속 지켜본다.
    pub fn watch(self: &Arc<Self>) {
        let me = self.clone();
        std::thread::spawn(move || loop {
            me.volumes();
            std::thread::sleep(Duration::from_secs(1));
        });
    }

    fn volumes(&self) -> Vec<Volume> {
        let v = platform::volumes(&mut self.vols.lock().unwrap());
        let old = self.known.lock().unwrap().replace(v.clone()).unwrap_or_default();
        for x in v.iter().filter(|x| !old.iter().any(|o| o.uuid == x.uuid)) {
            let _ = self.save_info(x); // 못 남겨도 다음에 연결할 때 다시 남긴다.
        }
        for x in old.iter().filter(|x| !v.iter().any(|n| n.uuid == x.uuid)) {
            let _ = self.open().and_then(|con| con.execute("UPDATE user.drive_extra SET seen_at=unixepoch() WHERE uuid=?", [&x.uuid]).map_err(e2s));
        }
        v
    }

    /// 연결하지 않았을 때도 보여 줄 제품 정보. 이번에 알아내지 못한 값은 예전 것을 그대로 둔다.
    fn save_info(&self, v: &Volume) -> Res<()> {
        self.open()?.execute("INSERT INTO user.drive_extra (uuid, info, seen_at) VALUES (?,?,unixepoch())
            ON CONFLICT (uuid) DO UPDATE SET info=json_patch(info, excluded.info), seen_at=excluded.seen_at", params![v.uuid, v.info.to_string()]).map_err(e2s)?;
        Ok(())
    }

    fn volume(&self, uuid: &str) -> Res<Volume> {
        self.volumes().into_iter().find(|v| v.uuid == uuid).ok_or_else(|| tl!("외장하드가 연결되어 있지 않아요.", "The drive isn’t connected."))
    }

    // ── 화면이 부르는 명령 ──

    pub fn api(self: &Arc<Self>, cmd: &str, a: &Value) -> Res<Value> {
        let int = |k: &str| a[k].as_i64().ok_or_else(|| format!("missing {k}"));
        let text = |k: &str| a[k].as_str().ok_or_else(|| format!("missing {k}"));
        match cmd {
            "state" => self.state(),
            "children" => self.children(int("scan")?, int("parent")?),
            "path" => Ok(json!(path_of(&self.open()?, int("scan")?, int("node")?)?)),
            "search" => self.search(text("q")?, text("kind")?, a["by"].as_str().unwrap_or(""), a["down"].as_bool().unwrap_or(false)),
            "searchTree" => self.search_tree(text("q")?, text("kind")?, int("scan")?, int("parent")?),
            "dups" => self.dups(a["across"].as_bool().unwrap_or(false), a["by"].as_str().unwrap_or("extra"), a["down"].as_bool().unwrap_or(true)),
            "big" => self.big(a["folders"].as_bool().unwrap_or(false), int("min")?, text("uuid")?),
            "marks" => self.marks(),
            "twins" => self.twins(int("scan")?, int("id")?),
            "alone" => self.alone(text("uuid")?),
            "export" => self.export(a),
            "preview" => self.preview(int("scan")?, int("node")?),
            "memo" => self.save_memo(int("scan")?, int("node")?, text("text")?),
            "contents" => self.contents(int("scan")?),
            "lang" => {
                set_english(a["en"].as_bool().unwrap_or(false));
                Ok(Value::Null)
            }
            "storage" => self.storage(),
            "openStorage" => platform::reveal(&self.dir.join("catalog.db")).map(|_| Value::Null),
            "note" => self.save_note(text("uuid")?, text("text")?),
            "tag" => self.set_tag(int("scan")?, int("node")?, text("tag")?, a["on"].as_bool().unwrap_or(true)),
            "tagged" => self.tagged(text("tag")?),
            "tagEdit" => self.edit_tag(text("tag")?, text("name")?, int("color")?),
            "tagDelete" => self.delete_tag(text("tag")?),
            "compare" => self.compare(int("a")?, int("b")?, int("part")? as usize, a["by"].as_str().unwrap_or("size"), a["down"].as_bool().unwrap_or(true)),
            "cover" => self.set_cover(text("uuid")?, text("cover")?, a["photo"].as_str()),
            "reveal" => self.reveal(int("scan")?, int("node")?),
            "openDrive" => self.open_drive(text("uuid")?),
            "eject" => self.eject(text("uuid")?),
            "scan" => self.start(self.volume(text("uuid")?)?, true),
            "capture" => self.start(self.volume(text("uuid")?)?, false),
            "unqueue" => {
                let uuid = text("uuid")?;
                self.job.lock().unwrap().queue.retain(|q| q.0 != uuid);
                Ok(Value::Null)
            }
            "stop" => {
                // 누르는 사이에 다음 드라이브로 넘어갔으면 그것을 멈추지 않는다.
                let (j, uuid) = (self.job.lock().unwrap(), a["uuid"].as_str());
                if uuid.is_none_or(|u| u == j.uuid) {
                    self.stop.store(true, SeqCst);
                }
                Ok(Value::Null)
            }
            "delete" => self.delete(int("scan")?),
            "docs" => self.set_docs(text("uuid")?, a["off"].as_bool().unwrap_or(false)),
            _ => Err("unknown command".into()),
        }
    }

    fn state(&self) -> Res<Value> {
        let con = self.open()?;
        let mut drives: Vec<Value> = rows(&con, "SELECT id, uuid, name, docs_off FROM drives ORDER BY name COLLATE NOCASE", [], |r| {
            Ok(json!({"id": r.get::<_, i64>(0)?, "uuid": r.get::<_, String>(1)?, "name": r.get::<_, String>(2)?,
                      "docsOff": r.get::<_, bool>(3)?, "connected": false, "scans": []}))
        })?;
        for d in &mut drives {
            d["scans"] = json!(rows(&con, "SELECT id, scanned_at, total, used, files, unreadable, pv_total, pv_done, fp_total, fp_done
                FROM scans WHERE drive_id=? ORDER BY id DESC", [d["id"].as_i64()], |r| {
                Ok(json!({"id": r.get::<_, i64>(0)?, "at": r.get::<_, i64>(1)?, "total": r.get::<_, i64>(2)?, "used": r.get::<_, i64>(3)?,
                          "files": r.get::<_, i64>(4)?, "unreadable": r.get::<_, i64>(5)?,
                          "pvTotal": r.get::<_, Option<i64>>(6)?, "pvDone": r.get::<_, Option<i64>>(7)?,
                          "fpTotal": r.get::<_, Option<i64>>(8)?, "fpDone": r.get::<_, Option<i64>>(9)?}))
            })?);
        }
        let known = self.known.lock().unwrap().clone();
        let ready = known.is_some();
        for v in known.unwrap_or_default() {
            match drives.iter_mut().find(|d| d["uuid"] == v.uuid.as_str()) {
                Some(d) => d["connected"] = json!(true),
                None => drives.push(json!({"id": null, "uuid": v.uuid, "name": unique_name(&con, &v.uuid, &v.name)?, "docsOff": false, "connected": true, "scans": []})),
            }
            if let (Some(d), Some((total, used))) = (drives.iter_mut().find(|d| d["uuid"] == v.uuid.as_str()), v.usage) {
                d["now"] = json!({"total": total, "used": used});
            }
        }
        let extra = rows(&con, "SELECT uuid, info, cover, CASE WHEN photo IS NOT NULL THEN rowid || '/' || photo_at END, note, seen_at FROM user.drive_extra", [], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?, r.get::<_, Option<String>>(3)?, r.get::<_, String>(4)?, r.get::<_, Option<i64>>(5)?))
        })?;
        for d in &mut drives {
            let x = extra.iter().find(|x| d["uuid"] == x.0.as_str());
            d["info"] = x.and_then(|x| serde_json::from_str(&x.1).ok()).unwrap_or(json!({}));
            d["cover"] = json!(x.map_or("", |x| &x.2));
            d["note"] = json!(x.map_or("", |x| &x.4));
            d["seen"] = json!(x.and_then(|x| x.5));
            d["photo"] = json!(x.and_then(|x| x.3.clone()));
        }
        let tags = rows(&con, "SELECT l.name, l.color, COUNT(t.tag) FROM user.tag_list l LEFT JOIN user.tags t ON t.tag = l.name GROUP BY l.name ORDER BY l.name COLLATE NOCASE", [],
            |r| Ok(json!({"name": r.get::<_, String>(0)?, "color": r.get::<_, i64>(1)?, "count": r.get::<_, i64>(2)?})))?;
        let j = self.job.lock().unwrap().clone();
        Ok(json!({"drives": drives, "tags": tags, "ready": ready, "imported": *self.imported.lock().unwrap(), "printed": self.printed.load(SeqCst),
            "job": {"running": j.running, "uuid": j.uuid, "phase": j.phase, "done": j.done, "total": j.total, "error": j.error, "fails": j.fails,
                "queue": j.queue.iter().map(|q| &q.0).collect::<Vec<_>>()}}))
    }

    fn children(&self, scan: i64, parent: i64) -> Res<Value> {
        let con = self.open()?;
        let (drive, uuid) = drive_of(&con, scan)?;
        let path = path_of(&con, scan, parent)?;
        let folder = path.last().map_or("", |x| x["name"].as_str().unwrap()).to_string();
        let prefix: String = path.iter().map(|x| format!("{}/", x["name"].as_str().unwrap())).collect();
        let items = rows(&con, "SELECT n.id, n.name, n.kind, n.size, n.files, n.mtime, n.blocked, p.status,
              EXISTS (SELECT 1 FROM user.memos m WHERE m.uuid = ?4 AND m.path = ?5 || n.name),
              (SELECT group_concat(t.tag, char(10)) FROM user.tags t WHERE t.uuid = ?4 AND t.path = ?5 || n.name)
            FROM nodes n LEFT JOIN pv.previews p ON n.kind BETWEEN 1 AND 3 AND p.drive_id = ?3
              AND p.key = ?6 || '/' || n.name || '|' || n.size || '|' || n.mtime
            WHERE n.scan_id = ?1 AND n.parent = ?2 ORDER BY n.kind > 0, n.name COLLATE NOCASE, n.id",
            params![scan, parent, drive, uuid, prefix, folder], item)?;
        Ok(json!(items))
    }

    /// 찾은 것을 by 순서로 앞에서부터 준다. 개수와 드라이브마다의 수는 전체를 센다.
    fn search(&self, q: &str, kind: &str, by: &str, down: bool) -> Res<Value> {
        let Some((like, words)) = like(q) else { return Ok(json!({"items": [], "counts": {}, "drives": []})) };
        let con = self.open()?;
        let from = format!("FROM nodes n JOIN scans s ON s.id = n.scan_id JOIN drives d ON d.id = s.drive_id
            WHERE n.scan_id IN (SELECT MAX(id) FROM scans GROUP BY drive_id) AND {like}");
        let args = rusqlite::params_from_iter(words.iter());
        let mut counts = json!({"all": 0, "drives": 0});
        for (k, n) in rows(&con, &format!("SELECT n.kind, COUNT(*) {from} GROUP BY n.kind"), args.clone(), |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?)))? {
            counts[k.to_string()] = json!(n);
            counts["all"] = json!(counts["all"].as_i64().unwrap() + n);
        }
        let only = only(kind);
        let drives = rows(&con, &format!("SELECT s.id, d.name, COUNT(*) {from}{only} GROUP BY s.id ORDER BY d.name COLLATE NOCASE"), args.clone(), |r| {
            Ok(json!({"scan": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?, "found": r.get::<_, i64>(2)?}))
        })?;
        counts["drives"] = json!(con.query_row(&format!("SELECT COUNT(DISTINCT d.id) {from}"), args.clone(), |r| r.get::<_, i64>(0)).map_err(e2s)?);
        let dir = if down { "DESC" } else { "ASC" };
        let sort = match by {
            "name" => format!("n.kind > 0, n.name COLLATE NOCASE {dir}"),
            "drive" => format!("d.name COLLATE NOCASE {dir}, n.name COLLATE NOCASE"),
            "size" => format!("n.size {dir}"),
            "mtime" => format!("n.mtime {dir}"),
            _ => "n.kind > 0, d.name COLLATE NOCASE, n.name COLLATE NOCASE".into(),
        };
        // 위치는 이름을 이어 붙여야 알 수 있어 모두 읽은 뒤에 줄을 세운다.
        let limit = if by == "where" { -1 } else { SHOW_MAX as i64 };
        let mut found = rows(&con, &format!("SELECT n.scan_id, n.id, n.parent, n.name, n.kind, n.size, n.files, n.mtime, n.blocked
            {from}{only} ORDER BY {sort}, n.scan_id, n.id LIMIT {limit}"), args, far_item)?;
        let mut far = Far::new(&con)?;
        if by == "where" {
            let mut v = found.into_iter().map(|x| Ok((far.folder(x.scan, x.parent)?.join(" / ").to_lowercase(), x))).collect::<Res<Vec<_>>>()?;
            v.sort_by(|a, b| if down { b.0.cmp(&a.0) } else { a.0.cmp(&b.0) });
            found = v.into_iter().take(SHOW_MAX).map(|x| x.1).collect();
        }
        let items = found.iter().map(|x| far.json(x)).collect::<Res<Vec<_>>>()?;
        Ok(json!({"items": items, "counts": counts, "drives": drives}))
    }

    /// 찾은 것이 들어 있는 가지만 남긴 폴더의 내용. 찾은 폴더 안으로 들어가면 모두 보여 준다.
    fn search_tree(&self, q: &str, kind: &str, scan: i64, parent: i64) -> Res<Value> {
        let Some((like, words)) = like(q) else { return Ok(json!([])) };
        let con = self.open()?;
        let hits: HashMap<i64, i64> = rows(&con, &format!("SELECT n.id, n.parent FROM nodes n WHERE {like}{} AND n.scan_id = {scan}", only(kind)),
            rusqlite::params_from_iter(words.iter()), |r| Ok((r.get(0)?, r.get(1)?)))?.into_iter().collect();
        let all = self.children(scan, parent)?;
        if path_of(&con, scan, parent)?.iter().any(|x| hits.contains_key(&x["id"].as_i64().unwrap())) {
            return Ok(all);
        }
        let up: HashMap<i64, i64> = rows(&con, "SELECT id, parent FROM nodes WHERE scan_id=? AND kind=0", [scan], |r| Ok((r.get(0)?, r.get(1)?)))?.into_iter().collect();
        let mut inside: HashMap<i64, i64> = HashMap::new();
        for p in hits.values() {
            let mut p = *p;
            while p != 0 {
                *inside.entry(p).or_default() += 1;
                p = up[&p];
            }
        }
        let Value::Array(mut v) = all else { unreachable!() };
        v.retain_mut(|x| {
            let id = x["id"].as_i64().unwrap();
            let n = inside.get(&id).copied().unwrap_or(0);
            x["found"] = json!(n);
            n > 0 || hits.contains_key(&id)
        });
        Ok(json!(v))
    }

    // ── 모든 드라이브 견주기 ──

    /// 기록이 바뀌지 않았으면 앞에서 견준 결과를 다시 쓴다.
    fn analysis(&self, con: &Connection) -> Res<Arc<Analysis>> {
        let key = (self.printed.load(SeqCst), rows(con, "SELECT id, scanned_at FROM scans ORDER BY id", [], |r| Ok((r.get(0)?, r.get(1)?)))?);
        let mut last = self.compared.lock().unwrap();
        if let Some((_, a)) = last.as_ref().filter(|x| x.0 == key) {
            return Ok(a.clone());
        }
        let a = Arc::new(Analysis::new(con, &[])?);
        *last = Some((key, a.clone()));
        Ok(a)
    }

    fn dups(&self, across: bool, by: &str, down: bool) -> Res<Value> {
        let con = self.open()?;
        let a = self.analysis(&con)?;
        let mut found = a.dups(across); // 겹친 용량이 큰 순서
        let first = |n: &usize| &a.items[a.groups[*n][0] as usize];
        match by {
            "name" => found.sort_by_cached_key(|n| first(n).name.to_lowercase()),
            "count" => found.sort_by_key(|n| a.groups[*n].len()),
            "size" => found.sort_by_key(|n| first(n).size),
            _ => found.reverse(),
        }
        if down {
            found.reverse();
        }
        let mut far = Far::new(&con)?;
        let mut items = Vec::new();
        for n in found.iter().take(SHOW_MAX) {
            let g = &a.groups[*n];
            let mut at = g.iter().take(PLACES_MAX).map(|i| far.json(&FarItem::of(&a, *i as usize))).collect::<Res<Vec<_>>>()?;
            at.sort_by_key(|x| (x["drive"].as_str().unwrap().to_lowercase(), x["where"].as_str().unwrap().to_string()));
            // 미리보기가 있는 것을 앞세운다.
            let mut x = at.iter().find(|x| x["pv"] == true).unwrap_or(&at[0]).clone();
            x["extra"] = json!(a.extra(g, across));
            x["count"] = json!(g.len());
            x["places"] = json!(at);
            items.push(x);
        }
        Ok(json!({"items": items, "count": found.len(), "sum": a.dup_total(across)}))
    }

    /// 중복 표시를 붙일 항목. 기록마다 [같은 것, 같을 수 있는 것]의 번호를 준다.
    fn marks(&self) -> Res<Value> {
        let a = self.analysis(&self.open()?)?;
        let ids = |r: std::ops::Range<usize>, m: u8| r.filter(|i| a.mark(*i) == m).map(|i| a.items[i].id).collect::<Vec<_>>();
        Ok(a.drives.iter().map(|d| (d.scan.to_string(), json!([ids(d.range.clone(), 2), ids(d.range.clone(), 1)]))).collect::<serde_json::Map<_, _>>().into())
    }

    fn twins(&self, scan: i64, id: i64) -> Res<Value> {
        let con = self.open()?;
        let a = self.analysis(&con)?;
        let found = a.find(scan, id).map(|i| a.twins(i)).unwrap_or_default();
        let mut far = Far::new(&con)?;
        let items = found.iter().take(PLACES_MAX).map(|(i, same)| {
            let mut x = far.json(&FarItem::of(&a, *i))?;
            x["same"] = json!(same);
            x["hash"] = json!(a.hashed(a.find(scan, id).unwrap(), *i));
            Ok(x)
        }).collect::<Res<Vec<_>>>()?;
        Ok(json!({"items": items, "count": found.len()}))
    }

    fn big(&self, folders: bool, min: i64, uuid: &str) -> Res<Value> {
        let con = self.open()?;
        let a = self.analysis(&con)?;
        let found = a.big(folders, min, uuid);
        let mut far = Far::new(&con)?;
        let items = found.iter().take(SHOW_MAX).map(|i| far.json(&FarItem::of(&a, *i))).collect::<Res<Vec<_>>>()?;
        Ok(json!({"items": items, "count": found.len(), "sum": found.iter().map(|i| a.items[*i].size).sum::<i64>()}))
    }

    /// uuid가 비어 있으면 드라이브마다의 합계를, 있으면 그 드라이브의 목록을 준다.
    fn alone(&self, uuid: &str) -> Res<Value> {
        let con = self.open()?;
        let a = self.analysis(&con)?;
        if uuid.is_empty() {
            return Ok(json!(a.drives.iter().map(|d| { let (only, safe) = a.split(d); json!({"uuid": d.uuid, "only": only, "safe": safe}) }).collect::<Vec<_>>()));
        }
        let d = a.drives.iter().find(|d| d.uuid == uuid).ok_or_else(|| tl!("없는 기록이에요.", "This scan doesn’t exist."))?;
        let found = a.alone(d);
        let mut far = Far::new(&con)?;
        let items = found.iter().take(SHOW_MAX).map(|i| far.json(&FarItem::of(&a, *i))).collect::<Res<Vec<_>>>()?;
        Ok(json!({"items": items, "count": found.len(), "sum": a.split(d).0}))
    }

    /// 앱의 자료가 있는 디스크, 곧 맥 안의 폴더만 받는다.
    fn only_this_mac(&self, dir: &Path) -> Res<()> {
        let dev = platform::device(dir).ok_or_else(|| tl!("고른 폴더를 찾을 수 없어요.", "Couldn’t find that folder."))?;
        if platform::device(&self.dir) != Some(dev) {
            return Err(tl!("외장하드에는 저장하지 않아요. 맥 안의 폴더를 골라 주세요.", "Nothing is saved to external drives. Choose a folder on this Mac."));
        }
        Ok(())
    }

    /// dir가 없으면 파일을 만들지 않고 크기만 알려 준다.
    fn export(&self, a: &Value) -> Res<Value> {
        let con = self.open()?;
        let uuids: Vec<String> = a["drives"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).map(String::from).collect();
        let on = |k: &str| a[k].as_bool().unwrap_or(false);
        let data = if uuids.is_empty() { self.analysis(&con)? } else { Arc::new(Analysis::new(&con, &uuids)?) };
        let mut made = Vec::new();
        if on("summary") {
            made.push(("summary", tl!("외장하드_요약", "drive_summary"), "md", export::summary(&con, &data, on("memos"))?));
        }
        if on("list") {
            made.push(("list", tl!("외장하드_파일목록", "drive_files"), "csv", export::list(&con, &data, on("memos"))?));
        }
        let Some(dir) = a["dir"].as_str().map(PathBuf::from) else {
            return Ok(made.iter().map(|m| (m.0.to_string(), json!(m.3.len()))).collect::<serde_json::Map<_, _>>().into());
        };
        // 외장하드에는 아무것도 쓰지 않는다.
        self.only_this_mac(&dir)?;
        let day: String = con.query_row("SELECT date('now', 'localtime')", [], |r| r.get(0)).map_err(e2s)?;
        let mut paths = Vec::new();
        for (_, name, ext, text) in made {
            paths.push(save_new(&dir, &format!("{name}_{day}"), ext, &text)?);
        }
        if let (Some(p), true) = (paths.first(), on("show")) {
            platform::reveal(p)?;
        }
        Ok(json!(paths))
    }

    /// 선택한 파일의 미리보기 상태와 메모. 연결된 외장하드인데 아직 담지 않았으면 바로 만든다.
    fn preview(&self, scan: i64, node: i64) -> Res<Value> {
        let con = self.open()?;
        let (drive, uuid) = drive_of(&con, scan)?;
        let path = names_of(&con, scan, node)?;
        let (name, kind, size, mtime) = con.query_row("SELECT name, kind, size, mtime FROM nodes WHERE scan_id=? AND id=?", [scan, node],
            |r| Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?, r.get::<_, Option<i64>>(3)?))).map_err(e2s)?;
        let memo: String = con.query_row("SELECT text FROM user.memos WHERE uuid=? AND path=?", params![uuid, path.join("/")], |r| r.get(0))
            .optional().map_err(e2s)?.unwrap_or_default();
        let parent = if path.len() > 1 { path[path.len() - 2].as_str() } else { "" };
        let mut out = json!({"memo": memo, "status": "unsupported", "where": path[..path.len() - 1].join(" / ")});
        if !(1..=3).contains(&kind) {
            return Ok(out);
        }
        let docs_off: bool = con.query_row("SELECT docs_off FROM drives WHERE id=?", [drive], |r| r.get(0)).map_err(e2s)?;
        if kind == 3 && docs_off {
            out["status"] = json!("off");
            return Ok(out);
        }
        let info: Option<Option<String>> = con.query_row("SELECT info FROM pv.prints WHERE drive_id=? AND id=?",
            [drive, prints::id_of(&path.join("/"), size, mtime.unwrap_or(0))], |r| r.get(0)).optional().map_err(e2s)?;
        out["info"] = info.flatten().and_then(|i| serde_json::from_str(&i).ok()).unwrap_or(Value::Null);
        let key = key_of(parent, &name, size, mtime.unwrap_or(0));
        let find = || con.query_row("SELECT status, w, h, seconds FROM pv.previews WHERE drive_id=? AND key=?", params![drive, key], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, Option<i64>>(1)?, r.get::<_, Option<i64>>(2)?, r.get::<_, Option<f64>>(3)?))
        }).optional().map_err(e2s);
        let mut row = find()?;
        if row.is_none_or(|r| r.0 == SKIPPED) {
            if let Ok(v) = self.volume(&uuid) {
                let t = Target { key: key.clone(), dir: 0, name, kind, size, mtime: mtime.unwrap_or(0) };
                let made = capture(&v.mount, &path, &t);
                if platform::device(&v.mount).is_some() {
                    store(&con, drive, &t, &made)?;
                    row = find()?;
                }
            }
        }
        out["status"] = json!(match row.map(|r| r.0) {
            Some(READY) => "ready",
            Some(NONE) => "none",
            Some(SKIPPED) => "skipped",
            Some(_) => "changed",
            None => "pending",
        });
        if let Some((_, w, h, s)) = row {
            out["w"] = json!(w);
            out["h"] = json!(h);
            out["seconds"] = json!(s);
        }
        Ok(out)
    }

    /// 화면이 그림을 부르는 주소: <기록>/<항목> 또는 cover/<번호>/<바꾼 때>
    pub fn image(&self, path: &str) -> Option<Vec<u8>> {
        let mut p = path.trim_matches('/').split('/');
        match p.next()? {
            "cover" => {
                let id: i64 = p.next()?.parse().ok()?;
                self.open().ok()?.query_row("SELECT photo FROM user.drive_extra WHERE rowid=? AND photo IS NOT NULL", [id], |r| r.get(0)).ok()
            }
            scan => self.jpeg(scan.parse().ok()?, p.next()?.parse().ok()?),
        }
    }

    /// 종류마다의 [종류, 개수, 크기]
    fn contents(&self, scan: i64) -> Res<Value> {
        Ok(json!(rows(&self.open()?, "SELECT kind, COUNT(*), SUM(size) FROM nodes WHERE scan_id=? AND kind>0 GROUP BY kind", [scan],
            |r| Ok(json!([r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?])))?))
    }

    /// photo는 base64로 적은 그림 파일이다. 아이콘으로 바꿔도 넣어 둔 사진은 남겨 둔다.
    fn set_cover(&self, uuid: &str, cover: &str, photo: Option<&str>) -> Res<Value> {
        let con = self.open()?;
        if let Some(p) = photo {
            let jpeg = STANDARD.decode(p).ok().and_then(|b| platform::shrink(&b)).ok_or_else(|| tl!("이 사진은 읽을 수 없어요. 다른 사진을 골라 주세요.", "This photo can’t be read. Choose another one."))?;
            let now = std::time::SystemTime::now().duration_since(UNIX_EPOCH).map_err(e2s)?.as_millis() as i64;
            con.execute("INSERT INTO user.drive_extra (uuid, photo, photo_at, cover) VALUES (?,?,?,?)
                ON CONFLICT (uuid) DO UPDATE SET photo=excluded.photo, photo_at=excluded.photo_at, cover=excluded.cover", params![uuid, jpeg, now, cover])
        } else {
            con.execute("INSERT INTO user.drive_extra (uuid, cover) VALUES (?,?) ON CONFLICT (uuid) DO UPDATE SET cover=excluded.cover", [uuid, cover])
        }
        .map_err(e2s)?;
        Ok(Value::Null)
    }

    fn jpeg(&self, scan: i64, node: i64) -> Option<Vec<u8>> {
        let con = self.open().ok()?;
        con.query_row("SELECT p.jpeg FROM nodes n JOIN scans s ON s.id = n.scan_id
              LEFT JOIN nodes f ON f.scan_id = n.scan_id AND f.id = n.parent
              JOIN pv.previews p ON p.drive_id = s.drive_id
                AND p.key = COALESCE(f.name, '') || '/' || n.name || '|' || n.size || '|' || n.mtime
            WHERE n.scan_id=? AND n.id=? AND p.status=0", [scan, node], |r| r.get(0)).ok()
    }

    fn save_memo(&self, scan: i64, node: i64, text: &str) -> Res<Value> {
        let con = self.open()?;
        let text = text.trim();
        if text.chars().count() > MEMO_MAX {
            return Err(tl!("메모는 {MEMO_MAX}자까지 쓸 수 있어요.", "Notes can be up to {MEMO_MAX} characters."));
        }
        let (_, uuid) = drive_of(&con, scan)?;
        let path = names_of(&con, scan, node)?.join("/");
        if text.is_empty() {
            con.execute("DELETE FROM user.memos WHERE uuid=? AND path=?", params![uuid, path])
        } else {
            con.execute("INSERT INTO user.memos VALUES (?,?,?) ON CONFLICT (uuid, path) DO UPDATE SET text=excluded.text", params![uuid, path, text])
        }
        .map_err(e2s)?;
        Ok(Value::Null)
    }

    /// 이 맥에 담아 둔 것들의 크기
    fn storage(&self) -> Res<Value> {
        let size = |n: &str| ["", "-wal"].iter().filter_map(|x| std::fs::metadata(self.dir.join(format!("{n}.db{x}"))).ok()).map(|m| m.len()).sum::<u64>();
        Ok(json!({"dir": self.dir, "list": size("catalog"), "previews": size("previews"), "user": size("user")}))
    }

    fn save_note(&self, uuid: &str, text: &str) -> Res<Value> {
        let text = text.trim();
        if text.chars().count() > MEMO_MAX {
            return Err(tl!("메모는 {MEMO_MAX}자까지 쓸 수 있어요.", "Notes can be up to {MEMO_MAX} characters."));
        }
        self.open()?.execute("INSERT INTO user.drive_extra (uuid, note) VALUES (?,?) ON CONFLICT (uuid) DO UPDATE SET note=excluded.note", [uuid, text]).map_err(e2s)?;
        Ok(Value::Null)
    }

    /// 처음 쓰는 태그면 덜 쓴 색으로 만든다. 바뀐 뒤의 태그들을 준다.
    fn set_tag(&self, scan: i64, node: i64, tag: &str, on: bool) -> Res<Value> {
        let con = self.open()?;
        let tag = tag_name(tag)?;
        let (_, uuid) = drive_of(&con, scan)?;
        let path = names_of(&con, scan, node)?.join("/");
        if on {
            let color = (0..TAG_COLORS).map(|c| con.query_row("SELECT COUNT(*) FROM user.tag_list WHERE color=?", [c], |r| r.get::<_, i64>(0)).map(|n| (n, c)))
                .collect::<rusqlite::Result<Vec<_>>>().map_err(e2s)?.into_iter().min().unwrap().1;
            con.execute("INSERT OR IGNORE INTO user.tag_list VALUES (?,?)", params![tag, color]).map_err(e2s)?;
            con.execute("INSERT OR IGNORE INTO user.tags VALUES (?,?,?)", [&uuid, &path, &tag]).map_err(e2s)?;
        } else {
            con.execute("DELETE FROM user.tags WHERE uuid=? AND path=? AND tag=?", [&uuid, &path, &tag]).map_err(e2s)?;
        }
        Ok(json!(split_tags(con.query_row("SELECT group_concat(tag, char(10)) FROM user.tags WHERE uuid=? AND path=?", [&uuid, &path], |r| r.get(0)).map_err(e2s)?)))
    }

    /// 이미 있는 이름으로 바꾸면 두 태그를 합친다.
    fn edit_tag(&self, tag: &str, name: &str, color: i64) -> Res<Value> {
        let (con, name, color) = (self.open()?, tag_name(name)?, color.clamp(0, TAG_COLORS - 1));
        let tx = con.unchecked_transaction().map_err(e2s)?;
        if name != tag {
            tx.execute("INSERT OR IGNORE INTO user.tag_list VALUES (?,?)", params![name, color]).map_err(e2s)?;
            tx.execute("INSERT OR IGNORE INTO user.tags SELECT uuid, path, ? FROM user.tags WHERE tag=?", [name.as_str(), tag]).map_err(e2s)?;
            tx.execute("DELETE FROM user.tags WHERE tag=?", [tag]).map_err(e2s)?;
            tx.execute("DELETE FROM user.tag_list WHERE name=?", [tag]).map_err(e2s)?;
        } else {
            tx.execute("UPDATE user.tag_list SET color=? WHERE name=?", params![color, name]).map_err(e2s)?;
        }
        tx.commit().map_err(e2s)?;
        Ok(json!(name))
    }

    fn delete_tag(&self, tag: &str) -> Res<Value> {
        let con = self.open()?;
        let tx = con.unchecked_transaction().map_err(e2s)?;
        tx.execute("DELETE FROM user.tags WHERE tag=?", [tag]).map_err(e2s)?;
        tx.execute("DELETE FROM user.tag_list WHERE name=?", [tag]).map_err(e2s)?;
        tx.commit().map_err(e2s)?;
        Ok(Value::Null)
    }

    /// 태그가 붙은 것을 드라이브마다 가장 최근 기록에서 찾는다. 비어 있으면 모든 태그를 본다.
    fn tagged(&self, tag: &str) -> Res<Value> {
        let con = self.open()?;
        let list = rows(&con, "SELECT DISTINCT t.uuid, t.path, (SELECT MAX(s.id) FROM scans s JOIN drives d ON d.id = s.drive_id WHERE d.uuid = t.uuid)
            FROM user.tags t WHERE ?1 = '' OR t.tag = ?1", [tag], |r| Ok((r.get::<_, String>(1)?, r.get::<_, Option<i64>>(2)?)))?;
        let mut far = Far::new(&con)?;
        let mut items = Vec::new();
        'all: for (path, scan) in &list {
            let Some(scan) = scan else { continue };
            let mut id = 0;
            for name in path.split('/') {
                let next = con.prepare_cached("SELECT id FROM nodes WHERE scan_id=? AND parent=? AND name=?")
                    .and_then(|mut s| s.query_row(params![scan, id, name], |r| r.get::<_, i64>(0)).optional()).map_err(e2s)?;
                let Some(next) = next else { continue 'all };
                id = next;
            }
            let x = con.query_row("SELECT scan_id, id, parent, name, kind, size, files, mtime, blocked FROM nodes WHERE scan_id=? AND id=?", [*scan, id], far_item).map_err(e2s)?;
            items.push(far.json(&x)?);
        }
        Ok(json!({"count": items.len(), "missing": list.len() - items.len(), "items": items}))
    }

    /// part: 0 B에만, 1 A에만, 2 같은 자리인데 다른 것, 3 옮긴 것(같은 드라이브) 또는 둘 다 있는 것(다른 드라이브)
    fn compare(&self, a: i64, b: i64, part: usize, by: &str, down: bool) -> Res<Value> {
        let con = self.open()?;
        let across = drive_of(&con, a)?.0 != drive_of(&con, b)?.0;
        if a == b || part > 3 {
            return Err(tl!("서로 다른 두 기록을 골라 주세요.", "Choose two different scans."));
        }
        let key = (self.printed.load(SeqCst), a, b);
        let pair = {
            let mut last = self.paired.lock().unwrap();
            match last.as_ref().filter(|x| x.0 == key) {
                Some((_, p)) => p.clone(),
                None => {
                    let all = Analysis::pair(&con, a, b)?;
                    let d = compare::diff(&all, a, b, across);
                    let p = Arc::new((all, d));
                    *last = Some((key, p.clone()));
                    p
                }
            }
        };
        let (all, d) = &*pair;
        let parts = d.rows.iter().map(|r| json!({"count": r.len(), "files": r.iter().map(|x| all.items[x.i].files).sum::<i64>(),
            "size": r.iter().map(|x| all.items[x.i].size).sum::<i64>()})).collect::<Vec<_>>();
        let mut v: Vec<&compare::Row> = d.rows[part].iter().collect();
        match by {
            "name" => v.sort_by_cached_key(|x| all.items[x.i].name.to_lowercase()),
            "mtime" => v.sort_by_key(|x| all.items[x.i].mtime),
            _ => v.sort_by_key(|x| all.items[x.i].size),
        }
        if down {
            v.reverse();
        }
        let mut far = Far::new(&con)?;
        let lone: Vec<usize> = v.iter().take(SHOW_MAX).filter(|r| part == 3 && r.other.is_none()).map(|r| r.i).collect();
        let copies = if lone.is_empty() { Default::default() } else { compare::copies(all, &lone) };
        let items = v.iter().take(SHOW_MAX).map(|r| {
            let mut x = far.json(&FarItem::of(all, r.i))?;
            // 통째로 같은 폴더가 없으면 안에 있는 파일의 사본이 있는 자리를 준다.
            if let Some(n) = r.other.or_else(|| copies.get(&r.i).copied()) {
                let o = far.json(&FarItem::of(all, n))?;
                x["pair"] = json!({"scan": o["scan"], "id": o["id"], "parent": o["parent"], "loose": r.other.is_none(), "name": o["name"], "where": o["where"], "size": o["size"], "mtime": o["mtime"], "hash": all.hashed(r.i, n)});
            }
            Ok(x)
        }).collect::<Res<Vec<_>>>()?;
        Ok(json!({"across": across, "parts": parts, "same": d.same, "items": items, "count": v.len()}))
    }

    fn reveal(&self, scan: i64, node: i64) -> Res<Value> {
        let con = self.open()?;
        let v = self.volume(&drive_of(&con, scan)?.1)?;
        let path = real_path(&v.mount, &names_of(&con, scan, node)?).ok_or_else(|| tl!("지금 외장하드에는 없어요. 옮겼거나 이름을 바꿨을 수 있어요.", "It’s no longer on the drive. It may have been moved or renamed."))?;
        platform::reveal(&path)?;
        Ok(Value::Null)
    }

    fn set_docs(&self, uuid: &str, off: bool) -> Res<Value> {
        self.idle()?;
        let con = self.open()?;
        con.execute("UPDATE drives SET docs_off=? WHERE uuid=?", params![off, uuid]).map_err(e2s)?;
        if off {
            con.execute("DELETE FROM pv.previews WHERE kind=3 AND drive_id=(SELECT id FROM drives WHERE uuid=?)", [uuid]).map_err(e2s)?;
            shrink_db(&con);
        }
        let last: Option<(i64, i64)> = con.query_row("SELECT s.id, s.drive_id FROM scans s JOIN drives d ON d.id = s.drive_id
            WHERE d.uuid=? AND s.pv_total IS NOT NULL ORDER BY s.id DESC LIMIT 1", [uuid], |r| Ok((r.get(0)?, r.get(1)?))).optional().map_err(e2s)?;
        if let Some((scan, drive)) = last {
            let (all, left, _) = targets(&con, scan, drive)?;
            set_progress(&con, scan, all, all - left.len() as i64)?;
        }
        Ok(Value::Null)
    }

    fn delete(&self, scan: i64) -> Res<Value> {
        self.idle()?;
        let con = self.open()?;
        let (drive, _) = drive_of(&con, scan)?;
        let tx = con.unchecked_transaction().map_err(e2s)?;
        for sql in ["DELETE FROM last_scan WHERE id<?1", "INSERT INTO last_scan SELECT ?1 WHERE NOT EXISTS (SELECT 1 FROM last_scan)", "DELETE FROM nodes WHERE scan_id=?1", "DELETE FROM scans WHERE id=?1"] {
            tx.execute(sql, [scan]).map_err(e2s)?;
        }
        tx.execute("DELETE FROM drives WHERE id=?1 AND NOT EXISTS (SELECT 1 FROM scans WHERE drive_id=?1)", [drive]).map_err(e2s)?;
        // 남은 기록 어디에서도 쓰지 않는 미리보기를 지운다.
        tx.execute("DELETE FROM pv.previews WHERE drive_id=?1 AND key NOT IN (
            SELECT COALESCE(f.name, '') || '/' || n.name || '|' || n.size || '|' || n.mtime FROM nodes n
            LEFT JOIN nodes f ON f.scan_id = n.scan_id AND f.id = n.parent
            WHERE n.kind BETWEEN 1 AND 3 AND n.scan_id IN (SELECT id FROM scans WHERE drive_id=?1))", [drive]).map_err(e2s)?;
        prints::clean_up(&tx, drive)?;
        tx.commit().map_err(e2s)?;
        shrink_db(&con);
        Ok(Value::Null)
    }

    // ── 기록 작업 ──

    fn idle(&self) -> Res<()> {
        if self.job.lock().unwrap().running {
            return Err(tl!("기록하는 중이에요. 끝나거나 멈춘 뒤에 다시 해 주세요.", "A scan is running. Try again after it finishes or stops."));
        }
        Ok(())
    }

    /// 기록 중이거나 대기열에 있는 드라이브는 추출하지 못하게 막는다.
    fn eject_guard(&self, uuid: &str) -> Res<()> {
        let j = self.job.lock().unwrap();
        if j.running && j.uuid == uuid {
            return Err(tl!("기록하는 중에는 추출할 수 없어요. 기록이 끝나거나 멈춘 뒤에 추출해 주세요.", "Can’t eject while scanning. Wait until it finishes or stop the scan first."));
        }
        if j.queue.iter().any(|q| q.0 == uuid) {
            return Err(tl!("기록 차례를 기다리는 중에는 추출할 수 없어요. 먼저 대기에서 빼 주세요.", "Can’t eject while queued for scanning. Remove it from the queue first."));
        }
        Ok(())
    }

    fn open_drive(&self, uuid: &str) -> Res<Value> {
        let vol = self.volume(uuid)?;
        platform::open_folder(&vol.mount)?;
        Ok(Value::Null)
    }

    fn eject(&self, uuid: &str) -> Res<Value> {
        self.eject_guard(uuid)?;
        let vol = self.volume(uuid)?;
        self.eject_guard(uuid)?;
        platform::eject(&vol.mount)?;
        self.vols.lock().unwrap().retain(|(m, _), _| m != &vol.mount);
        if let Some(list) = self.known.lock().unwrap().as_mut() {
            list.retain(|v| v.uuid != uuid);
        }
        Ok(json!({ "name": vol.name }))
    }

    /// 다른 드라이브를 기록하는 중이면 줄을 세운다. 한 번에 하나씩만 읽어야 서로 느려지지 않는다.
    fn start(self: &Arc<Self>, vol: Volume, list: bool) -> Res<Value> {
        {
            let mut j = self.job.lock().unwrap();
            if j.running {
                if j.uuid != vol.uuid && !j.queue.iter().any(|q| q.0 == vol.uuid) {
                    j.queue.push((vol.uuid, vol.name, list));
                }
                return Ok(Value::Null);
            }
            self.begin(&mut j, &vol.uuid, list);
        }
        let me = self.clone();
        std::thread::spawn(move || {
            let mut now = (Ok(vol.clone()), vol.name, list);
            loop {
                let (vol, name, list) = now;
                let r = vol.and_then(|vol| {
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| me.run(&vol, list))).unwrap_or_else(|_| Err(tl!("기록하는 중에 문제가 생겼어요.", "Something went wrong while scanning.")))
                });
                let mut j = me.job.lock().unwrap();
                if let Err(e) = r {
                    j.error = Some(format!("{name}: {e}"));
                    j.fails += 1;
                }
                if j.queue.is_empty() {
                    j.running = false;
                    return;
                }
                let (uuid, name, list) = j.queue.remove(0);
                me.begin(&mut j, &uuid, list);
                drop(j);
                now = (me.volume(&uuid), name, list);
            }
        });
        Ok(Value::Null)
    }

    fn begin(&self, j: &mut Job, uuid: &str, list: bool) {
        self.stop.store(false, SeqCst);
        (j.running, j.uuid, j.phase, j.done, j.total) = (true, uuid.into(), if list { "list" } else { "preview" }, 0, 0);
    }

    fn run(&self, vol: &Volume, list: bool) -> Res<()> {
        let con = self.open()?;
        if list {
            self.save_scan(&con, vol)?;
            let mut j = self.job.lock().unwrap();
            j.phase = "preview";
            j.done = 0;
        }
        if list {
            // 그때 바뀌었거나 없던 파일도 다시 해 본다.
            con.execute("DELETE FROM pv.previews WHERE status=3 AND drive_id=(SELECT id FROM drives WHERE uuid=?)", [&vol.uuid]).map_err(e2s)?;
        }
        self.save_previews(&con, vol)?;
        {
            let mut j = self.job.lock().unwrap();
            (j.phase, j.done, j.total) = ("print", 0, 0);
        }
        if list {
            // 지난번에 읽지 못한 파일은 다시 해 본다.
            con.execute("DELETE FROM pv.prints WHERE hash=x'' AND drive_id=(SELECT id FROM drives WHERE uuid=?)", [&vol.uuid]).map_err(e2s)?;
        }
        self.save_prints(&con, vol)
    }

    fn last_scan(con: &Connection, vol: &Volume) -> Res<(i64, i64)> {
        con.query_row("SELECT s.id, s.drive_id FROM scans s JOIN drives d ON d.id = s.drive_id
            WHERE d.uuid=? ORDER BY s.id DESC LIMIT 1", [&vol.uuid], |r| Ok((r.get(0)?, r.get(1)?))).map_err(|_| tl!("먼저 이 외장하드를 기록해 주세요.", "Scan this drive first."))
    }

    /// 외장하드의 목록을 기록한다. 중간에 실패하거나 멈추면 아무것도 남기지 않는다.
    fn save_scan(&self, con: &Connection, vol: &Volume) -> Res<i64> {
        let dev = platform::device(&vol.mount).ok_or_else(|| tl!("외장하드가 연결되어 있지 않아요.", "The drive isn’t connected."))?;
        let (total, used) = platform::usage(&vol.mount)?;
        let now = std::time::SystemTime::now().duration_since(UNIX_EPOCH).map_err(e2s)?.as_secs() as i64;
        let tx = con.unchecked_transaction().map_err(e2s)?;
        let name = unique_name(&tx, &vol.uuid, &vol.name)?;
        tx.execute("INSERT INTO drives (uuid, name) VALUES (?,?) ON CONFLICT (uuid) DO UPDATE SET name=excluded.name", [&vol.uuid, &name]).map_err(e2s)?;
        tx.execute("INSERT INTO scans (id, drive_id, scanned_at, total, used)
            SELECT 1 + MAX(COALESCE((SELECT MAX(id) FROM scans), 0), COALESCE((SELECT MAX(id) FROM last_scan), 0)), id, ?, ?, ? FROM drives WHERE uuid=?", params![now, total, used, vol.uuid]).map_err(e2s)?;
        let scan = tx.last_insert_rowid();
        let mut unreadable = 0;
        let mut files = 0;
        {
            let mut put = tx.prepare("INSERT INTO nodes VALUES (?,?,?,?,?,?,?,?,?)").map_err(e2s)?;
            let mut count = 0;
            walk(&vol.mount, &mut unreadable, &|| platform::device(&vol.mount) == Some(dev), &mut |n| {
                put.execute(params![scan, n.id, n.parent, n.name, n.kind, n.size, n.files, n.mtime, n.blocked]).map_err(e2s)?;
                files += (n.kind != 0) as i64;
                count += 1;
                if count % 500 == 0 {
                    self.job.lock().unwrap().done = files;
                    if self.stop.load(SeqCst) {
                        return Err(tl!("기록을 멈췄어요. 이번 목록은 저장하지 않았어요.", "Scan stopped. This list wasn’t saved."));
                    }
                }
                Ok(())
            })?;
        }
        if platform::device(&vol.mount) != Some(dev) {
            return Err(gone());
        }
        tx.execute("UPDATE scans SET files=?, unreadable=? WHERE id=?", [files, unreadable, scan]).map_err(e2s)?;
        tx.commit().map_err(e2s)?;
        Ok(scan)
    }

    /// 가장 최근 목록의 미리보기를 담는다. 이미 담은 것은 건너뛰므로 멈춘 곳부터 이어진다.
    fn save_previews(&self, con: &Connection, vol: &Volume) -> Res<()> {
        let (scan, drive) = Self::last_scan(con, vol)?;
        let (all, todo, dirs) = targets(con, scan, drive)?;
        self.work(con, vol, all, todo.len(), |c, done| set_progress(c, scan, all, done), |i| {
            let mut path = dirs[&todo[i].dir].clone();
            path.push(todo[i].name.clone());
            capture(&vol.mount, &path, &todo[i])
        }, |c, i, made| store(c, drive, &todo[i], made))
    }

    /// 가장 최근 목록의 해시와 촬영 정보를 담는다.
    fn save_prints(&self, con: &Connection, vol: &Volume) -> Res<()> {
        let (scan, drive) = Self::last_scan(con, vol)?;
        let (all, todo) = prints::todo(con, scan, drive)?;
        let r = self.work(con, vol, all, todo.len(), |c, done| {
            c.execute("UPDATE scans SET fp_total=?, fp_done=? WHERE id=?", [all, done, scan]).map(drop).map_err(e2s)
        }, |i| {
            let t = &todo[i];
            let path = same_file(&vol.mount, &t.path, t.size, t.mtime)?;
            let hash = prints::read(&path, t.size)?;
            Some((hash, if t.kind <= 2 { platform::facts(&path, t.kind) } else { None }))
        }, |c, i, made| {
            let (hash, info) = made.as_ref().map_or((&[][..], None), |m| (&m.0[..], m.1.as_ref()));
            c.prepare_cached("INSERT OR REPLACE INTO pv.prints (drive_id, id, hash, info) VALUES (?,?,?,?)")
                .and_then(|mut s| s.execute(params![drive, todo[i].id, hash, info])).map(drop).map_err(e2s)
        });
        if !todo.is_empty() {
            self.printed.fetch_add(1, SeqCst);
        }
        r
    }

    /// 남은 left개를 나눠 만들고, 모이는 대로 저장한다. 외장하드가 빠지면 멈춘다.
    #[allow(clippy::too_many_arguments)]
    fn work<M: Send>(&self, con: &Connection, vol: &Volume, all: i64, left: usize, progress: impl Fn(&Connection, i64) -> Res<()>,
        make: impl Fn(usize) -> M + Sync, save: impl Fn(&Connection, usize, &M) -> Res<()>) -> Res<()> {
        let dev = platform::device(&vol.mount).ok_or_else(|| tl!("외장하드가 연결되어 있지 않아요.", "The drive isn’t connected."))?;
        let mut done = all - left as i64;
        progress(con, done)?;
        {
            let mut j = self.job.lock().unwrap();
            (j.done, j.total) = (done, all);
        }
        let next = AtomicUsize::new(0);
        let gone = AtomicBool::new(false);
        let (send, recv) = mpsc::sync_channel(64);
        std::thread::scope(|s| -> Res<()> {
            // 저장하다가 실패해 먼저 나가도 만드는 쪽이 기다리지 않게 여기에서 버린다.
            let recv = recv;
            for _ in 0..WORKERS {
                let send = send.clone();
                let (next, gone, make) = (&next, &gone, &make);
                s.spawn(move || {
                    while !self.stop.load(SeqCst) && !gone.load(SeqCst) {
                        let i = next.fetch_add(1, SeqCst);
                        if i >= left {
                            break;
                        }
                        let made = make(i);
                        // 연결이 끊겨서 실패한 것을 ‘만들 수 없음’으로 남기지 않는다.
                        if platform::device(&vol.mount) != Some(dev) {
                            gone.store(true, SeqCst);
                            break;
                        }
                        if send.send((i, made)).is_err() {
                            break;
                        }
                    }
                });
            }
            drop(send);
            while let Ok(first) = recv.recv() {
                let tx = con.unchecked_transaction().map_err(e2s)?;
                for (i, made) in std::iter::once(first).chain(recv.try_iter()) {
                    save(&tx, i, &made)?;
                    done += 1;
                }
                progress(&tx, done)?;
                tx.commit().map_err(e2s)?;
                self.job.lock().unwrap().done = done;
            }
            Ok(())
        })?;
        if gone.load(SeqCst) {
            return Err(tl!("외장하드 연결이 끊겼어요. 담은 것은 남아 있고, 다시 연결하면 이어서 담을 수 있어요.", "The drive was disconnected. What was saved is kept, and you can continue after reconnecting."));
        }
        Ok(())
    }
}

fn gone() -> String {
    tl!("기록하는 중에 외장하드 연결이 끊겼어요. 이번 목록은 저장하지 않았어요.", "The drive was disconnected while scanning. This list wasn’t saved.")
}

fn rows<T>(con: &Connection, sql: &str, args: impl rusqlite::Params, f: impl FnMut(&rusqlite::Row) -> rusqlite::Result<T>) -> Res<Vec<T>> {
    let mut st = con.prepare(sql).map_err(e2s)?;
    let v = st.query_map(args, f).map_err(e2s)?.collect::<rusqlite::Result<_>>().map_err(e2s);
    v
}

/// 검색어를 조건으로 바꾼다. 띄어 쓴 말이 모두 들어 있어야 한다.
fn like(q: &str) -> Option<(String, Vec<String>)> {
    let words: Vec<String> = clean(q).split_whitespace()
        .map(|w| format!("%{}%", w.replace('\\', "\\\\").replace('%', "\\%").replace('_', "\\_"))).collect();
    (!words.is_empty()).then(|| (vec!["n.name LIKE ? ESCAPE '\\'"; words.len()].join(" AND "), words))
}

fn only(kind: &str) -> String {
    kind.parse::<i64>().map_or(String::new(), |k| format!(" AND n.kind = {k}"))
}

/// 여러 드라이브에서 모은 목록의 한 줄
struct FarItem {
    scan: i64,
    id: i64,
    parent: i64,
    name: String,
    kind: i64,
    size: i64,
    files: i64,
    mtime: Option<i64>,
    blocked: bool,
}

impl FarItem {
    fn of(a: &Analysis, i: usize) -> Self {
        let x = &a.items[i];
        FarItem { scan: a.drives[x.drive].scan, id: x.id, parent: x.parent, name: x.name.clone(), kind: x.kind, size: x.size, files: x.files,
            mtime: Some(x.mtime), blocked: x.blocked }
    }
}

fn far_item(r: &rusqlite::Row) -> rusqlite::Result<FarItem> {
    Ok(FarItem { scan: r.get(0)?, id: r.get(1)?, parent: r.get(2)?, name: r.get(3)?, kind: r.get(4)?, size: r.get(5)?, files: r.get(6)?, mtime: r.get(7)?, blocked: r.get(8)? })
}

/// 드라이브 이름, 위치, 미리보기와 메모가 있는지를 덧붙인다.
struct Far<'a> {
    con: &'a Connection,
    drives: HashMap<i64, (i64, String, String)>,
    seen: HashMap<(i64, i64), Vec<String>>,
}

impl<'a> Far<'a> {
    fn new(con: &'a Connection) -> Res<Self> {
        let drives = rows(con, "SELECT s.id, d.id, d.uuid, d.name FROM scans s JOIN drives d ON d.id = s.drive_id", [],
            |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?, r.get(3)?))))?.into_iter().collect();
        Ok(Far { con, drives, seen: HashMap::new() })
    }

    fn folder(&mut self, scan: i64, parent: i64) -> Res<&Vec<String>> {
        if !self.seen.contains_key(&(scan, parent)) {
            let p = path_of(self.con, scan, parent)?.iter().map(|x| x["name"].as_str().unwrap().into()).collect();
            self.seen.insert((scan, parent), p);
        }
        Ok(&self.seen[&(scan, parent)])
    }

    fn json(&mut self, x: &FarItem) -> Res<Value> {
        let dir = self.folder(x.scan, x.parent)?.clone();
        let (drive, uuid, name) = &self.drives[&x.scan];
        let key = key_of(dir.last().map_or("", |s| s), &x.name, x.size, x.mtime.unwrap_or(0));
        let has = |sql: &str, a: &str, b: &dyn rusqlite::ToSql| self.con.prepare_cached(sql).and_then(|mut s| s.exists(params![b, a])).map_err(e2s);
        let pv = (1..=3).contains(&x.kind) && has("SELECT 1 FROM pv.previews WHERE drive_id=? AND key=? AND status=0", &key, drive)?;
        let path = dir.iter().chain([&x.name]).cloned().collect::<Vec<_>>().join("/");
        let memo = has("SELECT 1 FROM user.memos WHERE uuid=? AND path=?", &path, uuid)?;
        let tags = self.con.prepare_cached("SELECT group_concat(tag, char(10)) FROM user.tags WHERE uuid=? AND path=?")
            .and_then(|mut s| s.query_row([uuid, &path], |r| r.get(0))).map_err(e2s)?;
        Ok(json!({"scan": x.scan, "id": x.id, "parent": x.parent, "name": x.name, "kind": x.kind, "size": x.size, "files": x.files, "mtime": x.mtime,
            "blocked": x.blocked, "pv": pv, "memo": memo, "tags": split_tags(tags), "drive": name, "where": dir.join(" / ")}))
    }
}

fn tag_name(t: &str) -> Res<String> {
    let t = clean(&t.split_whitespace().collect::<Vec<_>>().join(" "));
    if t.is_empty() || t.chars().count() > TAG_MAX {
        return Err(tl!("태그는 1자에서 {TAG_MAX}자까지 쓸 수 있어요.", "Tags can be 1 to {TAG_MAX} characters."));
    }
    Ok(t)
}

/// 이미 있는 파일은 덮어쓰지 않고 이름 뒤에 번호를 붙인다.
fn save_new(dir: &Path, name: &str, ext: &str, text: &str) -> Res<PathBuf> {
    for n in 1..1000 {
        let path = dir.join(if n == 1 { format!("{name}.{ext}") } else { format!("{name}_{n}.{ext}") });
        match fs::File::create_new(&path) {
            Ok(mut f) => {
                return std::io::Write::write_all(&mut f, text.as_bytes()).map(|_| path).map_err(|e| tl!("파일을 저장하지 못했어요: {e}", "Couldn’t save the file: {e}"));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(tl!("파일을 저장하지 못했어요: {e}", "Couldn’t save the file: {e}")),
        }
    }
    Err(tl!("같은 이름의 파일이 너무 많아요.", "There are too many files with the same name."))
}

fn item(r: &rusqlite::Row) -> rusqlite::Result<Value> {
    Ok(json!({"id": r.get::<_, i64>(0)?, "name": r.get::<_, String>(1)?, "kind": r.get::<_, i64>(2)?, "size": r.get::<_, i64>(3)?,
        "files": r.get::<_, i64>(4)?, "mtime": r.get::<_, Option<i64>>(5)?, "blocked": r.get::<_, bool>(6)?,
        "pv": r.get::<_, Option<i64>>(7)? == Some(READY), "memo": r.get::<_, bool>(8)?, "tags": split_tags(r.get(9)?)}))
}

fn split_tags(t: Option<String>) -> Vec<String> {
    let mut v: Vec<String> = t.into_iter().flat_map(|t| t.split('\n').map(String::from).collect::<Vec<_>>()).collect();
    v.sort();
    v
}

/// 드라이브는 uuid로 구분한다. 이름이 같은 다른 드라이브가 있으면 화면에서 헷갈리지 않게 뒤에 번호를 붙인다.
fn unique_name(con: &Connection, uuid: &str, name: &str) -> Res<String> {
    let all: Vec<(String, String)> = rows(con, "SELECT uuid, name FROM drives", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let free = |n: &str| !all.iter().any(|d| d.0 != uuid && d.1 == n);
    // 한 번 붙인 번호는 바꾸지 않는다.
    let now = all.iter().find(|d| d.0 == uuid).map(|d| d.1.as_str()).filter(|n| {
        n.strip_prefix(name).and_then(|t| t.strip_prefix(" (")?.strip_suffix(')')).is_some_and(|k| k.parse::<u32>().is_ok()) && free(n)
    });
    Ok(match now {
        Some(n) => n.into(),
        None => std::iter::once(name.to_string()).chain((2..).map(|k| format!("{name} ({k})"))).find(|n| free(n)).unwrap(),
    })
}

fn drive_of(con: &Connection, scan: i64) -> Res<(i64, String)> {
    con.query_row("SELECT d.id, d.uuid FROM scans s JOIN drives d ON d.id = s.drive_id WHERE s.id=?", [scan], |r| Ok((r.get(0)?, r.get(1)?)))
        .map_err(|_| tl!("없는 기록이에요.", "This scan doesn’t exist."))
}

fn path_of(con: &Connection, scan: i64, mut node: i64) -> Res<Vec<Value>> {
    let mut path = Vec::new();
    while node != 0 {
        let (parent, name): (i64, String) = con.query_row("SELECT parent, name FROM nodes WHERE scan_id=? AND id=?", [scan, node], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|_| tl!("없는 항목이에요.", "This item doesn’t exist."))?;
        path.push(json!({"id": node, "name": name}));
        node = parent;
    }
    path.reverse();
    Ok(path)
}

fn names_of(con: &Connection, scan: i64, node: i64) -> Res<Vec<String>> {
    let p: Vec<String> = path_of(con, scan, node)?.iter().map(|x| x["name"].as_str().unwrap().into()).collect();
    if p.is_empty() { Err(tl!("없는 항목이에요.", "This item doesn’t exist.")) } else { Ok(p) }
}

fn set_progress(con: &Connection, scan: i64, total: i64, done: i64) -> Res<()> {
    con.execute("UPDATE scans SET pv_total=?, pv_done=? WHERE id=?", [total, done, scan]).map_err(e2s)?;
    Ok(())
}

/// 지운 만큼 파일을 줄인다. 이미 지운 뒤라서, 줄이지 못해도 다음에 지울 때 다시 하면 된다.
fn shrink_db(con: &Connection) {
    for db in ["main", "pv"] {
        let mode = con.query_row(&format!("PRAGMA {db}.auto_vacuum"), [], |r| r.get::<_, i64>(0));
        let _ = if mode == Ok(2) {
            // 한 줄을 받을 때마다 한 쪽씩 줄어들므로 끝까지 받아야 한다.
            rows(con, &format!("PRAGMA {db}.incremental_vacuum"), [], |_| Ok(())).map(drop)
        } else {
            con.execute_batch(&format!("PRAGMA {db}.auto_vacuum=2; VACUUM {db}")).map_err(e2s)
        };
    }
}

/// 기록할 때 한글 표기를 맞췄으므로 실제 이름과 다를 수 있다. 바로 찾지 못하면 폴더를 훑어 맞는 이름을 찾는다.
fn real_path(mount: &Path, names: &[String]) -> Option<PathBuf> {
    let direct: PathBuf = std::iter::once(mount.to_path_buf()).chain(names.iter().map(PathBuf::from)).collect();
    if fs::symlink_metadata(&direct).is_ok() {
        return Some(direct);
    }
    let mut path = mount.to_path_buf();
    for n in names {
        let next = path.join(n);
        path = if fs::symlink_metadata(&next).is_ok() {
            next
        } else {
            fs::read_dir(&path).ok()?.flatten().find(|e| clean(&e.file_name().to_string_lossy()) == *n)?.path()
        };
    }
    Some(path)
}

fn mtime_of(m: &fs::Metadata) -> i64 {
    match m.modified().unwrap_or(UNIX_EPOCH).duration_since(UNIX_EPOCH) {
        Ok(d) => d.as_secs() as i64,
        Err(e) => -(e.duration().as_secs() as i64),
    }
}

/// 목록에 적힌 그대로 있는 파일
fn same_file(mount: &Path, names: &[String], size: i64, mtime: i64) -> Option<PathBuf> {
    real_path(mount, names).filter(|p| fs::symlink_metadata(p).is_ok_and(|m| m.is_file() && m.len() as i64 == size && mtime_of(&m) == mtime))
}

/// 만든 그림과 상태. 목록과 달라진 파일이면 만들지 않는다.
fn capture(mount: &Path, names: &[String], t: &Target) -> (i64, platform::Preview) {
    let Some(path) = same_file(mount, names, t.size, t.mtime) else { return (CHANGED, Default::default()) };
    let p = platform::preview(&path, t.kind);
    (if p.jpeg.is_some() { READY } else { NONE }, p)
}

fn store(con: &Connection, drive: i64, t: &Target, (status, p): &(i64, platform::Preview)) -> Res<()> {
    con.prepare_cached("INSERT INTO pv.previews (drive_id, key, kind, status, w, h, seconds, jpeg) VALUES (?,?,?,?,?,?,?,?)
        ON CONFLICT (drive_id, key) DO UPDATE SET status=excluded.status, w=excluded.w, h=excluded.h, seconds=excluded.seconds, jpeg=excluded.jpeg")
        .and_then(|mut s| s.execute(params![drive, t.key, t.kind, status, p.w, p.h, p.seconds, p.jpeg]))
        .map_err(e2s)?;
    Ok(())
}

/// 이름 끝의 번호를 뗀 나머지. 렌더링한 연속 이미지에 쓰는 형식만 본다. 사진기가 만든 JPG는 줄이지 않는다.
fn sequence(name: &str) -> Option<String> {
    let e = ext(name);
    if !matches!(e.as_str(), "tif" | "tiff" | "tga" | "png" | "exr" | "dpx") {
        return None;
    }
    let stem = &name[..name.len() - e.len() - 1];
    let base = stem.trim_end_matches(|c: char| c.is_ascii_digit());
    (base.len() < stem.len()).then(|| format!("{base}.{e}"))
}

/// 폴더마다의 경로. 0은 맨 위다.
fn dirs_of(con: &Connection, scan: i64) -> Res<HashMap<i64, Vec<String>>> {
    let mut dirs = HashMap::from([(0, Vec::new())]);
    for (id, parent, name) in rows(con, "SELECT id, parent, name FROM nodes WHERE scan_id=? AND kind=0 ORDER BY id", [scan],
        |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, String>(2)?)))? {
        let mut p = dirs[&parent].clone(); // 부모의 id는 항상 자식보다 작다.
        p.push(name);
        dirs.insert(id, p);
    }
    Ok(dirs)
}

/// (담을 전체 수, 아직 담지 않은 것, 폴더마다의 경로). 건너뛸 연속 이미지는 여기에서 표시해 둔다.
#[allow(clippy::type_complexity)]
fn targets(con: &Connection, scan: i64, drive: i64) -> Res<(i64, Vec<Target>, HashMap<i64, Vec<String>>)> {
    let docs_off: bool = con.query_row("SELECT docs_off FROM drives WHERE id=?", [drive], |r| r.get(0)).map_err(e2s)?;
    let dirs = dirs_of(con, scan)?;
    let list = rows(con, "SELECT parent, name, kind, size, mtime FROM nodes WHERE scan_id=? AND kind BETWEEN 1 AND 3 AND size > 0 ORDER BY parent, name",
        [scan], |r| Ok(Target { key: String::new(), dir: r.get(0)?, name: r.get(1)?, kind: r.get(2)?, size: r.get(3)?, mtime: r.get::<_, Option<i64>>(4)?.unwrap_or(0) }))?;
    let mut groups: HashMap<(i64, String), Vec<usize>> = HashMap::new();
    for (i, t) in list.iter().enumerate() {
        if let Some(s) = sequence(&t.name) {
            groups.entry((t.dir, s)).or_default().push(i);
        }
    }
    let mut skip = HashSet::new();
    for g in groups.values().filter(|g| g.len() >= SEQ_MIN) {
        let keep: HashSet<usize> = (0..SEQ_KEEP).map(|k| g[k * (g.len() - 1) / (SEQ_KEEP - 1)]).collect();
        skip.extend(g.iter().copied().filter(|i| !keep.contains(i)));
    }
    let have: HashSet<String> = rows(con, "SELECT key FROM pv.previews WHERE drive_id=? AND status<>2", [drive], |r| r.get(0))?.into_iter().collect();
    let (mut all, mut todo) = (0, Vec::new());
    let tx = con.unchecked_transaction().map_err(e2s)?;
    for (i, mut t) in list.into_iter().enumerate() {
        if docs_off && t.kind == 3 {
            continue;
        }
        t.key = key_of(dirs[&t.dir].last().map_or("", |s| s), &t.name, t.size, t.mtime);
        if skip.contains(&i) {
            tx.prepare_cached("INSERT OR IGNORE INTO pv.previews (drive_id, key, kind, status) VALUES (?,?,?,2)")
                .and_then(|mut s| s.execute(params![drive, t.key, t.kind])).map_err(e2s)?;
            continue;
        }
        all += 1;
        if !have.contains(&t.key) {
            todo.push(t);
        }
    }
    tx.commit().map_err(e2s)?;
    Ok((all, todo, dirs))
}

/// 파일을 하나씩 넘긴다. 폴더는 합계가 필요해 맨 뒤에 나온다.
fn walk(root: &Path, unreadable: &mut i64, there: &dyn Fn() -> bool, out: &mut dyn FnMut(Node) -> Res<()>) -> Res<()> {
    let mut dirs: Vec<Node> = Vec::new();
    let mut at: HashMap<i64, usize> = HashMap::new();
    let mut next = 1;
    let mut stack = vec![(0, root.to_path_buf())];
    while let Some((parent, path)) = stack.pop() {
        let entries = match fs::read_dir(&path) {
            Ok(e) => e,
            Err(_) if !there() => return Err(gone()),
            Err(_) if parent == 0 => return Err(tl!("외장하드를 읽을 권한이 없어요. 시스템 설정 → 개인정보 보호 및 보안 → 파일 및 폴더에서 CaptureDrive의 ‘이동식 볼륨’을 켜 주세요.", "No permission to read the drive. In System Settings → Privacy & Security → Files and Folders, turn on Removable Volumes for CaptureDrive.")),
            Err(_) => {
                *unreadable += 1;
                dirs[at[&parent]].blocked = true;
                continue;
            }
        };
        for e in entries {
            let found = e.and_then(|e| Ok((e.file_type()?, e)));
            let Ok((ty, e)) = found else {
                if !there() {
                    return Err(gone());
                }
                *unreadable += 1;
                if parent != 0 {
                    dirs[at[&parent]].blocked = true;
                }
                continue;
            };
            let raw = e.file_name().to_string_lossy().into_owned();
            let name = clean(&raw);
            if ty.is_dir() {
                if SYSTEM_DIRS.contains(&raw.as_str()) {
                    continue;
                }
                at.insert(next, dirs.len());
                dirs.push(Node { id: next, parent, name, kind: 0, size: 0, files: 0, mtime: None, blocked: false });
                stack.push((next, e.path()));
            } else {
                if SYSTEM_FILES.contains(&raw.as_str()) || raw.starts_with("._") {
                    continue;
                }
                let Ok(m) = e.metadata() else {
                    if !there() {
                        return Err(gone());
                    }
                    *unreadable += 1;
                    if parent != 0 {
                        dirs[at[&parent]].blocked = true;
                    }
                    continue;
                };
                let (size, mtime) = (m.len() as i64, Some(mtime_of(&m)));
                let kind = kind_of(&name);
                out(Node { id: next, parent, name, kind, size, files: 1, mtime, blocked: false })?;
                if parent != 0 {
                    add(&mut dirs[at[&parent]], size, 1, mtime, false);
                }
            }
            next += 1;
        }
    }
    while let Some(d) = dirs.pop() {
        if d.parent != 0 {
            add(&mut dirs[at[&d.parent]], d.size, d.files, d.mtime, d.blocked);
        }
        out(d)?;
    }
    Ok(())
}

fn add(d: &mut Node, size: i64, files: i64, mtime: Option<i64>, blocked: bool) {
    d.size += size;
    d.files += files;
    d.mtime = d.mtime.max(mtime);
    d.blocked |= blocked;
}

#[cfg(test)]
mod tests;
