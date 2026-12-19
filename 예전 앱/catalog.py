"""다모여 외장하드 - 외장하드의 파일 정보를 날짜별로 기록하고 브라우저로 보여 준다.

외장하드는 읽기만 한다. 파일 내용은 열지 않고 이름, 용량, 수정일만 기록한다.
기록: ~/Library/Application Support/외장하드목록/ (catalog.db: 파일 정보,
memos.db: 직접 쓴 메모, 외장하드 사진과 제품 정보)
실행: python3 catalog.py (브라우저) 또는 app.py (자체 창)
"""
import json
import os
import plistlib
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import threading
import time
import traceback
import unicodedata
import urllib.request
import webbrowser
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import parse_qs, urlparse

HOST, PORT = "127.0.0.1", 8775
BASE = getattr(sys, "_MEIPASS", os.path.dirname(os.path.abspath(__file__)))  # 앱으로 묶으면 _MEIPASS에 있다.
RUNNER = "‘다모여 외장하드’" if hasattr(sys, "_MEIPASS") else "터미널"  # 권한을 받는 프로그램
# 예전 앱 이름의 폴더다. 바꾸면 지금까지의 기록이 보이지 않는다.
DATA = os.path.expanduser("~/Library/Application Support/외장하드목록")
APP_ID = "drive-catalog"
PAGE = 1000  # 한 폴더에서 한 번에 보내는 항목 수
DUP_PAGE = 100
BIG_PAGE = 200
MEMO_MAX = 2000  # 글자
PHOTO_MAX = 60_000_000  # 바이트. 올리는 원본의 한도다.
PHOTO_SIDE = 1600  # 줄여서 저장할 긴 변의 픽셀 수
DUP_PLACES = 30  # 중복 후보 하나에서 보여 주는 위치 수
DATE_TOLERANCE = 2  # 초. FAT 계열 디스크는 시간을 2초 단위로 저장한다.

# 운영체제가 만드는 항목. 디스크 형식마다 달라서 기록하면 같은 폴더의 용량과 파일 수가 달라 보인다.
SYSTEM_DIRS = {".Spotlight-V100", ".fseventsd", ".Trashes", ".TemporaryItems",
               ".DocumentRevisions-V100", "System Volume Information", "$RECYCLE.BIN"}
SYSTEM_FILES = {".DS_Store", ".localized", ".VolumeIcon.icns", "Icon\r", "Thumbs.db", "desktop.ini"}

SCHEMA = """
CREATE TABLE IF NOT EXISTS drives (
  id INTEGER PRIMARY KEY, uuid TEXT NOT NULL UNIQUE, name TEXT NOT NULL
);
CREATE TABLE IF NOT EXISTS scans (
  id INTEGER PRIMARY KEY, drive_id INTEGER NOT NULL REFERENCES drives(id),
  scanned_at INTEGER NOT NULL, total INTEGER NOT NULL, used INTEGER NOT NULL,
  files INTEGER NOT NULL DEFAULT 0, unreadable INTEGER NOT NULL DEFAULT 0
);
-- 폴더의 size, files, mtime은 하위 파일 전체의 용량 합, 개수, 가장 최근 수정일이다. 맨 위 항목의 parent는 0이다.
CREATE TABLE IF NOT EXISTS nodes (
  scan_id INTEGER NOT NULL, id INTEGER NOT NULL, parent INTEGER NOT NULL, name TEXT NOT NULL,
  is_dir INTEGER NOT NULL, size INTEGER NOT NULL, files INTEGER NOT NULL, mtime INTEGER,
  blocked INTEGER NOT NULL DEFAULT 0,  -- 1: 자신이나 하위에 읽지 못한 항목이 있다
  PRIMARY KEY (scan_id, id)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS nodes_parent ON nodes (scan_id, parent);
-- 중복 후보. 외장하드마다 가장 최근 기록끼리 비교해 스캔할 때마다 새로 만든다.
CREATE TABLE IF NOT EXISTS dup_groups (
  id INTEGER PRIMARY KEY, is_dir INTEGER, name TEXT, size INTEGER, files INTEGER, places INTEGER,
  likely INTEGER NOT NULL DEFAULT 0, inside INTEGER NOT NULL DEFAULT 0
);
CREATE TABLE IF NOT EXISTS dup_nodes (
  scan_id INTEGER, node_id INTEGER, group_id INTEGER, likely INTEGER,
  PRIMARY KEY (scan_id, node_id)
) WITHOUT ROWID;
CREATE INDEX IF NOT EXISTS dup_nodes_group ON dup_nodes (group_id);
"""

