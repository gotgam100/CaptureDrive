use super::*;

fn setup() -> (tempfile::TempDir, Arc<Core>, Volume) {
    let t = tempfile::tempdir().unwrap();
    let root = t.path().join("disk");
    fs::create_dir_all(root.join("사진/빈 폴더")).unwrap();
    fs::create_dir_all(root.join(".Trashes")).unwrap();
    for (f, s) in [("사진/메모.txt", "안녕하세요"), ("사진/a_b.zip", "12345"), ("사진/._a.jpg", "x"), (".DS_Store", "x"), (".Trashes/버림.txt", "x"), ("루트.txt", "글")] {
        fs::write(root.join(f), s).unwrap();
    }
    let core = Core::new(t.path().join("data"), None).unwrap();
    let v = Volume { uuid: "U1".into(), name: "시험".into(), mount: root, info: json!({"product": "가 나", "bus": "USB"}), usage: None };
    (t, core, v)
}

fn kids(core: &Arc<Core>, scan: i64, parent: i64) -> Vec<Value> {
    core.children(scan, parent).unwrap().as_array().unwrap().clone()
}

fn find<'a>(v: &'a [Value], name: &str) -> &'a Value {
    v.iter().find(|x| x["name"] == name).unwrap()
}

#[test]
fn records_sums_and_hides_system_files() {
    let (_t, core, v) = setup();
    let scan = core.save_scan(&core.open().unwrap(), &v).unwrap();
    let top = kids(&core, scan, 0);
    assert_eq!(top.iter().map(|x| x["name"].as_str().unwrap()).collect::<Vec<_>>(), ["사진", "루트.txt"]);
    assert_eq!((top[0]["files"].as_i64(), top[0]["size"].as_i64()), (Some(2), Some(20)));
    let inside = kids(&core, scan, top[0]["id"].as_i64().unwrap());
    assert_eq!(inside.len(), 3);
    assert_eq!(find(&inside, "빈 폴더")["files"], 0);
}

#[test]
fn decomposed_hangul_is_found_and_memo_survives_rescan() {
    let (_t, core, v) = setup();
    let nfd: String = "한글이름.txt".nfd().collect();
    fs::write(v.mount.join(&nfd), "x").unwrap();
    let con = core.open().unwrap();
    let scan = core.save_scan(&con, &v).unwrap();
    let id = find(&kids(&core, scan, 0), "한글이름.txt")["id"].as_i64().unwrap();
    assert!(real_path(&v.mount, &names_of(&con, scan, id).unwrap()).is_some());
    core.save_memo(scan, id, " 확인 ").unwrap();
    let again = core.save_scan(&con, &v).unwrap();
    assert_eq!(find(&kids(&core, again, 0), "한글이름.txt")["memo"], true);
    let r = core.search(&"한글".nfd().collect::<String>(), "all", "", false).unwrap();
    assert_eq!(r["counts"]["all"], 1);
}

#[test]
fn search_treats_wildcards_as_text() {
    let (_t, core, v) = setup();
    core.save_scan(&core.open().unwrap(), &v).unwrap();
    assert_eq!(core.search("a_b", "all", "", false).unwrap()["counts"]["all"], 1);
    assert_eq!(core.search("%", "all", "", false).unwrap()["counts"]["all"], 0);
    assert_eq!(core.search("_", "all", "", false).unwrap()["counts"]["all"], 1);
    assert_eq!(core.search("txt", "3", "", false).unwrap()["items"].as_array().unwrap().len(), 2);
}

#[test]
fn previews_resume_reuse_and_clean_up() {
    let (_t, core, v) = setup();
    let con = core.open().unwrap();
    let count = |sql: &str| con.query_row(sql, [], |r| r.get::<_, i64>(0)).unwrap();
    let first = core.save_scan(&con, &v).unwrap();
    core.stop.store(true, SeqCst);
    core.save_previews(&con, &v).unwrap();
    assert_eq!(count("SELECT pv_done FROM scans"), 0);
    core.stop.store(false, SeqCst);
    core.save_previews(&con, &v).unwrap();
    assert_eq!((count("SELECT pv_total FROM scans"), count("SELECT pv_done FROM scans")), (2, 2));
    assert_eq!(count("SELECT COUNT(*) FROM pv.previews WHERE status=0"), 2);
    let id = find(&kids(&core, first, 0), "루트.txt")["id"].as_i64().unwrap();
    assert!(core.jpeg(first, id).unwrap().starts_with(&[0xff, 0xd8]));

    fs::write(v.mount.join("루트.txt"), "바뀐 글").unwrap();
    let second = core.save_scan(&con, &v).unwrap();
    let (all, todo, _) = targets(&con, second, 1).unwrap();
    assert_eq!((all, todo.len()), (2, 1)); // 바뀐 파일만 다시 만든다.
    core.save_previews(&con, &v).unwrap();
    assert_eq!(count("SELECT COUNT(*) FROM pv.previews"), 3);
    core.delete(first).unwrap();
    assert_eq!(count("SELECT COUNT(*) FROM pv.previews"), 2);
    core.set_docs("U1", true).unwrap();
    assert_eq!(count("SELECT COUNT(*) FROM pv.previews"), 0);
    core.delete(second).unwrap();
    assert_eq!(count("SELECT COUNT(*) FROM drives"), 0);
}

