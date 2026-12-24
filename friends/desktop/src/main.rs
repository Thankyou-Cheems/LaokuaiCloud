#![windows_subsystem = "windows"]
mod audio;
mod control;
mod engine;
mod native;
mod network;
mod platform;
#[cfg(test)]
#[allow(dead_code)]
#[path = "../../et/room.rs"]
mod room_budget;
mod session;
#[cfg(test)]
mod tests;
mod update;
mod worker;
use engine::Control;
use serde_json::{json, Value};
use std::{sync::Mutex, thread, time::Duration};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    Manager, State,
};

#[tauri::command]
fn snapshot(core: State<'_, Control>) -> Value {
    let mut state = core.view.lock().unwrap().clone();
    if core.smoke {
        state["smoke"] = json!(true);
    }
    state
}
#[tauri::command]
fn action(core: State<'_, Control>, op: String, value: Value) -> Result<(), String> {
    if op == "quit" || value.to_string().len() > 8192 {
        return Err("无效操作".into());
    }
    core.tx
        .try_send((op, value))
        .map_err(|_| "客户端正忙，请重试。".into())
}
#[tauri::command]
fn rendered(app: tauri::AppHandle, core: State<'_, Control>) {
    if core.smoke && core.view.lock().unwrap()["cfg"]["master"] == 83 {
        let _ = std::fs::write("smoke-ok.txt", "Ready");
        app.exit(0);
    }
}
fn show(app: &tauri::AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.unminimize();
        let _ = w.show();
        let _ = w.set_focus();
    }
}
fn main() {
    if let Some(result) = native::dispatch() {
        std::process::exit(result);
    }
    let smoke = std::env::args().nth(1).as_deref() == Some("--smoke");
    let mut builder = tauri::Builder::default();
    if !smoke {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)));
    }
    let app = builder
        .invoke_handler(tauri::generate_handler![
            snapshot,
            action,
            rendered,
            update::update_status
        ])
        .setup(move |app| {
            let (core, handle) = Control::start(smoke);
            let updates = update::Updates::default();
            updates.start(&core, false);
            app.manage(updates);
            app.manage(core.clone());
            app.manage(Mutex::new(Some(handle)));
            let menu = Menu::new(app)?;
            let mut items = Vec::new();
            for (key, title) in [
                ("open", "打开唠蒯"),
                ("copy", "复制游戏 IP"),
                ("dns", "复制 MagicDNS 地址"),
                ("mic", "切换麦克风"),
                ("deaf", "切换收听"),
                ("r1", "开黑大厅"),
                ("r2", "二号小队"),
                ("r3", "三号小队"),
                ("r0", "退出语音房"),
                ("tray", "关闭窗口时收进托盘"),
                ("reload", "重新加载界面，保留联机"),
                ("exit", "退出唠蒯并断开联机"),
            ] {
                let item = MenuItem::with_id(app, key, title, true, None::<&str>)?;
                menu.append(&item)?;
                items.push(item);
            }
            let tray = TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("唠蒯 · 好友联机")
                .menu(&menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| {
                    let core = app.state::<Control>();
                    match event.id().as_ref() {
                        "exit" => app.exit(0),
                        "open" => show(app),
                        "reload" => {
                            core.action("cancel", Value::Null);
                            core.action("edit", json!(false));
                            if let Some(w) = app.get_webview_window("main") {
                                let _ = w.reload();
                            }
                            show(app);
                        }
                        "copy" => core.action("copy", json!({})),
                        "dns" => core.action("copy", json!({"dns":true})),
                        "tray" => {
                            let on = core.view.lock().unwrap()["cfg"]["tray"] == true;
                            core.action("config", json!({"tray":!on}));
                        }
                        k @ ("mic" | "deaf") => core.action(k, Value::Null),
                        k @ ("r0" | "r1" | "r2" | "r3") => {
                            core.action("join", json!(k.as_bytes()[1] - 48))
                        }
                        _ => (),
                    }
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show(tray.app_handle())
                    }
                })
                .build(app)?;
            let main = app.get_webview_window("main").unwrap();
            if smoke {
                let _ = main.hide();
            }
            thread::spawn(move || {
                let mut prior = None;
                loop {
                    thread::sleep(Duration::from_millis(350));
                    let state = {
                        let s = core.view.lock().unwrap();
                        (
                            s["status"] == "online",
                            s["room"].as_u64().unwrap_or(0),
                            s["muted"] == true,
                            s["deaf"] == true,
                            s["cfg"]["tray"] != false,
                            s["cfg"]["magic"] == true,
                        )
                    };
                    if prior == Some(state) {
                        continue;
                    }
                    prior = Some(state);
                    let (on, r, m, d, t, dns) = state;
                    let voice = if r == 0 {
                        "未入房"
                    } else if d {
                        "关闭收听"
                    } else if m {
                        "已静音"
                    } else {
                        "已开麦"
                    };
                    let _ = tray.set_tooltip(Some(format!(
                        "唠蒯 · {} · {}",
                        if on { "已联机" } else { "未联机" },
                        voice
                    )));
                    for (i, item) in items.iter().enumerate() {
                        let _ = item.set_enabled(match i {
                            1 | 5..=7 => on,
                            2 => on && dns,
                            3 => r > 0 && !d,
                            4 | 8 => r > 0,
                            _ => true,
                        });
                    }
                    let _ = items[3].set_text(if m {
                        "开启麦克风"
                    } else {
                        "麦克风静音"
                    });
                    let _ = items[4].set_text(if d { "恢复收听" } else { "关闭收听" });
                    let _ = items[9].set_text(if t {
                        "✓ 关闭窗口时收进托盘"
                    } else {
                        "关闭窗口时收进托盘"
                    });
                }
            });
            Ok(())
        })
        .on_window_event(|w, e| match e {
            tauri::WindowEvent::CloseRequested { api, .. } => {
                if w.state::<Control>().view.lock().unwrap()["cfg"]["tray"] != false {
                    api.prevent_close();
                    let _ = w.hide();
                }
            }
            tauri::WindowEvent::Resized(_) if w.is_minimized().unwrap_or(false) => {
                let _ = w.hide();
            }
            _ => (),
        })
        .build(tauri::generate_context!())
        .expect("desktop initialization");
    app.run(|app, e| {
        if let tauri::RunEvent::Exit = e {
            let core = app.state::<Control>();
            let _ = core.tx.send(("quit".to_string(), Value::Null));
            if let Some(handle) = app
                .state::<Mutex<Option<thread::JoinHandle<()>>>>()
                .lock()
                .unwrap()
                .take()
            {
                let _ = handle.join();
            }
            app.state::<update::Updates>().finish();
        }
    });
}
