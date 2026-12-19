//! 자동 업데이트. 공개 저장소의 최신 배포에서 latest.json을 읽고, 전용 열쇠로 서명한 파일만 설치한다. 알림 창은 화면(app.js)이 그린다.
use capturedrive_lib::{tl, Core};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Emitter, State};
use tauri_plugin_updater::{Error, Update, UpdaterExt};

/// 찾아 둔 새 버전. '지금 설치'를 누르면 이것을 받는다.
#[derive(Default)]
pub struct Found(Mutex<Option<Update>>);

#[tauri::command]
pub async fn check_update(app: AppHandle, found: State<'_, Found>) -> Result<Value, String> {
    let fail = |e| match e {
        Error::ReleaseNotFound => tl!("아직 공개된 새 버전이 없어요.", "No release has been published yet."),
        e => format!("{} ({e})", tl!("새 버전을 확인하지 못했어요. 인터넷 연결을 확인해 주세요.", "Couldn’t check for updates. Check your internet connection.")),
    };
    let new = app.updater().map_err(fail)?.check().await.map_err(fail)?;
    let v = new.as_ref().map_or(Value::Null, |u| json!({"version": u.version, "current": u.current_version, "notes": u.body}));
    *found.0.lock().unwrap() = new;
    Ok(v)
}

/// 받아서 설치하고 다시 켠다. 받은 정도(0~100, 모르면 -1)는 화면에 알린다.
#[tauri::command]
pub async fn install_update(app: AppHandle, core: State<'_, Arc<Core>>, found: State<'_, Found>) -> Result<(), String> {
    // 기록하는 중에 다시 켜면 그때까지 읽은 목록을 잃는다.
    if core.api("state", &Value::Null)?["job"]["running"] == true {
        return Err(tl!("기록하는 중이에요. 기록이 끝난 뒤에 설치해 주세요.", "A scan is running. Install after it finishes."));
    }
    let Some(new) = found.0.lock().unwrap().clone() else { return Ok(()) };
    let (mut got, mut last) = (0, -2);
    let progress = |n: usize, all: Option<u64>| {
        got += n as u64;
        let now = all.filter(|a| *a > 0).map_or(-1, |a| (got * 100 / a).min(100) as i64);
        if now != last {
            last = now;
            let _ = app.emit("update", now);
        }
    };
    new.download_and_install(progress, || {})
        .await
        .map_err(|e| format!("{} ({e})", tl!("새 버전을 설치하지 못했어요. 잠시 뒤에 다시 해 주세요.", "Couldn’t install the update. Try again later.")))?;
    app.restart()
}
