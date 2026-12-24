mod command_engine;
mod commands;
mod floating;
mod settings;

use command_engine::CommandEngineState;
use floating::{FloatingController, FLOATING_LABEL};
use tauri::{Manager, WindowEvent};
use tauri_plugin_global_shortcut::GlobalShortcutExt;

/// Builds and runs the Tauri 2 desktop application for PIVOT Phase 5.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .manage(FloatingController::default())
        .manage(CommandEngineState::default())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .setup(|app| {
            let loaded = settings::load_settings_from_disk(app.handle());
            if let Some(window) = app.get_webview_window("main") {
                if loaded.settings.window.effect != "none" {
                    commands::apply_effect_to_window(&window, &loaded.settings.window.effect);
                }
            }
            floating::register_shortcut(app.handle(), &loaded.settings.shortcut.floating_bar);
            Ok(())
        })
        .on_window_event(|window, event| match window.label() {
            FLOATING_LABEL => match event {
                WindowEvent::Focused(false) => {
                    let controller = window.state::<FloatingController>();
                    if controller.should_hide_on_blur() {
                        let _ = window.hide();
                    }
                }
                WindowEvent::CloseRequested { api, .. } => {
                    // Keep the single reusable floating window alive while main is open.
                    if window.app_handle().get_webview_window("main").is_some() {
                        api.prevent_close();
                        let _ = window.hide();
                    }
                }
                _ => {}
            },
            "main" => {
                if let WindowEvent::CloseRequested { .. } = event {
                    let app = window.app_handle();
                    let _ = app.global_shortcut().unregister_all();
                    if let Some(floating_win) = app.get_webview_window(FLOATING_LABEL) {
                        let _ = floating_win.destroy();
                    }
                }
            }
            _ => {}
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_app_metadata,
            commands::execute_command,
            commands::confirm_pending_command,
            commands::cancel_pending_command,
            commands::get_command_suggestions,
            commands::list_registered_commands,
            commands::load_settings,
            commands::save_settings,
            commands::reset_settings,
            commands::apply_window_effects,
            commands::save_background_image,
            commands::load_background_image,
            commands::clear_background_image,
            commands::get_floating_status,
            commands::show_floating_bar,
            commands::hide_floating_bar,
            commands::toggle_floating_bar,
            commands::resize_floating_bar,
        ])
        .run(tauri::generate_context!())
        .expect("error while running PIVOT application");
}
