#![windows_subsystem = "windows"]

use garona_core::{Database, Filter, Placement, data_dir};
use serde::Deserialize;
use serde_json::{Value, json};
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, Manager, menu::MenuBuilder, tray::TrayIconBuilder};
use tauri_plugin_window_state::StateFlags;
use uuid::Uuid;

type Store = Mutex<Database>;

#[tauri::command]
fn snapshot(store: tauri::State<Store>) -> Result<Value, String> {
    let state = store
        .lock()
        .map_err(|e| e.to_string())?
        .read()
        .map_err(|e| e.to_string())?;
    let now = chrono::Local::now();
    let mut lists = json!({});
    for name in [
        "today",
        "all",
        "upcoming",
        "overdue",
        "waiting",
        "ungrouped",
        "completed",
        "cancelled",
    ] {
        let f = Filter {
            view: Some(name.into()),
            ..Default::default()
        };
        let mut ids = Vec::new();
        for todo in state.todos() {
            if f.matches(todo, &now).map_err(|e| e.to_string())? {
                ids.push(todo.id)
            }
        }
        lists[name] = json!(ids);
    }
    Ok(json!({"todos":state.todos(),"groups":state.groups(),"tags":state.tags(),"lists":lists}))
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
enum Edit {
    Save {
        target: Option<(Uuid, u64)>,
        patch: Value,
        #[serde(default)]
        confirm: bool,
    },
    Delete {
        target: (Uuid, u64),
        cascade: bool,
    },
    Move {
        target: (Uuid, u64),
        before: Option<Uuid>,
    },
    Group {
        target: Option<(Uuid, u64)>,
        name: Option<String>,
        before: Option<Uuid>,
    },
    RemoveGroup {
        target: (Uuid, u64),
    },
    Tag {
        old: String,
        new: Option<String>,
    },
}
#[tauri::command]
fn edit(app: AppHandle, store: tauri::State<Store>, action: Edit) -> Result<(), String> {
    store
        .lock()
        .map_err(|e| e.to_string())?
        .write(|s| {
            match action {
                Edit::Save {
                    target,
                    patch,
                    confirm,
                } => {
                    s.save(target, patch, Placement::Keep, confirm)?;
                }
                Edit::Delete {
                    target: (id, r),
                    cascade,
                } => s.delete(id, r, cascade)?,
                Edit::Move { target, before } => {
                    s.save(
                        Some(target),
                        json!({}),
                        before.map_or(Placement::End, Placement::Before),
                        false,
                    )?;
                }
                Edit::Group {
                    target,
                    name,
                    before,
                } => {
                    s.group(target, name.as_deref(), before)?;
                }
                Edit::RemoveGroup { target: (id, r) } => s.delete_group(id, r)?,
                Edit::Tag { old, new } => s.tag(Some(&old), new.as_deref())?,
            }
            Ok(())
        })
        .map_err(|e| e.to_string())?;
    let _ = app.emit("changed", ());
    Ok(())
}

fn show(app: &AppHandle, label: &str) {
    if let Some(w) = app.get_webview_window(label) {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

#[tauri::command]
fn open_main(app: AppHandle, id: Option<Uuid>) {
    show(&app, "main");
    if let Some(id) = id {
        let _ = app.emit_to("main", "select-todo", id);
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            show(app, "main")
        }))
        .plugin(
            tauri_plugin_window_state::Builder::new()
                .with_state_flags(StateFlags::POSITION | StateFlags::SIZE | StateFlags::MAXIMIZED)
                .build(),
        )
        .invoke_handler(tauri::generate_handler![snapshot, edit, open_main])
        .setup(|app| {
            let db = Database::open(&data_dir()?)?;
            let mut version = db.data_version()?;
            app.manage(Mutex::new(db));
            let handle = app.handle().clone();
            std::thread::spawn(move || {
                loop {
                    std::thread::sleep(std::time::Duration::from_secs(2));
                    let store = handle.state::<Store>();
                    if let Ok(db) = store.lock()
                        && let Ok(v) = db.data_version()
                        && v != version
                    {
                        version = v;
                        let _ = handle.emit("changed", ());
                    }
                }
            });
            let menu = MenuBuilder::new(app)
                .text("main", "打开 Garona")
                .text("widget", "显示或隐藏小窗口")
                .separator()
                .text("quit", "退出")
                .build()?;
            TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("Garona")
                .menu(&menu)
                .on_menu_event(|app, e| match e.id.as_ref() {
                    "main" => show(app, "main"),
                    "widget" => {
                        if let Some(w) = app.get_webview_window("widget") {
                            if w.is_visible().unwrap_or(false) {
                                let _ = w.hide();
                            } else {
                                show(app, "widget")
                            }
                        }
                    }
                    "quit" => app.exit(0),
                    _ => (),
                })
                .build(app)?;
            Ok(())
        })
        .on_window_event(|w, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = w.hide();
            }
        })
        .run(tauri::generate_context!())
        .expect("无法启动 Garona");
}
