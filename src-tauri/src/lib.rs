//! Muncher — Tauri 2 app shell. The backend modules (model/scan/launch/banner/
//! store/replay/hotkeys/audio) are reused from the egui prototype; this file
//! only wires state, windows, hotkeys and the command surface.

// Backend modules reused from the egui prototype: pub so their pub fns stay
// reachable (no dead-code warnings) and testable from the lib crate.
pub mod audio;
pub mod banner;
pub mod commands;
pub mod hotkeys;
pub mod launch;
pub mod model;
pub mod replay;
pub mod scan;
pub mod store;

use std::sync::atomic::Ordering;
use tauri::{Emitter, Manager, WindowEvent};

pub fn run() {
    // Global Ctrl+Shift+M: the hotkey manager + message pump must be created
    // on the main thread before the event loop starts (tauri's loop pumps the
    // queue from here on). The receiver is parked in hotkeys::TOGGLE_RX and
    // fetched in setup().
    hotkeys::init_global_toggle();

    tauri::Builder::default()
        // MUST be the first plugin: a second launch just focuses the existing
        // window (port of the Electron single-instance lock).
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(win) = app.get_webview_window("main") {
                let _ = win.unminimize();
                let _ = win.show();
                let _ = win.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .manage(commands::AppState::new())
        .invoke_handler(tauri::generate_handler![
            commands::get_library,
            commands::save_library,
            commands::get_app_version,
            commands::pick_folder,
            commands::pick_exe,
            commands::pick_image,
            commands::fetch_image_data,
            commands::fetch_game_banner,
            commands::fetch_game_header,
            commands::set_games_folder,
            commands::scan_library,
            commands::check_paths,
            commands::launch_game,
            commands::delete_game_folder,
            commands::open_folder,
            commands::open_path,
            commands::folder_sizes,
            commands::export_library,
            commands::import_library,
            commands::check_updates,
            commands::open_releases_page,
            commands::replay_status,
            commands::start_replay,
            commands::stop_replay,
            commands::save_clip_now,
            commands::get_clips,
            commands::delete_clip,
            commands::play_clip,
            commands::open_clips_folder,
            commands::default_clips_dir,
            commands::set_clip_hotkey,
            commands::clip_key_choices,
            commands::clip_thumbnail,
            commands::overlay_hide,
            commands::force_quit,
        ])
        .setup(|app| {
            commands::setup(app.handle().clone());
            Ok(())
        })
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } if window.label() == "main" => {
                let app = window.app_handle();
                let state = app.state::<commands::AppState>();
                let active = !commands::guard(&state.running).is_empty();
                if active && !state.force_quit.load(Ordering::Relaxed) {
                    // A game session is in progress — let the frontend confirm.
                    api.prevent_close();
                    let _ = app.emit("quit-guard", serde_json::json!({}));
                } else {
                    // exit-on-all-closed can't fire while the hidden overlay
                    // window lives, so flush state and exit explicitly.
                    commands::shutdown(app);
                    app.exit(0);
                }
            }
            _ => {}
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