MEMO_SCHEMA = """
CREATE TABLE IF NOT EXISTS memos (
  uuid TEXT NOT NULL, path TEXT NOT NULL, text TEXT NOT NULL, PRIMARY KEY (uuid, path)
);
-- 외장하드마다 하나. info는 연결했을 때 읽은 제품 정보(JSON), photo_at은 사진을 넣은 시각(밀리초, 0이면 없음)이다.
CREATE TABLE IF NOT EXISTS drive_extra (
  uuid TEXT PRIMARY KEY, info TEXT NOT NULL DEFAULT '{}', note TEXT NOT NULL DEFAULT '',
  photo BLOB, photo_at INTEGER NOT NULL DEFAULT 0
);
"""


class UserError(Exception):
    """사용자에게 그대로 보여 줄 실패 이유."""


def connect():
    os.makedirs(DATA, exist_ok=True)
    con = sqlite3.connect(os.path.join(DATA, "catalog.db"), timeout=30, isolation_level=None)
    con.row_factory = sqlite3.Row
    return con


def connect_memos():
    """메모는 파일을 따로 쓴다. 스캔하는 동안 catalog.db가 잠겨 있어도 메모를 저장할 수 있다."""
    con = sqlite3.connect(os.path.join(DATA, "memos.db"), timeout=10, isolation_level=None)
    con.row_factory = sqlite3.Row
    return con


def init_db():
    con = connect()
    con.execute("PRAGMA journal_mode=WAL")  # 스캔 중에도 기존 기록을 볼 수 있게 한다.
    con.executescript(SCHEMA)
    if "blocked" not in {c["name"] for c in con.execute("PRAGMA table_info(nodes)")}:
        con.execute("ALTER TABLE nodes ADD COLUMN blocked INTEGER NOT NULL DEFAULT 0")
    con.close()
    con = connect_memos()
    con.executescript(MEMO_SCHEMA)
    con.close()


# ── 연결된 외장하드 찾기 ──

_volume_cache = {}


def is_external(info):
    return not info.get("Internal", True) and info.get("BusProtocol") != "Disk Image"


def bsd_names(node):
    if "BSD Name" in node:
        yield node["BSD Name"]
    for child in node.get("IORegistryEntryChildren", []):
        yield from bsd_names(child)


def whole_size(node):
    """디스크 전체의 용량. 파티션보다 전체 디스크가 먼저 나온다."""
    if node.get("Whole") and "Size" in node:
        return node["Size"]
    return next(filter(None, map(whole_size, node.get("IORegistryEntryChildren", []))), None)


def read_product(device):
    """disk4s1 같은 장치 이름으로 제품 정보를 찾는다. 케이스에 따라 일부 값은 나오지 않는다."""
    try:
        r = subprocess.run(["ioreg", "-a", "-l", "-r", "-c", "IOBlockStorageDevice"], capture_output=True, timeout=20)
        found = next((d for d in plistlib.loads(r.stdout) if device in bsd_names(d)), None)
    except (OSError, subprocess.SubprocessError, plistlib.InvalidFileException, ValueError):
        return {}
    if not found:
        return {}
    about = found.get("Device Characteristics", {})
    text = lambda key: " ".join(str(about.get(key) or "").split())
    vendor, product = text("Vendor Name"), text("Product Name")
    return {"product": product if product.lower().startswith(vendor.lower()) else f"{vendor} {product}".strip(),
            "kind": {"Solid State": "SSD", "Rotational": "HDD"}.get(text("Medium Type"), ""),
            "serial": text("Serial Number"), "device_size": whole_size(found)}


def read_volume(mount):
    """외장하드면 {uuid, name, mount, info}, 아니면 None."""
    r = subprocess.run(["diskutil", "info", "-plist", mount], capture_output=True, timeout=20)
    if r.returncode:
        return None
    info = plistlib.loads(r.stdout)
    if not is_external(info):
        return None
    name = info.get("VolumeName") or os.path.basename(mount)
    uuid = info.get("VolumeUUID") or info.get("DiskUUID") or f"{name}:{info.get('TotalSize')}"
    details = {**read_product(info.get("DeviceIdentifier")), "bus": info.get("BusProtocol"),
               "format": info.get("FilesystemUserVisibleName") or info.get("FilesystemName"),
               "volume_size": info.get("TotalSize")}
    return {"uuid": uuid, "name": clean(name), "mount": mount, "info": {k: v for k, v in details.items() if v}}


def volumes():
    found, seen = [], set()
    for name in sorted(os.listdir("/Volumes")):
        mount = os.path.join("/Volumes", name)
        try:
            if not os.path.ismount(mount):
                continue
            key = (mount, os.stat(mount).st_dev)
            if key not in _volume_cache:
                _volume_cache[key] = read_volume(mount)
        except (OSError, subprocess.SubprocessError, plistlib.InvalidFileException):
            continue
        seen.add(key)
        if _volume_cache[key]:
            found.append(_volume_cache[key])
    for key in set(_volume_cache) - seen:
        _volume_cache.pop(key, None)
    return found


