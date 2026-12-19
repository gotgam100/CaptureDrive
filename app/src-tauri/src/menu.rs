//! 맥 메뉴바. 누르면 화면에 이름만 알리고, 실제 일은 화면(app.js)이 한다.
use capturedrive_lib::{english, tl};
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem as Own, Submenu};
use tauri::{AppHandle, Emitter, Manager, State, Wry};

/// 화면이 켜고 끌 수 있는 항목
#[derive(Default)]
pub struct Items(Mutex<HashMap<&'static str, MenuItem<Wry>>>);

pub fn build(app: &AppHandle) -> tauri::Result<Menu<Wry>> {
    let mut all = HashMap::new();
    let mut item = |id: &'static str, label: &str, key: Option<&str>| -> tauri::Result<MenuItem<Wry>> {
        let x = MenuItem::with_id(app, id, label, true, key)?;
        all.insert(id, x.clone());
        Ok(x)
    };
    let line = || Own::separator(app);
    let menu = Menu::with_items(app, &[
        &Submenu::with_items(app, "CaptureDrive", true, &[
            &item("about", &tl!("CaptureDrive 정보", "About CaptureDrive"), None)?,
            &item("check", &tl!("업데이트 확인…", "Check for Updates…"), None)?,
            &line()?,
            &item("settings", &tl!("설정…", "Settings…"), Some("Cmd+,"))?,
            &line()?,
            &Own::hide(app, Some(&tl!("CaptureDrive 가리기", "Hide CaptureDrive")))?,
            &Own::quit(app, Some(&tl!("CaptureDrive 종료", "Quit CaptureDrive")))?,
        ])?,
        &Submenu::with_items(app, &tl!("파일", "File"), true, &[
            &item("recall", &tl!("연결된 외장하드 모두 기록", "Scan All Connected Drives"), None)?,
            &item("out", &tl!("내보내기…", "Export…"), Some("Cmd+E"))?,
            &line()?,
            &Own::close_window(app, Some(&tl!("창 닫기", "Close Window")))?,
        ])?,
        // 글자를 쓰는 칸에서 ⌘C, ⌘V가 되려면 이 항목들이 있어야 한다.
        &Submenu::with_items(app, &tl!("편집", "Edit"), true, &[
            &Own::undo(app, Some(&tl!("실행 취소", "Undo")))?,
            &Own::redo(app, Some(&tl!("다시 실행", "Redo")))?,
            &line()?,
            &Own::cut(app, Some(&tl!("잘라내기", "Cut")))?,
            &Own::copy(app, Some(&tl!("복사", "Copy")))?,
            &Own::paste(app, Some(&tl!("붙여넣기", "Paste")))?,
            &Own::select_all(app, Some(&tl!("전체 선택", "Select All")))?,
            &line()?,
            &item("find", &tl!("찾기", "Find"), Some("Cmd+F"))?,
        ])?,
        &Submenu::with_items(app, &tl!("보기", "View"), true, &[
            &item("cols", &tl!("칸", "Columns"), Some("Cmd+1"))?,
            &item("list", &tl!("목록", "List"), Some("Cmd+2"))?,
            &item("grid", &tl!("미리보기", "Grid"), Some("Cmd+3"))?,
            &line()?,
            &item("back", &tl!("뒤로", "Back"), Some("Cmd+["))?,
            &item("fwd", &tl!("앞으로", "Forward"), Some("Cmd+]"))?,
            &item("all", &tl!("모든 드라이브", "All Drives"), None)?,
            &line()?,
            &item("dup", &tl!("중복 파일 표시", "Mark Duplicates"), None)?,
            &item("big", &tl!("용량 큰 파일", "Large Files"), None)?,
            &item("one", &tl!("한 곳에만 있는 파일", "Files in One Place"), None)?,
            &item("cmp", &tl!("비교", "Compare"), None)?,
        ])?,
        &Submenu::with_items(app, &tl!("윈도우", "Window"), true, &[
            &Own::minimize(app, Some(&tl!("최소화", "Minimize")))?,
            &Own::maximize(app, Some(&tl!("확대/축소", "Zoom")))?,
            &Own::fullscreen(app, Some(&tl!("전체 화면", "Full Screen")))?,
        ])?,
    ])?;
    *app.state::<Items>().0.lock().unwrap() = all;
    Ok(menu)
}

