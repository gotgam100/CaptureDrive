"""실행: python3 -m unittest test_catalog   (임시 폴더만 쓰고 실제 기록은 건드리지 않는다)"""
import http.client
import os
import tempfile
import threading
import unicodedata
import unittest
from http.server import ThreadingHTTPServer
from unittest import mock

import catalog

T = 1_700_000_000


class CatalogTest(unittest.TestCase):
    def setUp(self):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        self.tmp = tmp.name
        p = mock.patch.object(catalog, "DATA", os.path.join(self.tmp, "data"))
        p.start()
        self.addCleanup(p.stop)
        catalog.init_db()
        self.con = catalog.connect()
        self.addCleanup(self.con.close)

    def drive(self, name, files):
        """files: {경로: (용량, 수정일)}"""
        root = os.path.join(self.tmp, name)
        for path, (size, mtime) in files.items():
            full = os.path.join(root, path)
            os.makedirs(os.path.dirname(full), exist_ok=True)
            with open(full, "wb") as f:
                f.write(b"x" * size)
            os.utime(full, (mtime, mtime))
        return {"uuid": name, "name": name, "mount": root}

    def scan(self, vol, **kw):
        return catalog.save_scan(self.con, vol, **kw)

    def children(self, scan, parent=0):
        return {x["name"]: x for x in catalog.get_children(self.con, scan, parent, 0)["items"]}

    def groups(self, level=None):
        return {g["name"]: g for g in catalog.get_dups(self.con, level, 0)["groups"]}

    def test_folder_totals_and_system_files(self):
        s = self.scan(self.drive("A", {"여행/a.jpg": (10, T), "여행/하위/b.jpg": (5, T + 100),
                                       "여행/.DS_Store": (99, T + 999), "여행/._a.jpg": (99, T + 999),
                                       ".Trashes/old": (99, T)}))
        top = self.children(s)
        self.assertEqual(list(top), ["여행"])
        self.assertEqual((top["여행"]["size"], top["여행"]["files"], top["여행"]["mtime"]), (15, 2, T + 100))
        self.assertEqual(set(self.children(s, top["여행"]["id"])), {"하위", "a.jpg"})

    def test_history_is_kept_per_scan(self):
        vol = self.drive("A", {"a.txt": (1, T)})
        first = self.scan(vol)
        self.drive("A", {"b.txt": (1, T)})
        second = self.scan(vol)
        self.assertEqual(set(self.children(first)), {"a.txt"})
        self.assertEqual(set(self.children(second)), {"a.txt", "b.txt"})
        # 같은 외장하드의 예전 기록은 중복으로 보지 않는다.
        self.assertEqual(self.groups(), {})

    def test_duplicate_folder_hides_its_contents(self):
        files = {"제주/1.jpg": (10, T), "제주/2.jpg": (20, T)}
        self.scan(self.drive("A", {f"여행/{k}": v for k, v in files.items()}))
        s = self.scan(self.drive("B", {**files, "다른것.txt": (1, T)}))
        self.assertEqual(set(self.groups("likely")), {"제주"})
        self.assertEqual(self.groups("maybe"), {})
        folder = self.children(s)["제주"]
        self.assertTrue(folder["dup"])
        self.assertTrue(self.children(s, folder["id"])["1.jpg"]["dup"])
        paths = [[x["name"] for x in p["path"]] for p in self.groups()["제주"]["at"]]
        self.assertCountEqual(paths, [["여행", "제주"], ["제주"]])

    def test_extra_copy_outside_folder_is_listed(self):
        self.scan(self.drive("A", {"제주/1.jpg": (10, T), "제주/2.jpg": (20, T), "따로/1.jpg": (10, T)}))
        self.scan(self.drive("B", {"제주/1.jpg": (10, T), "제주/2.jpg": (20, T)}))
        self.assertEqual(set(self.groups()), {"제주", "1.jpg"})

    def test_date_levels(self):
        self.scan(self.drive("A", {"가까움": (10, T), "다름": (20, T), "셋": (30, T), "크기": (1, T), "빈파일": (0, T)}))
        self.scan(self.drive("B", {"가까움": (10, T + 2), "다름": (20, T + 3), "셋": (30, T), "크기": (2, T), "빈파일": (0, T)}))
        self.scan(self.drive("C", {"셋": (30, T + 500)}))
        self.assertEqual(set(self.groups("likely")), {"가까움", "셋"})
        self.assertEqual(set(self.groups("maybe")), {"다름"})
        self.assertEqual([p["likely"] for p in self.groups()["셋"]["at"]], [1, 1, 0])

    def test_korean_names_match_across_disk_formats(self):
        self.assertEqual(catalog.clean(unicodedata.normalize("NFD", "한글")), "한글")
        catalog.clean(b"\xff.txt".decode("utf-8", "surrogateescape")).encode("utf-8")

    def test_failed_scan_leaves_nothing(self):
        vol = self.drive("A", {"a.txt": (1, T)})
        self.scan(vol)
        with self.assertRaises(catalog.UserError):
            self.scan(vol, cancelled=lambda: True)
        real, calls = os.stat, []

        def unplugged(path, *a, **k):
            if path == vol["mount"]:
                calls.append(path)
                if len(calls) > 1:
                    raise FileNotFoundError(path)
            return real(path, *a, **k)
        with mock.patch.object(catalog.shutil, "disk_usage", return_value=mock.Mock(total=1, free=0)), \
                mock.patch.object(catalog.os, "stat", unplugged), self.assertRaises(catalog.UserError):
            self.scan(vol)
        self.assertEqual(self.con.execute("SELECT COUNT(*) FROM scans").fetchone()[0], 1)
        self.assertEqual(self.con.execute("SELECT COUNT(*) FROM nodes").fetchone()[0], 1)

    def test_unreadable_folder_is_counted(self):
        vol = self.drive("A", {"막힘/a.txt": (1, T), "b.txt": (1, T)})
        blocked = os.path.join(vol["mount"], "막힘")
        os.chmod(blocked, 0)
        self.addCleanup(os.chmod, blocked, 0o700)
        s = self.scan(vol)
        row = self.con.execute("SELECT files, unreadable FROM scans WHERE id=?", (s,)).fetchone()
        self.assertEqual(tuple(row), (1, 1))
        # 읽지 못한 폴더는 빈 폴더와 구분된다.
        os.makedirs(os.path.join(vol["mount"], "빈폴더"))
        top = self.children(self.scan(vol))
        self.assertEqual((top["막힘"]["files"], top["막힘"]["blocked"]), (0, 1))
        self.assertEqual((top["빈폴더"]["files"], top["빈폴더"]["blocked"]), (0, 0))

    def test_memo_follows_path_across_scans(self):
        vol = self.drive("A", {"여행/a.jpg": (1, T)})
        first = self.scan(vol)
        folder = self.children(first)["여행"]["id"]
        catalog.save_memo(self.con, first, self.children(first, folder)["a.jpg"]["id"], " 원본 \n")
        self.drive("A", {"가.txt": (1, T)})
        second = self.scan(vol)
        other = self.scan(self.drive("B", {"여행/a.jpg": (1, T)}))
        for scan, memo in ((first, "원본"), (second, "원본"), (other, "")):
            top = self.children(scan)["여행"]
            self.assertEqual(top["memo"], "")
            self.assertEqual(self.children(scan, top["id"])["a.jpg"]["memo"], memo)
        catalog.save_memo(self.con, first, self.children(first, folder)["a.jpg"]["id"], "  ")
        self.assertEqual(self.children(first, folder)["a.jpg"]["memo"], "")
        for node, text in ((999, "x"), (0, "x"), (folder, "x" * (catalog.MEMO_MAX + 1))):
            with self.assertRaises(ValueError):
                catalog.save_memo(self.con, first, node, text)

    def test_delete_scan(self):
        a = self.drive("A", {"x.mov": (10, T)})
        first = self.scan(a)
        second = self.scan(a)
        other = self.scan(self.drive("B", {"x.mov": (10, T)}))
        catalog.save_memo(self.con, first, self.children(first)["x.mov"]["id"], "메모")
        catalog.delete_scan(self.con, first)
        self.assertEqual(set(self.groups()), {"x.mov"})
        self.assertEqual(set(self.children(second)), {"x.mov"})
        with self.assertRaises(catalog.UserError):
            catalog.delete_scan(self.con, first)
        catalog.delete_scan(self.con, second)
        self.assertEqual(self.groups(), {})
        self.assertEqual([r[0] for r in self.con.execute("SELECT name FROM drives")], ["B"])
        self.assertEqual([r[0] for r in self.con.execute("SELECT DISTINCT scan_id FROM nodes")], [other])
        self.assertTrue(os.path.exists(os.path.join(a["mount"], "x.mov")))
        self.assertEqual(self.children(self.scan(a))["x.mov"]["memo"], "메모")

    def test_compare_two_dates(self):
        vol = self.drive("A", {"같음/a": (1, T), "바뀜/b": (1, T), "바뀜/그대로": (1, T), "지움/c": (1, T), "지움/d": (1, T),
                               "안쪽/깊이/e": (1, T), "이름/옛": (5, T)})
        old = self.scan(vol)
        root = vol["mount"]
        for path in ("지움/c", "지움/d"):
            os.remove(os.path.join(root, path))
        os.rmdir(os.path.join(root, "지움"))
        os.rename(os.path.join(root, "이름/옛"), os.path.join(root, "이름/새"))  # 폴더의 용량, 개수, 날짜는 그대로다.
        self.drive("A", {"바뀜/b": (2, T), "안쪽/깊이/f": (1, T)})
        new = self.scan(vol)

        def marks(scan, other, parent=0, prefix=""):
            found = {}
            for x in catalog.get_children(self.con, scan, parent, 0, other)["items"]:
                found[prefix + x["name"]] = x["diff"]
                if x["is_dir"]:
                    found.update(marks(scan, other, x["id"], prefix + x["name"] + "/"))
            return {k: v for k, v in found.items() if v}
        self.assertEqual(marks(old, new), {
            "바뀜": "inside", "바뀜/b": "changed", "지움": "only", "지움/c": "only", "지움/d": "only",
            "안쪽": "inside", "안쪽/깊이": "inside", "이름": "inside", "이름/옛": "only"})
        self.assertEqual(marks(new, old), {
            "바뀜": "inside", "바뀜/b": "changed", "안쪽": "inside", "안쪽/깊이": "inside", "안쪽/깊이/f": "only",
            "이름": "inside", "이름/새": "only"})
        counts = {s: c for s, (_, c) in catalog.get_diff(self.con, new, old).items()}
        self.assertEqual(counts, {old: {"only": 2, "changed": 1}, new: {"only": 2, "changed": 1}})
        self.assertEqual(marks(new, self.scan(vol)), {})
        other = self.scan(self.drive("B", {"a": (1, T)}))
        for pair in ((old, old), (old, other)):
            with self.assertRaises(ValueError):
                catalog.get_diff(self.con, *pair)
        catalog.delete_scan(self.con, old)
        self.assertEqual(catalog._diff, {})

    def test_big_items(self):
        a = self.drive("A", {"큰/작은/a": (50, T), "큰/b": (60, T), "c": (99, T)})
        self.scan(a)
        self.scan(a)
        s = self.scan(self.drive("B", {"d": (100, T)}))
        catalog.save_memo(self.con, s, self.children(s)["d"]["id"], "메모")

        def big(*args):
            r = catalog.get_big(self.con, *args, 0)
            self.assertEqual(r["count"], len(r["items"]))
            return [("/".join(p["name"] for p in x["at"]), x["size"], x["memo"]) for x in r["items"]]
        self.assertEqual(big(1, 50, ""), [("큰", 110, ""), ("큰/작은", 50, "")])
        self.assertEqual(big(0, 99, ""), [("d", 100, "메모"), ("c", 99, "")])
        self.assertEqual(big(0, 60, "A"), [("c", 99, ""), ("큰/b", 60, "")])

    def test_reveal_in_finder(self):
        vol = self.drive("A", {"여행/a.jpg": (1, T)})
        s = self.scan(vol)
        folder = self.children(s)["여행"]["id"]
        node = self.children(s, folder)["a.jpg"]["id"]
        ok = mock.Mock(returncode=0)
        with mock.patch.object(catalog, "volumes", return_value=[vol]), \
                mock.patch.object(catalog.subprocess, "run", return_value=ok) as run:
            catalog.reveal(self.con, s, node)
            cmd = run.call_args[0][0]
            self.assertEqual(cmd[:2], ["open", "-R"])
            self.assertTrue(os.path.samefile(cmd[2], os.path.join(vol["mount"], "여행/a.jpg")))
            os.remove(os.path.join(vol["mount"], "여행/a.jpg"))
            with self.assertRaises(catalog.UserError):
                catalog.reveal(self.con, s, node)
            self.assertEqual(run.call_count, 1)
        with mock.patch.object(catalog, "volumes", return_value=[]), self.assertRaises(catalog.UserError):
            catalog.reveal(self.con, s, node)

    def test_memo_can_be_saved_while_scanning(self):
        vol = self.drive("A", {"a.txt": (1, T)})
        s = self.scan(vol)
        node = self.children(s)["a.txt"]["id"]

        def during(n):
            con = catalog.connect()
            catalog.save_memo(con, s, node, "스캔 중")
            con.close()
        self.scan(vol, on_progress=during)
        self.assertEqual(self.children(s)["a.txt"]["memo"], "스캔 중")

    def test_drive_photo_note_and_product_info_are_kept(self):
        vol = {**self.drive("A", {"a.txt": (1, T)}), "info": {"product": "WD My Book", "bus": "USB"}}
        self.scan(vol)

        def state(*connected):
            with mock.patch.object(catalog, "volumes", return_value=list(connected)):
                return catalog.get_state(self.con)["drives"][0]
        self.assertEqual(state()["info"], {})
        state(vol)
        state({**vol, "info": {"bus": "USB"}})  # 이번에 읽지 못한 값은 전에 읽은 값을 남긴다.
        self.assertEqual(state()["info"], vol["info"])
        tiff = os.path.join(self.tmp, "p.ppm")
        with open(tiff, "wb") as f:
            f.write(b"P6 2000 1000 255\n" + b"\x80" * 6_000_000)
        big = catalog.subprocess.run(["sips", "-s", "format", "png", tiff, "--out", tiff + ".png"], capture_output=True)
        self.assertEqual(big.returncode, 0)
        with open(tiff + ".png", "rb") as f:
            catalog.save_photo(self.con, "A", f.read())
        catalog.save_note(self.con, "A", " 검은색 ")
        d = state()
        self.assertTrue(d["photo"])
        self.assertEqual((d["note"], d["info"]), ("검은색", vol["info"]))
        self.assertEqual(catalog.get_photo("A")[:3], b"\xff\xd8\xff")
        with self.assertRaises(catalog.UserError):
            catalog.save_photo(self.con, "A", b"not a photo")
        self.assertEqual(state()["photo"], d["photo"])
        catalog.save_photo(self.con, "A", b"")
        self.assertEqual(state()["photo"], 0)
        with mock.patch.object(catalog, "volumes", return_value=[]), self.assertRaises(ValueError):
            catalog.save_note(self.con, "없는 외장하드", "x")

    def test_product_info_is_read_from_the_right_disk(self):
        def disk(name, product, vendor, **about):
            part = {"BSD Name": name + "s1", "Size": 900}
            media = {"BSD Name": name, "Whole": True, "Size": 1000, "IORegistryEntryChildren": [part]}
            return {"Device Characteristics": {"Product Name": product, "Vendor Name": vendor, **about},
                    "IORegistryEntryChildren": [{"IORegistryEntryChildren": [media]}]}
        out = catalog.plistlib.dumps([disk("disk4", "Other", "X"), disk("disk5", "PSSD  T7 ", "Samsung ", **{"Medium Type": "Solid State"})])
        with mock.patch.object(catalog.subprocess, "run", return_value=mock.Mock(stdout=out)):
            self.assertEqual(catalog.read_product("disk5s1"),
                             {"product": "Samsung PSSD T7", "kind": "SSD", "serial": "", "device_size": 1000})
            self.assertEqual(catalog.read_product("disk9s1"), {})
        with mock.patch.object(catalog.subprocess, "run", return_value=mock.Mock(stdout=b"")):
            self.assertEqual(catalog.read_product("disk5s1"), {})

    def test_old_records_are_upgraded(self):
        s = self.scan(self.drive("A", {"a.txt": (1, T)}))
        self.con.execute("ALTER TABLE nodes DROP COLUMN blocked")
        catalog.init_db()
        self.assertEqual(self.children(s)["a.txt"]["blocked"], 0)

    def test_scan_does_not_change_drive(self):
        vol = self.drive("A", {"여행/a.jpg": (10, T)})
        look = lambda: [(d, sorted(f), os.stat(d).st_mtime_ns) for d, _, f in os.walk(vol["mount"])]
        before = look()
        self.scan(vol)
        self.assertEqual(before, look())

    def test_other_sites_are_rejected(self):
        server = ThreadingHTTPServer((catalog.HOST, 0), catalog.Handler)
        threading.Thread(target=server.serve_forever, daemon=True).start()
        self.addCleanup(server.server_close)
        self.addCleanup(server.shutdown)
        port = server.server_address[1]

        def status(method, path, **headers):
            c = http.client.HTTPConnection(catalog.HOST, port)
            c.request(method, path, headers=headers)
            code = c.getresponse().status
            c.close()
            return code
        self.assertEqual(status("GET", "/api/ping"), 200)
        self.assertEqual(status("GET", "/api/state", Host="evil.example"), 403)
        self.assertEqual(status("POST", "/api/cancel", Origin="https://evil.example"), 403)
        self.assertEqual(status("GET", "/api/children?scan=x&parent=0"), 400)


if __name__ == "__main__":
    unittest.main()