# ── 스캔 ──

def clean(name):
    """디스크 형식마다 다른 한글 자모 표기를 하나로 맞추고, 깨진 글자는 대체 문자로 바꾼다."""
    name = name.encode("utf-8", "surrogateescape").decode("utf-8", "replace")
    return unicodedata.normalize("NFC", name)


def walk(root, unreadable, still_there):
    """(id, parent, name, is_dir, size, files, mtime, blocked)를 하나씩 낸다. 폴더는 합계가 필요해 맨 뒤에 나온다."""
    next_id = 1
    dirs = {}  # id: [parent, name, size, files, mtime, blocked]. 부모의 id는 항상 자식보다 작다.
    stack = [(0, root)]
    while stack:
        parent, path = stack.pop()
        try:
            with os.scandir(path) as it:
                entries = list(it)
        except OSError:
            still_there()
            if parent == 0:
                raise UserError("외장하드를 읽을 권한이 없어요. 시스템 설정 → 개인정보 보호 및 보안 → "
                                f"파일 및 폴더에서 {RUNNER}의 ‘이동식 볼륨’을 켜 주세요.")
            unreadable.append(path)
            dirs[parent][5] = 1
            continue
        for e in entries:
            try:
                if e.is_dir(follow_symlinks=False):
                    if e.name in SYSTEM_DIRS:
                        continue
                    dirs[next_id] = [parent, clean(e.name), 0, 0, None, 0]
                    stack.append((next_id, e.path))
                else:
                    if e.name in SYSTEM_FILES or e.name.startswith("._"):
                        continue
                    st = e.stat(follow_symlinks=False)
                    mtime = int(st.st_mtime)
                    yield next_id, parent, clean(e.name), 0, st.st_size, 1, mtime, 0
                    if parent:
                        add(dirs[parent], st.st_size, 1, mtime)
            except OSError:
                still_there()
                unreadable.append(e.path)
                if parent:
                    dirs[parent][5] = 1
                continue
            next_id += 1
    for i in sorted(dirs, reverse=True):
        parent, name, size, files, mtime, blocked = dirs[i]
        if parent:
            add(dirs[parent], size, files, mtime)
            dirs[parent][5] |= blocked
        yield i, parent, name, 1, size, files, mtime, blocked


def add(folder, size, files, mtime):
    folder[2] += size
    folder[3] += files
    if mtime is not None and (folder[4] is None or mtime > folder[4]):
        folder[4] = mtime


def save_scan(con, vol, on_progress=lambda n: None, cancelled=lambda: False):
    """외장하드 하나를 기록한다. 중간에 실패하거나 멈추면 아무것도 남기지 않는다."""
    mount = vol["mount"]
    try:
        device = os.stat(mount).st_dev
        usage = shutil.disk_usage(mount)
    except OSError:
        raise UserError("외장하드가 연결되어 있지 않아요.")

    def still_there():
        try:
            if os.stat(mount).st_dev == device:
                return
        except OSError:
            pass
        raise UserError("확인하는 중에 외장하드 연결이 끊겼어요. 이번 기록은 저장하지 않았어요.")

    unreadable = []
    con.execute("BEGIN IMMEDIATE")
    try:
        con.execute("INSERT INTO drives (uuid, name) VALUES (?,?)"
                    " ON CONFLICT (uuid) DO UPDATE SET name=excluded.name", (vol["uuid"], vol["name"]))
        drive_id = con.execute("SELECT id FROM drives WHERE uuid=?", (vol["uuid"],)).fetchone()[0]
        scan_id = con.execute("INSERT INTO scans (drive_id, scanned_at, total, used) VALUES (?,?,?,?)",
                              (drive_id, int(time.time()), usage.total, usage.total - usage.free)).lastrowid
        files, batch = 0, []

        def flush():
            con.executemany("INSERT INTO nodes (scan_id, id, parent, name, is_dir, size, files, mtime, blocked)"
                            " VALUES (?,?,?,?,?,?,?,?,?)", batch)
            batch.clear()
            on_progress(files)
            if cancelled():
                raise UserError("확인을 멈췄어요. 이번 기록은 저장하지 않았어요.")

        for node in walk(mount, unreadable, still_there):
            batch.append((scan_id, *node))
            files += not node[3]
            if len(batch) >= 2000:
                flush()
        flush()
        still_there()
        con.execute("UPDATE scans SET files=?, unreadable=? WHERE id=?", (files, len(unreadable), scan_id))
        find_dups(con)
        con.execute("COMMIT")
    except BaseException:
        con.execute("ROLLBACK")
        raise
    return scan_id