pub fn pressed(app: &AppHandle, e: tauri::menu::MenuEvent) {
    let _ = app.emit("menu", e.id().as_ref());
}

/// 지금 쓸 수 없는 항목을 흐리게 한다.
#[tauri::command]
pub fn menu_state(items: State<Items>, on: HashMap<String, bool>) {
    let items = items.0.lock().unwrap();
    for (id, on) in on {
        if let Some(x) = items.get(id.as_str()) {
            let _ = x.set_enabled(on);
        }
    }
}

/// 고른 말을 적어 두는 파일. 화면이 뜨기 전에 메뉴바를 그 말로 만들어야 해서 화면의 설정과 따로 둔다.
fn lang_file() -> Option<std::path::PathBuf> {
    Some(dirs::data_dir()?.join("CaptureDrive/lang"))
}

pub fn load_lang() {
    if let Some(v) = lang_file().and_then(|p| std::fs::read_to_string(p).ok()) {
        capturedrive_lib::set_english(v.trim() == "en");
        system_lang();
    }
}

/// 메뉴바를 다시 만든다. 화면이 켜질 때마다 부르므로 바뀐 것이 없으면 그냥 둔다.
#[tauri::command]
pub fn set_lang(app: AppHandle, en: bool) -> Result<(), String> {
    if let Some(p) = lang_file() {
        let v = if en { "en" } else { "ko" };
        if std::fs::read_to_string(&p).ok().as_deref() != Some(v) {
            std::fs::write(p, v).map_err(|e| e.to_string())?;
        }
    }
    if en != english() {
        capturedrive_lib::set_english(en);
        system_lang();
        let menu = build(&app).map_err(|e| e.to_string())?;
        app.set_menu(menu).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// 맥이 직접 그리는 창(폴더 고르기 등)의 말. 다음에 앱을 켤 때부터 바뀐다.
#[cfg(target_os = "macos")]
fn system_lang() {
    use objc2_foundation::{ns_string, NSArray, NSUserDefaults};
    let v = NSArray::from_slice(&[if english() { ns_string!("en") } else { ns_string!("ko") }]);
    // 안전: AppleLanguages는 글자의 배열을 받는 값이다.
    unsafe { NSUserDefaults::standardUserDefaults().setObject_forKey(Some(&v), ns_string!("AppleLanguages")) };
}

#[cfg(not(target_os = "macos"))]
fn system_lang() {}

/// 앱스토어에서 개발자의 앱을 찾은 화면을 연다.
#[tauri::command]
pub fn more_apps() -> Result<(), String> {
    let ok = std::process::Command::new("/usr/bin/open").arg("macappstore://search.itunes.apple.com/WebObjects/MZSearch.woa/wa/search?q=Seunghwa%20BAEK").status();
    if ok.is_ok_and(|s| s.success()) { Ok(()) } else { Err(tl!("앱스토어를 열지 못했어요.", "Couldn’t open the App Store.")) }
}

/// 맥이 편집 메뉴에 저절로 붙이는 받아쓰기, 이모티콘, 자동 완성 항목을 끈다. 메뉴를 만들기 전에 불러야 한다.
#[cfg(target_os = "macos")]
pub fn trim_system_items() {
    use objc2_foundation::{ns_string, NSUserDefaults};
    let d = NSUserDefaults::standardUserDefaults();
    d.setBool_forKey(true, ns_string!("NSDisabledDictationMenuItem"));
    d.setBool_forKey(true, ns_string!("NSDisabledCharacterPaletteMenuItem"));
    d.setBool_forKey(false, ns_string!("NSAutoFillHeuristicControllerEnabled"));
}

#[cfg(not(target_os = "macos"))]
pub fn trim_system_items() {}
