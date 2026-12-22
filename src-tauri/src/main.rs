#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod bangumi;
mod library;
mod monitor;
mod store;
mod vndb;
use std::sync::Mutex;
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager,
};
fn show(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}
fn main() {
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .setup(|app| {
            let root = std::env::current_exe()?.parent().unwrap().join("Data");
            app.manage(Mutex::new(
                store::Db::open(root).map_err(std::io::Error::other)?,
            ));
            let open = MenuItem::with_id(app, "open", "打开游戏库", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "退出 Gplay", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &quit])?;
            TrayIconBuilder::new()
                .tooltip("Gplay · 游戏库")
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "open" => show(app),
                    "quit" => {
                        if let Ok(mut d) = app.state::<Mutex<store::Db>>().lock() {
                            let _ = monitor::tick(&mut d);
                        }
                        app.exit(0)
                    }
                    _ => (),
                })
                .on_tray_icon_event(|t, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show(t.app_handle())
                    }
                })
                .build(app)?;
            let m = app.handle().clone();
            let b = m.clone();
            std::thread::spawn(move || monitor::watch(m));
            std::thread::spawn(move || bangumi::worker(b));
            Ok(())
        })
        .on_window_event(|w, e| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = e {
                api.prevent_close();
                let _ = w.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            library::library,
            library::pick,
            library::scan,
            library::setting,
            library::cover,
            library::action,
            library::import_game,
            library::search
        ])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        rfd::MessageDialog::new()
            .set_title("Gplay 无法启动")
            .set_description(format!("请将程序解压到可写目录，并检查系统显示组件。\n{e}"))
            .set_level(rfd::MessageLevel::Error)
            .show();
    }
}