def find_dups(con):
    """이름, 용량, 파일 수가 같은 항목을 묶는다. 날짜까지 같은 항목이 둘 이상이면 likely(유력)다."""
    con.execute("DELETE FROM dup_nodes")
    con.execute("DELETE FROM dup_groups")
    con.execute("""
        INSERT INTO dup_groups (is_dir, name, size, files, places)
        SELECT is_dir, name, size, files, COUNT(*) FROM nodes
        WHERE scan_id IN (SELECT MAX(id) FROM scans GROUP BY drive_id) AND size > 0
        GROUP BY is_dir, name, size, files HAVING COUNT(*) > 1""")
    con.execute("CREATE INDEX dup_key ON dup_groups (name, size, files, is_dir)")
    con.execute("""
        INSERT INTO dup_nodes (scan_id, node_id, group_id, likely)
        SELECT scan_id, id, gid,
          COALESCE(mtime - LAG(mtime) OVER w <= :t, 0) OR COALESCE(LEAD(mtime) OVER w - mtime <= :t, 0)
        FROM (SELECT n.scan_id, n.id, n.mtime, g.id AS gid FROM nodes n CROSS JOIN dup_groups g
              ON g.name = n.name AND g.size = n.size AND g.files = n.files AND g.is_dir = n.is_dir
              WHERE n.scan_id IN (SELECT MAX(id) FROM scans GROUP BY drive_id))
        WINDOW w AS (PARTITION BY gid ORDER BY mtime)""", {"t": DATE_TOLERANCE})
    con.execute("DROP INDEX dup_key")
    con.execute("UPDATE dup_groups SET likely=1 WHERE id IN (SELECT group_id FROM dup_nodes WHERE likely)")
    # 상위 폴더끼리 이미 같은 후보로 묶였으면 그 안의 항목은 목록에서 따로 보여 주지 않는다.
    con.execute("""
        UPDATE dup_groups SET inside=1 WHERE id IN (
          SELECT d.group_id FROM dup_nodes d
          JOIN nodes n ON n.scan_id = d.scan_id AND n.id = d.node_id
          LEFT JOIN dup_nodes p ON p.scan_id = n.scan_id AND p.node_id = n.parent
          GROUP BY d.group_id
          HAVING COUNT(p.group_id) = COUNT(*) AND MIN(p.group_id) = MAX(p.group_id))""")


def delete_scan(con, scan):
    """기록 하나를 지운다. 메모는 남겨서 같은 외장하드를 다시 기록하면 보이게 한다."""
    con.execute("BEGIN IMMEDIATE")
    try:
        row = con.execute("SELECT drive_id FROM scans WHERE id=?", (scan,)).fetchone()
        if not row:
            raise UserError("이미 지운 기록이에요.")
        drive = row["drive_id"]
        latest = con.execute("SELECT MAX(id) FROM scans WHERE drive_id=?", (drive,)).fetchone()[0]
        con.execute("DELETE FROM nodes WHERE scan_id=?", (scan,))
        con.execute("DELETE FROM scans WHERE id=?", (scan,))
        con.execute("DELETE FROM drives WHERE id=? AND NOT EXISTS (SELECT 1 FROM scans WHERE drive_id=?)", (drive, drive))
        if scan == latest:  # 중복은 최근 기록끼리만 비교한다.
            find_dups(con)
        con.execute("COMMIT")
    except BaseException:
        con.execute("ROLLBACK")
        raise
    with _diff_lock:  # 지운 번호는 다음 기록이 다시 쓸 수 있다.
        _diff.clear()


# ── 같은 외장하드의 두 기록 비교 ──

_diff_lock = threading.Lock()
_diff = {}  # 마지막으로 비교한 결과 하나만 둔다.


def get_diff(con, a, b):
    """{기록: (표시, 개수)}. 표시는 {항목: only(이 기록에만 있음) | changed(용량이나 날짜가 다름) | inside(안에 차이 있음)}."""
    if a == b or drive_uuid(con, a) != drive_uuid(con, b):
        raise ValueError("비교할 수 없는 기록")
    key = (min(a, b), max(a, b))
    with _diff_lock:
        if key not in _diff:
            _diff.clear()
            _diff[key] = compare(con, *key)
        return _diff[key]


