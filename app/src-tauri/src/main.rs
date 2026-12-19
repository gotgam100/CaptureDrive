#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod menu;
mod update;

use capturedrive_lib::Core;
use serde_json::Value;
use std::sync::Arc;
use tauri::{http::Response, Manager, State};
use tauri_plugin_dialog::DialogExt;

#[tauri::command]
async fn api(core: State<'_, Arc<Core>>, cmd: String, args: Value) -> Result<Value, String> {
    let core = core.inner().clone();
    tauri::async_runtime::spawn_blocking(move || core.api(&cmd, &args)).await.map_err(|e| e.to_string())?
}

/// 내보낸 파일을 둘 폴더. 고르지 않고 닫으면 없다.
#[tauri::command]
async fn pick_folder(app: tauri::AppHandle) -> Option<String> {
    let pick = move || app.dialog().file().set_title(capturedrive_lib::tl!("저장할 곳 고르기", "Choose where to save")).blocking_pick_folder();
    let dir = tauri::async_runtime::spawn_blocking(pick).await.ok()??;
    Some(dir.into_path().ok()?.to_string_lossy().into())
}

fn main() {
    menu::load_lang();
    menu::trim_system_items();
    let data = dirs::data_dir().expect("no data folder");
    let core = Core::new(data.join("CaptureDrive"), Some(data.join("외장하드목록"))).expect("cannot open catalog");
    core.watch();
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(core)
        .manage(menu::Items::default())
        .manage(update::Found::default())
        .menu(menu::build)
        .on_menu_event(menu::pressed)
        .invoke_handler(tauri::generate_handler![api, pick_folder, menu::menu_state, menu::set_lang, menu::more_apps, update::check_update, update::install_update])
        .register_asynchronous_uri_scheme_protocol("preview", |ctx, req, done| {
            let core = ctx.app_handle().state::<Arc<Core>>().inner().clone();
            tauri::async_runtime::spawn_blocking(move || {
                let jpeg = core.image(req.uri().path());
                let code = if jpeg.is_some() { 200 } else { 404 };
                done.respond(Response::builder().status(code).header("Content-Type", "image/jpeg").body(jpeg.unwrap_or_default()).unwrap());
            });
        })
        .run(tauri::generate_context!())
        .expect("cannot start");
}