#[test]
fn changed_file_is_not_captured() {
    let (_t, core, v) = setup();
    let con = core.open().unwrap();
    core.save_scan(&con, &v).unwrap();
    fs::remove_file(v.mount.join("루트.txt")).unwrap();
    core.save_previews(&con, &v).unwrap();
    assert_eq!(con.query_row("SELECT COUNT(*) FROM pv.previews WHERE status=3", [], |r| r.get::<_, i64>(0)).unwrap(), 1);
}

#[test]
fn long_sequences_are_sampled_but_photos_are_not() {
    let (_t, core, v) = setup();
    for i in 0..40 {
        for e in ["tga", "jpg"] {
            fs::write(v.mount.join(format!("컷_{i:04}.{e}")), "x").unwrap();
        }
    }
    let con = core.open().unwrap();
    let scan = core.save_scan(&con, &v).unwrap();
    let (all, todo, _) = targets(&con, scan, 1).unwrap();
    assert_eq!(all as usize, todo.len());
    let n = |e: &str| todo.iter().filter(|t| t.name.ends_with(e)).count();
    assert_eq!((n("tga"), n("jpg")), (SEQ_KEEP, 40));
}

#[test]
fn unplugged_drive_leaves_nothing() {
    let (_t, core, v) = setup();
    let con = core.open().unwrap();
    fs::remove_dir_all(&v.mount).unwrap();
    assert!(core.save_scan(&con, &v).is_err());
    assert_eq!(con.query_row("SELECT COUNT(*) FROM scans", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
}

#[test]
fn drive_info_is_merged_and_cover_is_kept() {
    let (t, core, mut v) = setup();
    let scan = core.save_scan(&core.open().unwrap(), &v).unwrap();
    core.save_info(&v).unwrap();
    v.info = json!({"kind": "SSD"});
    core.save_info(&v).unwrap();
    let d = || core.state().unwrap()["drives"][0].clone();
    assert_eq!(d()["info"], json!({"product": "가 나", "bus": "USB", "kind": "SSD"}));
    assert_eq!((d()["cover"].as_str(), d()["photo"].is_null()), (Some(""), true));

    let png = STANDARD.encode(include_bytes!("../icons/icon.png"));
    core.set_cover("U1", "photo", Some(&png)).unwrap();
    let url = format!("/cover/{}", d()["photo"].as_str().unwrap());
    assert!(core.image(&url).unwrap().starts_with(&[0xff, 0xd8]));
    assert!(core.set_cover("U1", "photo", Some("AAAA")).is_err());
    core.set_cover("U1", "slim/navy", None).unwrap();
    core.save_info(&v).unwrap();
    assert_eq!((d()["cover"].as_str(), d()["photo"].is_null()), (Some("slim/navy"), false));
    assert!(core.image("/cover/99/1").is_none() && core.image("/x").is_none());

    let c = core.contents(scan).unwrap();
    assert_eq!(c.as_array().unwrap().iter().map(|x| x[1].as_i64().unwrap()).sum::<i64>(), 3);
    drop(t);
}

#[test]
fn first_version_data_gets_cover_column() {
    let t = tempfile::tempdir().unwrap();
    Connection::open(t.path().join("user.db")).unwrap().execute_batch("
        CREATE TABLE drive_extra (uuid TEXT PRIMARY KEY, info TEXT NOT NULL DEFAULT '{}', note TEXT NOT NULL DEFAULT '', photo BLOB, photo_at INTEGER NOT NULL DEFAULT 0);
        INSERT INTO drive_extra (uuid, note) VALUES ('U1', '남김');").unwrap();
    for _ in 0..2 {
        let core = Core::new(t.path().into(), None).unwrap();
        let r: (String, String) = core.open().unwrap().query_row("SELECT note, cover FROM user.drive_extra", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert_eq!(r, ("남김".into(), "".into()));
    }
}

/// 두 번째 드라이브: 사진 폴더는 통째로 같고, 큰 파일은 한 드라이브 안에 두 번 있다.
fn two_drives() -> (tempfile::TempDir, Arc<Core>) {
    let (t, core, v) = setup();
    let other = t.path().join("disk2");
    fs::create_dir_all(other.join("백업/사진")).unwrap();
    fs::create_dir_all(other.join("하나")).unwrap();
    let copy = |from: PathBuf, to: PathBuf| {
        fs::write(&to, fs::read(&from).unwrap()).unwrap();
        let time = fs::metadata(&from).unwrap().modified().unwrap();
        fs::File::options().write(true).open(&to).unwrap().set_modified(time).unwrap();
    };
    for f in ["메모.txt", "a_b.zip"] {
        copy(v.mount.join("사진").join(f), other.join("백업/사진").join(f));
    }
    fs::write(other.join("하나/큰|것.mov"), vec![1; 5000]).unwrap();
    copy(other.join("하나/큰|것.mov"), other.join("큰|것.mov"));
    fs::write(other.join("하나/이름만, 같음.txt"), "1").unwrap();
    let con = core.open().unwrap();
    core.save_scan(&con, &v).unwrap();
    let v2 = Volume { uuid: "U2".into(), name: "둘째".into(), mount: other, ..v };
    core.save_scan(&con, &v2).unwrap();
    (t, core)
}

fn names(v: &Value) -> Vec<&str> {
    v["items"].as_array().unwrap().iter().map(|x| x["name"].as_str().unwrap()).collect()
}

#[test]
fn duplicates_are_split_by_drive() {
    let (_t, core) = two_drives();
    let same = core.dups(false, "extra", true).unwrap();
    assert_eq!((names(&same), same["sum"].as_i64()), (vec!["큰|것.mov"], Some(5000)));
    assert_eq!(same["items"][0]["places"].as_array().unwrap().len(), 2);
    let across = core.dups(true, "extra", true).unwrap();
    assert_eq!((names(&across), across["sum"].as_i64()), (vec!["사진"], Some(20))); // 안의 파일은 따로 나오지 않는다.
}

#[test]
fn big_and_single_copy_files() {
    let (_t, core) = two_drives();
    assert_eq!(names(&core.big(false, 1000, "").unwrap()), ["큰|것.mov", "큰|것.mov"]);
    assert_eq!(core.big(false, 1000, "U1").unwrap()["count"], 0);
    assert_eq!(names(&core.big(true, 6, "U2").unwrap()), ["하나", "백업", "사진"]);
    let sum = core.alone("").unwrap();
    assert_eq!((sum[0]["safe"].as_i64(), sum[0]["only"].as_i64()), (Some(20), Some(10001)));
    assert_eq!(names(&core.alone("U2").unwrap()), ["하나", "큰|것.mov"]); // 통째로 하나뿐인 폴더는 폴더만
    assert_eq!(names(&core.alone("U1").unwrap()), ["루트.txt"]);
    let first = core.alone("").unwrap()[1]["only"].as_i64().unwrap();
    core.delete(2).unwrap(); // 사본이 있던 기록을 지우면 다시 견준다.
    assert!(core.alone("").unwrap()[0]["only"].as_i64().unwrap() > first);
}

#[test]
fn search_sorts_and_keeps_only_matching_branches() {
    let (_t, core) = two_drives();
    let r = core.search(".", "all", "size", true).unwrap();
    assert_eq!(names(&r)[..2], ["큰|것.mov", "큰|것.mov"]);
    assert_eq!(*names(&core.search(".", "all", "size", false).unwrap()).last().unwrap(), "큰|것.mov");
    let w = core.search("txt", "all", "where", true).unwrap();
    assert_eq!(w["items"][0]["where"], "하나");
    assert_eq!(r["drives"].as_array().unwrap().len(), 2);
    let top = core.search_tree("메모", "all", 2, 0).unwrap();
    assert_eq!((top.as_array().unwrap().len(), top[0]["name"].as_str(), top[0]["found"].as_i64()), (1, Some("백업"), Some(1)));
    let top = core.search_tree("백업", "all", 2, 0).unwrap();
    assert_eq!(core.search_tree("백업", "all", 2, top[0]["id"].as_i64().unwrap()).unwrap().as_array().unwrap().len(), 1);
}

#[test]
fn export_writes_readable_files_without_overwriting() {
    let (t, core) = two_drives();
    let id = find(&kids(&core, 1, 0), "루트.txt")["id"].as_i64().unwrap();
    core.save_memo(1, id, "첫 줄\n\"둘째\"").unwrap();
    let out = t.path().join("out");
    fs::create_dir(&out).unwrap();
    let mut a = json!({"summary": true, "list": true, "memos": true, "drives": []});
    let sizes = core.export(&a).unwrap();
    a["dir"] = json!(out);
    let one = core.export(&a).unwrap();
    let two = core.export(&a).unwrap();
    assert_ne!(one[0], two[0]);
    let md = fs::read_to_string(one[0].as_str().unwrap()).unwrap();
    let csv = fs::read_to_string(one[1].as_str().unwrap()).unwrap();
    assert_eq!((sizes["summary"].as_u64().unwrap() as usize, sizes["list"].as_u64().unwrap() as usize), (md.len(), csv.len()));
    assert!(md.contains("큰\\|것.mov") && md.contains("## 메모") && md.contains("여러 드라이브에 있는 것"));
    assert!(csv.starts_with('\u{feff}') && csv.contains("\"이름만, 같음.txt\"") && csv.contains("\"첫 줄\n\"\"둘째\"\"\""));
    assert!(csv.contains("시험,/사진,메모.txt,문서,15,"));
    a["drives"] = json!(["U2"]);
    a["memos"] = json!(false);
    let md = fs::read_to_string(core.export(&a).unwrap()[0].as_str().unwrap()).unwrap();
    assert!(!md.contains("시험") && !md.contains("## 메모") && !md.contains("한 드라이브에만"));
}

#[test]
fn export_folder_must_be_on_this_mac() {
    let (t, core, _v) = setup();
    assert!(core.only_this_mac(t.path()).is_ok());
    assert!(core.only_this_mac(Path::new("/dev")).is_err()); // 다른 장치
    assert!(core.only_this_mac(&t.path().join("없음")).is_err());
}

#[test]
fn marks_tell_exact_and_possible_duplicates_apart() {
    let (t, core) = two_drives();
    let other = t.path().join("disk2");
    // 이름과 크기는 같고 날짜만 다른 파일
    fs::write(other.join("하나/루트.txt"), fs::read(t.path().join("disk/루트.txt")).unwrap()).unwrap();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(90_000);
    fs::File::options().write(true).open(other.join("하나/루트.txt")).unwrap().set_modified(old).unwrap();
    let con = core.open().unwrap();
    let uuid: String = con.query_row("SELECT uuid FROM drives WHERE name='둘째'", [], |r| r.get(0)).unwrap();
    let v = Volume { uuid, name: "둘째".into(), mount: other, ..setup().2 };
    let scan = core.save_scan(&con, &v).map(|_| con.query_row("SELECT MAX(id) FROM scans", [], |r| r.get::<_, i64>(0)).unwrap()).unwrap();
    let id = find(&kids(&core, 1, 0), "루트.txt")["id"].as_i64().unwrap();
    let dir = find(&kids(&core, 1, 0), "사진")["id"].as_i64().unwrap();
    let m = core.marks().unwrap();
    assert!(m["1"][1].as_array().unwrap().contains(&json!(id)) && !m["1"][0].as_array().unwrap().contains(&json!(id)));
    assert!(m["1"][0].as_array().unwrap().contains(&json!(dir)));
    assert!(m.get("2").is_none() && m.get(scan.to_string()).is_some()); // 가장 최근 기록에만 표시한다.
    let w = core.twins(1, id).unwrap();
    assert_eq!((w["count"].as_i64(), w["items"][0]["same"].as_bool(), w["items"][0]["where"].as_str()), (Some(1), Some(false), Some("하나")));
    assert_eq!(core.twins(1, dir).unwrap()["items"][0]["same"], true);
    assert_eq!(core.twins(2, 1).unwrap()["count"], 0);
}

#[test]
fn hashes_settle_what_names_and_dates_cannot() {
    let t = tempfile::tempdir().unwrap();
    let core = Core::new(t.path().join("data"), None).unwrap();
    let con = core.open().unwrap();
    let vol = |n: &str| Volume { uuid: n.into(), name: n.into(), mount: t.path().join(n), info: json!({}), usage: None };
    let old = std::time::SystemTime::now() - Duration::from_secs(90_000);
    let put = |p: &str, data: &[u8], aged: bool| {
        let p = t.path().join(p);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, data).unwrap();
        if aged {
            fs::File::options().write(true).open(&p).unwrap().set_modified(old).unwrap();
        }
    };
    let big = vec![7u8; 300_000];
    let mut middle = big.clone();
    middle[150_000] = 1; // 읽지 않는 가운데만 다르다.
    let other = vec![9u8; 300_000];
    let mut tail = other.clone();
    tail[299_999] = 1;
    for (d, aged) in [("A", false), ("B", true)] {
        put(&format!("{d}/날짜만 다름.mov"), &big, aged);
        put(&format!("{d}/틀.tga"), if aged { &middle } else { &big }, aged); // 확신할 수 없다.
        put(&format!("{d}/내용이 다름.mp4"), if aged { &tail } else { &other }, aged);
        put(&format!("{d}/{}/글.txt", if aged { "바꾼 폴더" } else { "폴더" }), "같은 글".as_bytes(), aged);
    }
    put("B/이름도 다름.mov", &big, true);
    for d in ["A", "B"] {
        core.save_scan(&con, &vol(d)).unwrap();
    }
    let (a, b) = (core.analysis(&con).unwrap(), |a: &Analysis, n: &str| a.items.iter().position(|x| x.name == n).unwrap());
    let marks = |a: &Analysis| ["날짜만 다름.mov", "틀.tga", "내용이 다름.mp4", "이름도 다름.mov", "폴더", "글.txt"].map(|n| a.mark(b(a, n)));
    assert_eq!(marks(&a), [1, 1, 1, 0, 0, 1]); // 해시가 없을 때
    for d in ["A", "B"] {
        core.save_prints(&con, &vol(d)).unwrap();
    }
    let a = core.analysis(&con).unwrap();
    assert_eq!(marks(&a), [2, 1, 0, 2, 2, 2]);
    assert_eq!(a.twins(b(&a, "이름도 다름.mov")).len(), 2);
    assert_eq!(prints::todo(&con, 1, 1).unwrap().1.len(), 0);

    // 바뀐 파일만 다시 읽고, 쓰지 않게 된 것은 기록을 지울 때 함께 지운다.
    put("A/틀.tga", &[&tail[..], &[1]].concat(), false);
    let scan = core.save_scan(&con, &vol("A")).unwrap();
    assert_eq!(prints::todo(&con, scan, 1).unwrap().1.len(), 1);
    core.save_prints(&con, &vol("A")).unwrap();
    let count = || con.query_row("SELECT COUNT(*) FROM pv.prints WHERE drive_id=1", [], |r| r.get::<_, i64>(0)).unwrap();
    assert_eq!(count(), 5);
    let a = core.analysis(&con).unwrap();
    assert_eq!(a.mark(b(&a, "틀.tga")), 0);
    core.delete(1).unwrap();
    assert_eq!(count(), 4);
    let r = core.dups(true, "name", false).unwrap();
    let (mut want, got) = (names(&r), names(&r));
    want.sort();
    assert_eq!(got, want);
    let md = export::list(&con, &core.analysis(&con).unwrap(), false).unwrap();
    assert!(md.lines().skip(1).filter(|l| l.contains(".mov")).all(|l| l.split(',').nth(8).unwrap().len() == 32));
}

#[test]
fn shooting_info_is_read_from_photos() {
    let (_t, core, v) = setup();
    fs::copy("icons/icon.png", v.mount.join("그림.png")).unwrap();
    let con = core.open().unwrap();
    let scan = core.save_scan(&con, &v).unwrap();
    core.save_prints(&con, &v).unwrap();
    let id = find(&kids(&core, scan, 0), "그림.png")["id"].as_i64().unwrap();
    let p = core.preview(scan, id).unwrap();
    assert!(p["info"]["w"].as_i64().unwrap() > 0 && p["info"].get("at").is_none());
}

#[test]
fn drives_are_recorded_one_after_another() {
    let t = tempfile::tempdir().unwrap();
    let core = Core::new(t.path().join("data"), None).unwrap();
    let vol = |n: &str| Volume { uuid: n.into(), name: n.into(), mount: t.path().join(n), info: json!({}), usage: None };
    for n in ["가", "나"] {
        fs::create_dir_all(t.path().join(n)).unwrap();
        for i in 0..2000 {
            fs::write(t.path().join(n).join(format!("{i}.bin")), "x").unwrap();
        }
    }
    core.start(vol("가"), true).unwrap();
    core.start(vol("나"), true).unwrap();
    core.start(vol("나"), true).unwrap(); // 두 번 눌러도 한 번만 줄을 선다.
    core.start(vol("다"), true).unwrap();
    assert_eq!(core.state().unwrap()["job"]["queue"], json!(["나", "다"]));
    core.api("unqueue", &json!({"uuid": "다"})).unwrap();
    while core.job.lock().unwrap().running {
        std::thread::sleep(Duration::from_millis(5));
    }
    let j = core.state().unwrap()["job"].clone();
    // 줄에 선 드라이브는 차례가 됐을 때 연결을 다시 확인한다. 시험용 폴더는 진짜 외장하드가 아니라 여기에서 걸러진다.
    assert_eq!((j["fails"].as_i64(), j["error"].as_str()), (Some(1), Some("나: 외장하드가 연결되어 있지 않아요.")));
    // 지금 맥에 꽂혀 있는 외장하드도 함께 나오므로 기록된 것만 센다.
    assert_eq!(core.state().unwrap()["drives"].as_array().unwrap().iter().filter(|d| !d["id"].is_null()).count(), 1);
}

#[test]
fn same_named_drives_stay_apart() {
    let (_t, core, v) = setup();
    let con = core.open().unwrap();
    let other = Volume { uuid: "U2".into(), ..v.clone() };
    for v in [&v, &other, &v, &other] {
        core.save_scan(&con, v).unwrap();
    }
    let d = core.state().unwrap()["drives"].clone();
    let got: Vec<_> = d.as_array().unwrap().iter().map(|d| (d["uuid"].as_str().unwrap(), d["name"].as_str().unwrap(), d["scans"].as_array().unwrap().len())).collect();
    assert_eq!(got, [("U1", "시험", 2), ("U2", "시험 (2)", 2)]);
}

#[test]
fn drive_notes_and_tags_survive_rescan() {
    let (_t, core, v) = setup();
    let con = core.open().unwrap();
    let scan = core.save_scan(&con, &v).unwrap();
    core.save_note("U1", " 납품용 ").unwrap();
    core.save_info(&v).unwrap();
    let top = kids(&core, scan, 0);
    let (dir, file) = (top[0]["id"].as_i64().unwrap(), top[1]["id"].as_i64().unwrap());
    core.set_tag(scan, dir, " 납품  완료 ", true).unwrap();
    assert_eq!(core.set_tag(scan, dir, "보관", true).unwrap(), json!(["납품 완료", "보관"]));
    core.set_tag(scan, file, "보관", true).unwrap();
    assert!(core.set_tag(scan, file, "  ", true).is_err());
    let again = core.save_scan(&con, &v).unwrap();
    let s = core.state().unwrap();
    assert_eq!((s["drives"][0]["note"].as_str(), s["tags"][1]["name"].as_str(), s["tags"][1]["count"].as_i64()), (Some("납품용"), Some("보관"), Some(2)));
    assert!(s["drives"][0]["seen"].as_i64().unwrap() > 1_700_000_000); // save_info는 연결될 때 불린다.
    assert_ne!(s["tags"][0]["color"], s["tags"][1]["color"]);
    assert_eq!(find(&kids(&core, again, 0), "사진")["tags"], json!(["납품 완료", "보관"]));
    core.edit_tag("납품 완료", "보관", 0).unwrap(); // 있는 이름으로 바꾸면 합친다.
    assert_eq!(core.state().unwrap()["tags"].as_array().unwrap().len(), 1);
    fs::remove_file(v.mount.join("루트.txt")).unwrap();
    core.save_scan(&con, &v).unwrap();
    let r = core.tagged("보관").unwrap();
    assert_eq!((names(&r), r["missing"].as_i64(), r["items"][0]["tags"].clone()), (vec!["사진"], Some(1), json!(["보관"])));
    let a = core.analysis(&con).unwrap();
    assert!(export::summary(&con, &a, true).unwrap().contains("납품용") && export::list(&con, &a, true).unwrap().contains(",보관\r\n"));
    core.delete_tag("보관").unwrap();
    assert_eq!(core.tagged("").unwrap()["count"], 0);
}

#[test]
fn two_dates_and_two_drives_are_compared() {
    let t = tempfile::tempdir().unwrap();
    let core = Core::new(t.path().join("data"), None).unwrap();
    let con = core.open().unwrap();
    let vol = |n: &str| Volume { uuid: n.into(), name: n.into(), mount: t.path().join(n), info: json!({}), usage: None };
    let put = |p: &str, data: &str| {
        let p = t.path().join(p);
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(p, data).unwrap();
    };
    for (f, s) in [("그대로.txt", "그대로"), ("바뀜.txt", "처음"), ("지움/하나.txt", "지울 것"), ("지움/둘.txt", "지울 것 2"), ("옮김/안/가.txt", "옮길 것"),
        ("옮김/나.txt", "옮길 것 2"), ("옛 이름.txt", "이름 바꿀 것"), ("복사할 것.txt", "복사본이 생김")] {
        put(&format!("A/{f}"), s);
    }
    let one = core.save_scan(&con, &vol("A")).unwrap();
    core.save_prints(&con, &vol("A")).unwrap();
    let a = t.path().join("A");
    put("A/바뀜.txt", "나중에 바꿈");
    fs::remove_dir_all(a.join("지움")).unwrap();
    fs::create_dir(a.join("새 자리")).unwrap();
    fs::rename(a.join("옮김"), a.join("새 자리/옮김")).unwrap();
    fs::rename(a.join("옛 이름.txt"), a.join("새 이름.txt")).unwrap();
    put("A/새 폴더/복사본.txt", "복사본이 생김");
    let two = core.save_scan(&con, &vol("A")).unwrap();
    core.save_prints(&con, &vol("A")).unwrap();
    let look = |a, b| (0..4).map(|p| core.compare(a, b, p, "name", false).unwrap()).collect::<Vec<_>>();
    let r = look(one, two);
    assert_eq!(r.iter().map(names).collect::<Vec<_>>(), [vec!["새 폴더"], vec!["지움"], vec!["바뀜.txt"], vec!["새 이름.txt", "옮김"]]);
    assert_eq!((r[3]["items"][0]["pair"]["name"].as_str(), r[0]["same"].as_i64(), r[1]["parts"][1]["files"].as_i64()), (Some("옛 이름.txt"), Some(2), Some(2)));
    assert!(core.compare(one, one, 0, "name", false).is_err());

    // 자리가 달라도 내용이 같으면 둘 다 있는 것이다.
    put("B/백업/그대로 사본.txt", "그대로");
    put("B/바뀜.txt", "B에서 바꿈");
    put("B/혼자.txt", "B에만 있음");
    let b = core.save_scan(&con, &vol("B")).unwrap();
    core.save_prints(&con, &vol("B")).unwrap();
    let r = look(two, b);
    assert_eq!(r[0]["across"], true);
    assert_eq!((names(&r[0]), names(&r[2]), names(&r[3])), (vec!["혼자.txt"], vec!["바뀜.txt"], vec!["그대로.txt"]));
    assert_eq!(r[3]["items"][0]["pair"]["where"], "백업");
    assert_eq!(names(&look(b, two)[0]), names(&r[1])); // 자리를 바꾸면 한쪽에만 있는 것도 서로 바뀐다.
    assert_eq!(names(&r[1]), ["복사할 것.txt", "새 이름.txt", "새 자리", "새 폴더"]);

    // 안의 파일이 흩어져 있어 통째로 같은 폴더가 없으면, 가장 큰 파일의 사본이 있는 자리를 알려 준다.
    put("B/흩어짐 1/가.txt", "옮길 것");
    put("B/흩어짐 2/다른 이름.txt", "옮길 것 2");
    let b = core.save_scan(&con, &vol("B")).unwrap();
    core.save_prints(&con, &vol("B")).unwrap();
    let r = core.compare(two, b, 3, "name", false).unwrap();
    let x = find(r["items"].as_array().unwrap(), "새 자리");
    assert_eq!((x["pair"]["loose"].as_bool(), x["pair"]["where"].as_str(), x["pair"]["name"].as_str()), (Some(true), Some("흩어짐 2"), Some("다른 이름.txt")));
}

/// 사용자가 읽는 문구는 한글과 영어를 함께 적는다. L('한글', …)과 tl!("한글", …) 밖에 한글이 있으면 영어가 빠진 것이다.
#[test]
fn both_languages() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let korean = |s: &str| s.chars().any(|c| ('가'..='힣').contains(&c));
    let mut bad = Vec::new();
    for f in ["../ui/index.html", "../ui/app.js", "../ui/icons.js", "src/lib.rs", "src/export.rs", "src/platform.rs", "src/menu.rs", "src/main.rs", "src/update.rs", "src/compare.rs", "src/analyze.rs", "src/prints.rs"] {
        let text = std::fs::read_to_string(root.join(f)).unwrap();
        for (n, line) in text.lines().enumerate() {
            // 주석과, 어느 말에서든 그대로 보여 주는 언어 이름은 뺀다. "--"는 SQL의 주석이다.
            let start = line.trim_start();
            if ["//", "/*", "*", "--"].iter().any(|c| start.starts_with(c)) {
                continue;
            }
            let mut s = line.replace("언어 / Language", "").replace("한국어", "");
            if let Some(i) = s.find(" // ").or(s.find(" /* ")).or(s.find(" -- ")) {
                s.truncate(i);
            }
            for (open, quotes) in [("L(", "'`"), ("tl!(", "\"")] {
                let mut from = 0;
                while let Some(i) = s[from..].find(open).map(|i| i + from + open.len()) {
                    from = i;
                    let Some(q) = s[i..].chars().next().filter(|q| quotes.contains(*q)) else { continue };
                    let Some(len) = s[i + 1..].find(q) else { continue };
                    if s[i + 1 + len + 1..].starts_with(',') {
                        s.replace_range(i + 1..i + 1 + len, "");
                    }
                }
            }
            if korean(&s) && !s.contains("외장하드목록\")") {
                bad.push(format!("{f}:{} {}", n + 1, s.trim()));
            }
        }
    }
    assert!(bad.is_empty(), "영어가 없는 문구:\n{}", bad.join("\n"));
}

#[test]
fn deleted_scan_numbers_are_not_used_again() {
    let (_t, core, v) = setup();
    let con = core.open().unwrap();
    let first = core.save_scan(&con, &v).unwrap();
    let second = core.save_scan(&con, &v).unwrap();
    core.compare(first, second, 0, "size", true).unwrap();
    core.delete(second).unwrap();
    fs::write(v.mount.join("새것.txt"), "새 글").unwrap();
    let third = core.save_scan(&con, &v).unwrap();
    assert!(third > second);
    assert_eq!(core.compare(first, third, 0, "size", true).unwrap()["count"], 1);
    for s in [first, third] {
        core.delete(s).unwrap();
    }
    assert!(core.save_scan(&con, &v).unwrap() > third);
}

#[test]
fn deleting_gives_space_back() {
    let (t, core, v) = setup();
    let con = core.open().unwrap();
    let scan = core.save_scan(&con, &v).unwrap();
    for i in 0..300 {
        con.execute("INSERT INTO pv.previews (drive_id, key, kind, status, jpeg) VALUES (1,?,3,0,randomblob(20000))", [format!("x{i}")]).unwrap();
    }
    core.delete(scan).unwrap();
    drop(con);
    assert!(fs::metadata(t.path().join("data/previews.db")).unwrap().len() < 1_000_000);
}

#[test]
fn file_that_came_back_is_captured_on_rescan() {
    let (_t, core, v) = setup();
    let con = core.open().unwrap();
    let (file, away) = (v.mount.join("루트.txt"), v.mount.join("../치워 둔 것"));
    core.save_scan(&con, &v).unwrap();
    fs::rename(&file, &away).unwrap();
    core.save_previews(&con, &v).unwrap();
    fs::rename(&away, &file).unwrap();
    core.run(&v, true).unwrap();
    assert_eq!(con.query_row("SELECT COUNT(*) FROM pv.previews WHERE status=3", [], |r| r.get::<_, i64>(0)).unwrap(), 0);
}

#[test]
fn summary_has_tags() {
    let (_t, core, v) = setup();
    let con = core.open().unwrap();
    let scan = core.save_scan(&con, &v).unwrap();
    let id = find(&kids(&core, scan, 0), "루트.txt")["id"].as_i64().unwrap();
    core.set_tag(scan, id, "보관", true).unwrap();
    let a = Analysis::new(&con, &[]).unwrap();
    assert!(export::summary(&con, &a, true).unwrap().contains("| 보관 | 시험 / 루트.txt |"));
    assert!(!export::summary(&con, &a, false).unwrap().contains("보관"));
}

#[test]
fn eject_is_blocked_while_scanning_or_queued() {
    let (_t, core, _v) = setup();
    assert!(core.eject_guard("U1").is_ok());
    {
        let mut j = core.job.lock().unwrap();
        j.running = true;
        j.uuid = "U1".into();
        j.queue.push(("U2".into(), "대기중".into(), true));
    }
    assert!(core.eject_guard("U1").is_err());
    assert!(core.eject_guard("U2").is_err());
    assert!(core.eject_guard("U3").is_ok());
}