def compare(con, a, b):
    """같은 위치의 같은 이름끼리 견준다. 부모의 id는 항상 자식보다 작으므로 id 순서로 보면 부모가 먼저 나온다."""
    left, right = (con.execute("SELECT id, parent, name, is_dir, size, mtime FROM nodes WHERE scan_id=? ORDER BY id",
                               (s,)).fetchall() for s in (a, b))
    waiting = {}
    for r in right:
        waiting.setdefault((r["parent"], r["name"], r["is_dir"]), []).append(r)
    pair, in_a, in_b = {0: 0}, {}, {}
    for r in left:
        found = waiting.get((pair.get(r["parent"]), r["name"], r["is_dir"]))
        if not found:
            in_a[r["id"]] = "only"
            continue
        other = found.pop(0)
        pair[r["id"]] = other["id"]
        if not r["is_dir"] and (r["size"] != other["size"] or abs(r["mtime"] - other["mtime"]) > DATE_TOLERANCE):
            in_a[r["id"]] = in_b[other["id"]] = "changed"
    matched = set(pair.values())
    in_b.update((r["id"], "only") for r in right if r["id"] not in matched)
    result = {}
    for scan, rows, marks in ((a, left, in_a), (b, right, in_b)):
        # 폴더가 통째로 한쪽에만 있으면 하나로 센다.
        only = sum(marks.get(r["id"]) == "only" and marks.get(r["parent"]) != "only" for r in rows)
        result[scan] = (marks, {"only": only, "changed": sum(m == "changed" for m in marks.values())})
    for rows, marks in ((left, in_a), (right, in_b)):
        for r in reversed(rows):
            if r["id"] in marks and r["parent"]:
                marks.setdefault(r["parent"], "inside")
    for i, j in pair.items():
        if i and (i in in_a or j in in_b):
            in_a.setdefault(i, "inside")
            in_b.setdefault(j, "inside")
    return result


# ── Finder에서 보기 ──

def real_path(mount, names):
    """기록된 이름으로 실제 경로를 찾는다. 기록할 때 한글 표기를 맞췄으므로 실제 이름과 다를 수 있다."""
    path = mount
    for name in names:
        found = os.path.join(path, name)
        if not os.path.lexists(found):
            try:
                with os.scandir(path) as it:
                    found = next((e.path for e in it if clean(e.name) == name), None)
            except OSError:
                found = None
        if not found:
            raise UserError("지금 외장하드에는 없어요. 옮겼거나 이름을 바꿨을 수 있어요.")
        path = found
    return path


def reveal(con, scan, node):
    uuid = drive_uuid(con, scan)
    vol = next((v for v in volumes() if v["uuid"] == uuid), None)
    if not vol:
        raise UserError("외장하드가 연결되어 있지 않아요.")
    path = real_path(vol["mount"], [x["name"] for x in get_path(con, scan, node)])
    # -R은 위치만 보여 주고 파일을 실행하지 않는다.
    if subprocess.run(["open", "-R", path], capture_output=True, timeout=20).returncode:
        raise UserError("Finder를 열지 못했어요.")


class Job:
    """한 번에 하나만 도는 스캔 작업."""

    def __init__(self):
        self.lock = threading.Lock()
        self.stop = threading.Event()
        self.state = {"running": False}

    def start(self, vol):
        with self.lock:
            if self.state["running"]:
                return False
            self.stop.clear()
            self.state = {"running": True, "uuid": vol["uuid"], "name": vol["name"], "files": 0}
        threading.Thread(target=self.run, args=(vol,), daemon=True).start()
        return True

    def run(self, vol):
        result = {}
        con = None
        try:
            con = connect()
            result["scan_id"] = save_scan(con, vol, lambda n: self.state.update(files=n), self.stop.is_set)
        except UserError as e:
            result["error"] = str(e)
        except Exception as e:
            traceback.print_exc()
            result["error"] = f"기록하지 못했어요: {e}"
        finally:
            if con:
                con.close()
            self.state = {**self.state, **result, "running": False}


job = Job()


# ── 화면에 보낼 정보 ──

def get_state(con):
    drives = {d["uuid"]: {**dict(d), "scans": [], "connected": False}
              for d in con.execute("SELECT * FROM drives ORDER BY id")}
    by_id = {d["id"]: d for d in drives.values()}
    for s in con.execute("SELECT * FROM scans ORDER BY id DESC"):
        by_id[s["drive_id"]]["scans"].append(dict(s))
    for v in volumes():
        d = drives.setdefault(v["uuid"], {"id": None, "uuid": v["uuid"], "name": v["name"], "scans": []})
        d["connected"] = True
        d["info"] = v.get("info", {})
    add_extras(drives)
    dups = con.execute("SELECT COUNT(*) FROM dup_groups WHERE NOT inside").fetchone()[0]
    return {"drives": list(drives.values()), "dups": dups, "job": job.state}


def get_children(con, scan, parent, offset, versus=None):
    rows = con.execute("""
        SELECT n.id, n.name, n.is_dir, n.size, n.files, n.mtime, n.blocked, d.group_id IS NOT NULL AS dup
        FROM nodes n LEFT JOIN dup_nodes d ON d.scan_id = n.scan_id AND d.node_id = n.id
        WHERE n.scan_id=? AND n.parent=? ORDER BY n.is_dir DESC, n.name COLLATE NOCASE, n.id
        LIMIT ? OFFSET ?""", (scan, parent, PAGE + 1, offset)).fetchall()
    items = [dict(r) for r in rows[:PAGE]]
    prefix = "".join(x["name"] + "/" for x in get_path(con, scan, parent))
    memos = get_memos(con, scan)
    marks = get_diff(con, scan, versus)[scan][0] if versus else {}
    for x in items:
        x["diff"] = marks.get(x["id"])
        x["memo"] = memos.get(prefix + x["name"], "")
    return {"items": items, "more": len(rows) > PAGE}


def get_path(con, scan, node):
    path = []
    while node:
        r = con.execute("SELECT id, parent, name FROM nodes WHERE scan_id=? AND id=?", (scan, node)).fetchone()
        if not r:
            raise ValueError("없는 항목")
        path.append({"id": r["id"], "name": r["name"]})
        node = r["parent"]
    return path[::-1]


def drive_uuid(con, scan):
    r = con.execute("SELECT d.uuid FROM scans s JOIN drives d ON d.id = s.drive_id WHERE s.id=?", (scan,)).fetchone()
    if not r:
        raise ValueError("없는 기록")
    return r["uuid"]


def get_memos(con, scan):
    """{경로: 메모}. 메모는 외장하드와 경로에 붙으므로 모든 날짜의 기록에서 함께 보인다."""
    uuid = drive_uuid(con, scan)
    memos = connect_memos()
    try:
        return {m["path"]: m["text"] for m in memos.execute("SELECT path, text FROM memos WHERE uuid=?", (uuid,))}
    finally:
        memos.close()


def save_memo(con, scan, node, text):
    """빈 글을 저장하면 메모를 지운다."""
    text = text.strip()
    path = "/".join(x["name"] for x in get_path(con, scan, node))
    if not path or len(text) > MEMO_MAX:
        raise ValueError("메모 저장 불가")
    uuid = drive_uuid(con, scan)
    memos = connect_memos()
    try:
        if text:
            memos.execute("INSERT INTO memos (uuid, path, text) VALUES (?,?,?)"
                          " ON CONFLICT (uuid, path) DO UPDATE SET text=excluded.text", (uuid, path, text))
        else:
            memos.execute("DELETE FROM memos WHERE uuid=? AND path=?", (uuid, path))
    finally:
        memos.close()
    return text


# ── 외장하드의 사진, 제품 정보, 메모 ──

def add_extras(drives):
    """저장한 값을 붙이고, 연결된 외장하드에서 새로 읽은 제품 정보는 저장해 연결을 끊은 뒤에도 보이게 한다."""
    con = connect_memos()
    try:
        saved = {r["uuid"]: r for r in con.execute("SELECT uuid, info, note, photo_at FROM drive_extra")}
        for uuid, d in drives.items():
            r = saved.get(uuid)
            old = json.loads(r["info"]) if r else {}
            d["info"] = {**old, **d.get("info", {})}
            d["note"], d["photo"] = (r["note"], r["photo_at"]) if r else ("", 0)
            if d["info"] != old:
                save_extra(con, uuid, "info", json.dumps(d["info"], ensure_ascii=False))
    finally:
        con.close()


def save_extra(con, uuid, column, value):
    con.execute(f"INSERT INTO drive_extra (uuid, {column}) VALUES (?,?)"
                f" ON CONFLICT (uuid) DO UPDATE SET {column}=excluded.{column}", (uuid, value))


def check_drive(con, uuid):
    if not con.execute("SELECT 1 FROM drives WHERE uuid=?", (uuid,)).fetchone() \
            and all(v["uuid"] != uuid for v in volumes()):
        raise ValueError("없는 외장하드")


def save_note(con, uuid, text):
    text = text.strip()
    if len(text) > MEMO_MAX:
        raise ValueError("메모 저장 불가")
    check_drive(con, uuid)
    memos = connect_memos()
    try:
        save_extra(memos, uuid, "note", text)
    finally:
        memos.close()


def shrink_photo(data):
    """맥에 들어 있는 sips로 줄여 JPEG로 바꾼다. 아이폰 사진(HEIC)도 읽는다."""
    with tempfile.TemporaryDirectory() as tmp:
        src, out = os.path.join(tmp, "src"), os.path.join(tmp, "out.jpg")
        with open(src, "wb") as f:
            f.write(data)
        try:
            r = subprocess.run(["sips", "-g", "pixelWidth", "-g", "pixelHeight", src], capture_output=True, timeout=60)
            sides = [int(w) for w in r.stdout.split() if w.isdigit()]
            resize = ["-Z", str(PHOTO_SIDE)] if sides and max(sides) > PHOTO_SIDE else []  # 작은 사진은 키우지 않는다.
            subprocess.run(["sips", "-s", "format", "jpeg", "-s", "formatOptions", "80", *resize, src, "--out", out],
                           capture_output=True, timeout=60)
            with open(out, "rb") as f:
                return f.read()
        except (OSError, subprocess.SubprocessError):
            raise UserError("사진으로 읽을 수 없는 파일이에요.")


def save_photo(con, uuid, data):
    """빈 값을 저장하면 사진을 지운다."""
    check_drive(con, uuid)
    photo = shrink_photo(data) if data else None
    memos = connect_memos()
    try:
        memos.execute("INSERT INTO drive_extra (uuid, photo, photo_at) VALUES (?,?,?)"
                      " ON CONFLICT (uuid) DO UPDATE SET photo=excluded.photo, photo_at=excluded.photo_at",
                      (uuid, photo, time.time_ns() // 1_000_000 if photo else 0))
    finally:
        memos.close()


def get_photo(uuid):
    memos = connect_memos()
    try:
        r = memos.execute("SELECT photo FROM drive_extra WHERE uuid=?", (uuid,)).fetchone()
    finally:
        memos.close()
    if not r or not r["photo"]:
        raise ValueError("없는 사진")
    return r["photo"]


def get_dups(con, level, offset):
    where = {"likely": " AND likely", "maybe": " AND NOT likely"}.get(level, "")
    rows = con.execute(f"SELECT * FROM dup_groups WHERE NOT inside{where}"
                       " ORDER BY size * (places - 1) DESC, id LIMIT ? OFFSET ?",
                       (DUP_PAGE + 1, offset)).fetchall()
    groups = []
    for g in rows[:DUP_PAGE]:
        places = con.execute("""
            SELECT d.scan_id, d.node_id, d.likely, n.mtime, v.name AS drive FROM dup_nodes d
            JOIN nodes n ON n.scan_id = d.scan_id AND n.id = d.node_id
            JOIN scans s ON s.id = d.scan_id JOIN drives v ON v.id = s.drive_id
            WHERE d.group_id=? ORDER BY d.likely DESC, n.mtime, d.scan_id, d.node_id LIMIT ?""",
                             (g["id"], DUP_PLACES)).fetchall()
        groups.append({**dict(g), "at": [{**dict(p), "path": get_path(con, p["scan_id"], p["node_id"])}
                                         for p in places]})
    return {"groups": groups, "more": len(rows) > DUP_PAGE}


def get_big(con, is_dir, minimum, uuid, offset):
    """외장하드마다 가장 최근 기록에서 minimum바이트 이상인 폴더나 파일을 큰 순서로 찾는다."""
    source = """ FROM nodes n JOIN scans s ON s.id = n.scan_id JOIN drives v ON v.id = s.drive_id
        WHERE n.scan_id IN (SELECT MAX(id) FROM scans GROUP BY drive_id)
        AND n.is_dir = :is_dir AND n.size >= :minimum AND (:uuid = '' OR v.uuid = :uuid)"""
    args = {"is_dir": is_dir, "minimum": minimum, "uuid": uuid, "limit": BIG_PAGE, "offset": offset}
    rows = con.execute("SELECT n.scan_id, n.id, n.name, n.is_dir, n.size, n.files, n.mtime, n.blocked,"
                       f" v.name AS drive, v.uuid{source}"
                       " ORDER BY n.size DESC, n.scan_id, n.id LIMIT :limit OFFSET :offset", args).fetchall()
    memos, items = {}, []
    for r in rows:
        if r["scan_id"] not in memos:
            memos[r["scan_id"]] = get_memos(con, r["scan_id"])
        path = get_path(con, r["scan_id"], r["id"])
        memo = memos[r["scan_id"]].get("/".join(x["name"] for x in path), "")
        items.append({**dict(r), "at": path, "memo": memo})
    return {"items": items, "count": con.execute("SELECT COUNT(*)" + source, args).fetchone()[0]}


class Handler(BaseHTTPRequestHandler):
    def log_message(self, fmt, *args):
        pass

    def send(self, body, status=200, kind="application/json", cache="no-store"):
        if not isinstance(body, bytes):
            body = json.dumps(body, ensure_ascii=False).encode()
        self.send_response(status)
        self.send_header("Content-Type", f"{kind}; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", cache)
        self.end_headers()
        self.wfile.write(body)

    def allowed(self):
        """다른 웹사이트가 이 서버를 통해 파일 목록을 읽거나 명령을 보내지 못하게 한다."""
        mine = {f"{h}:{self.server.server_address[1]}" for h in (HOST, "localhost")}
        origin = self.headers.get("Origin")
        return self.headers.get("Host") in mine and (origin is None or origin.split("://")[-1] in mine)

    def handle_request(self, routes):
        con = None
        try:
            if not self.allowed():
                return self.send({"error": "허용되지 않은 요청이에요."}, 403)
            url = urlparse(self.path)
            if url.path not in routes:
                return self.send({"error": "없는 주소예요."}, 404)
            con = connect()
            q = {k: v[0] for k, v in parse_qs(url.query).items()}
            routes[url.path](con, q)
        except UserError as e:
            self.send({"error": str(e)}, 409)
        except (KeyError, ValueError):
            self.send({"error": "요청이 올바르지 않아요."}, 400)
        except (BrokenPipeError, ConnectionResetError):
            pass
        except Exception as e:
            traceback.print_exc()
            self.send({"error": str(e)}, 500)
        finally:
            if con:
                con.close()

    def do_GET(self):
        def page(con, q):
            with open(os.path.join(BASE, "index.html"), "rb") as f:
                self.send(f.read(), kind="text/html")
        self.handle_request({
            "/": page,
            "/api/ping": lambda con, q: self.send({"app": APP_ID}),
            "/api/state": lambda con, q: self.send(get_state(con)),
            "/api/children": lambda con, q: self.send(
                get_children(con, int(q["scan"]), int(q["parent"]), max(0, int(q.get("offset", 0))),
                             int(q.get("vs", 0)))),
            "/api/diff": lambda con, q: self.send(
                {scan: counts for scan, (_, counts) in get_diff(con, int(q["a"]), int(q["b"])).items()}),
            # 사진이 바뀌면 주소의 v도 바뀌므로 오래 보관해도 된다.
            "/api/photo": lambda con, q: self.send(get_photo(q["uuid"]), kind="image/jpeg",
                                                   cache="private, max-age=31536000"),
            "/api/dups": lambda con, q: self.send(
                get_dups(con, q.get("level"), max(0, int(q.get("offset", 0))))),
            "/api/big": lambda con, q: self.send(
                get_big(con, int(q["dir"]), min(max(0, int(q["min"])), 2 ** 62), q.get("drive", ""),
                        max(0, int(q.get("offset", 0))))),
        })

    def raw_body(self, limit):
        length = int(self.headers.get("Content-Length") or 0)
        if not 0 <= length <= limit:
            raise ValueError("너무 긴 요청")
        return self.rfile.read(length)

    def body(self):
        return json.loads(self.raw_body(MEMO_MAX * 12 + 200))  # JSON에서 한 글자는 최대 12바이트(유니코드 이스케이프 두 개)다.

    def do_POST(self):
        def scan(con, q):
            vol = next((v for v in volumes() if v["uuid"] == q["uuid"]), None)
            if not vol:
                return self.send({"error": "외장하드가 연결되어 있지 않아요."}, 409)
            if not job.start(vol):
                return self.send({"error": "다른 외장하드를 확인하고 있어요. 끝난 뒤에 다시 눌러 주세요."}, 409)
            self.send({"ok": True})

        def cancel(con, q):
            job.stop.set()
            self.send({"ok": True})

        def memo(con, q):
            b = self.body()
            self.send({"memo": save_memo(con, int(b["scan"]), int(b["node"]), str(b["text"]))})

        def delete(con, q):
            if job.state["running"]:
                raise UserError("외장하드를 기록하는 중이에요. 끝난 뒤에 지워 주세요.")
            delete_scan(con, int(self.body()["scan"]))
            self.send({"ok": True})

        def show(con, q):
            b = self.body()
            reveal(con, int(b["scan"]), int(b["node"]))
            self.send({"ok": True})

        def note(con, q):
            b = self.body()
            save_note(con, str(b["uuid"]), str(b["text"]))
            self.send({"ok": True})

        def photo(con, q):
            save_photo(con, q["uuid"], self.raw_body(PHOTO_MAX))
            self.send({"ok": True})
        self.handle_request({"/api/note": note, "/api/photo": photo, "/api/scan": scan, "/api/cancel": cancel, "/api/memo": memo,
                             "/api/delete": delete, "/api/reveal": show})


def already_running(url):
    try:
        with urllib.request.urlopen(url + "api/ping", timeout=2) as r:
            return json.load(r).get("app") == APP_ID
    except (OSError, ValueError):
        return False


def make_server():
    try:
        server = ThreadingHTTPServer((HOST, PORT), Handler)
    except OSError:  # 다른 프로그램이 같은 포트를 쓰고 있으면 빈 포트를 쓴다.
        server = ThreadingHTTPServer((HOST, 0), Handler)
    return server, f"http://{HOST}:{server.server_address[1]}/"


def main():
    url = f"http://{HOST}:{PORT}/"
    if already_running(url):
        webbrowser.open(url)
        return
    init_db()
    server, url = make_server()
    print(f"다모여 외장하드: {url}\n이 창을 닫으면 프로그램이 꺼집니다.")
    webbrowser.open(url)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass


if __name__ == "__main__":
    main()
