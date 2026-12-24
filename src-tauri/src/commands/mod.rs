use crate::command_engine::{
    CommandDefinition, CommandEngineState, CommandResult, EngineSuggestion, UiAction,
};
use crate::floating::{
    hide_floating_bar as hide_bar, resize_floating_bar_window, show_floating_bar as show_bar,
    toggle_floating_bar as toggle_bar, FloatingController, FloatingStatus,
};
use crate::settings::{
    clear_background_image_from_disk, load_background_image_from_disk, load_settings_from_disk,
    save_background_image_to_disk, save_settings_to_disk, LoadSettingsResponse, PivotSettings,
};
use serde::Serialize;
use tauri::window::{Effect, EffectsBuilder};
use tauri::{AppHandle, Emitter, Manager, WebviewWindow};

/// Static application metadata exposed to the frontend over Tauri IPC.
#[derive(Serialize)]
pub struct AppMetadata {
    pub name: &'static str,
    pub version: &'static str,
    pub phase: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowEffectResult {
    pub applied: String,
    pub supported: bool,
    pub note: String,
}

/// Returns basic application metadata for status display.
#[tauri::command]
pub fn get_app_metadata() -> AppMetadata {
    AppMetadata {
        name: "PIVOT",
        version: env!("CARGO_PKG_VERSION"),
        phase: "Phase 5 — Navigation & Launcher",
    }
}

#[tauri::command]
pub fn execute_command(
    app: AppHandle,
    window: WebviewWindow,
    input: String,
) -> CommandResult {
    let floating = app.state::<FloatingController>().status(&app);
    let result = app.state::<CommandEngineState>().process_input_for_window(
        &input,
        floating.shortcut,
        floating.registered,
        window.label(),
    );

    // Sync lightweight session history across main and floating windows (in-memory only).
    if !input.trim().is_empty() {
        let _ = app.emit(
            "pivot://command-executed",
            serde_json::json!({
                "input": input.trim(),
                "status": result.status,
                "source": window.label(),
            }),
        );
    }

    // If a main-window UI action was triggered from the floating widget, route it cleanly.
    route_ui_action_if_needed(&app, &window, &result);
    result
}

fn route_ui_action_if_needed(app: &AppHandle, window: &WebviewWindow, result: &CommandResult) {
    if window.label() != "floating" {
        return;
    }

    let mut actions = Vec::new();
    if let Some(action) = &result.ui_action {
        actions.push(action);
    }
    for seg in &result.segments {
        if let Some(action) = &seg.ui_action {
            actions.push(action);
        }
    }

    let mut focused_main = false;
    for action in actions {
        let needs_main = matches!(
            action,
            UiAction::ClearTerminal | UiAction::OpenSettings | UiAction::ShowHistory { .. }
        );
        if needs_main {
            let _ = app.emit_to("main", "pivot://ui-action", action);
            if !focused_main {
                if let Some(main_win) = app.get_webview_window("main") {
                    let _ = main_win.unminimize();
                    let _ = main_win.show();
                    let _ = main_win.set_focus();
                }
                focused_main = true;
            }
        }
    }
}

#[tauri::command]
pub fn confirm_pending_command(
    app: AppHandle,
    window: WebviewWindow,
    token: String,
) -> CommandResult {
    let floating = app.state::<FloatingController>().status(&app);
    let result = app.state::<CommandEngineState>().confirm_command_for_window(
        &token,
        floating.shortcut,
        floating.registered,
        window.label(),
    );
    route_ui_action_if_needed(&app, &window, &result);
    result
}

#[tauri::command]
pub fn cancel_pending_command(
    app: AppHandle,
    window: WebviewWindow,
    token: String,
) -> CommandResult {
    app.state::<CommandEngineState>()
        .cancel_confirmation_for_window(&token, window.label())
}

#[tauri::command]
pub fn get_command_suggestions(
    app: AppHandle,
    query: String,
    limit: Option<usize>,
) -> Vec<EngineSuggestion> {
    let capped = limit.unwrap_or(5).clamp(1, 20);
    app.state::<CommandEngineState>()
        .get_suggestions(&query, capped)
}

#[tauri::command]
pub fn list_registered_commands(app: AppHandle) -> Vec<CommandDefinition> {
    app.state::<CommandEngineState>().list_commands()
}

#[tauri::command]
pub fn load_settings(app: AppHandle) -> LoadSettingsResponse {
    load_settings_from_disk(&app)
}

#[tauri::command]
pub fn save_settings(app: AppHandle, settings: PivotSettings) -> Result<PivotSettings, String> {
    let saved = save_settings_to_disk(&app, settings)?;
    let _ = app.emit("pivot://settings-updated", &saved);
    Ok(saved)
}

#[tauri::command]
pub fn reset_settings(app: AppHandle) -> Result<PivotSettings, String> {
    let _ = clear_background_image_from_disk(&app);
    let defaults = save_settings_to_disk(&app, PivotSettings::default())?;
    let _ = app.emit("pivot://settings-updated", &defaults);
    Ok(defaults)
}

#[tauri::command]
pub fn save_background_image(app: AppHandle, data_url: String) -> Result<(), String> {
    save_background_image_to_disk(&app, &data_url)
}

#[tauri::command]
pub fn load_background_image(app: AppHandle) -> Result<Option<String>, String> {
    load_background_image_from_disk(&app)
}

#[tauri::command]
pub fn clear_background_image(app: AppHandle) -> Result<(), String> {
    clear_background_image_from_disk(&app)
}

#[tauri::command]
pub fn get_floating_status(app: AppHandle) -> FloatingStatus {
    app.state::<FloatingController>().status(&app)
}

#[tauri::command]
pub fn show_floating_bar(app: AppHandle) {
    show_bar(&app);
}

#[tauri::command]
pub fn hide_floating_bar(app: AppHandle) {
    hide_bar(&app);
}

#[tauri::command]
pub fn toggle_floating_bar(app: AppHandle) {
    toggle_bar(&app);
}

#[tauri::command]
pub fn resize_floating_bar(app: AppHandle, height: f64) {
    resize_floating_bar_window(&app, height);
}

/// Applies real Windows DWM / window-vibrancy backdrop effects via Tauri 2.
pub fn apply_effect_to_window(window: &WebviewWindow, effect: &str) -> WindowEffectResult {
    // Always clear any previously applied effect first so transitions stay clean.
    let _ = window.set_effects(None);

    let (chosen, label, note) = match effect {
        "mica-dark" => (
            Some(Effect::MicaDark),
            "mica-dark",
            "Windows 11 native Mica Dark backdrop applied. Lower Surface Opacity to reveal it.",
        ),
        "acrylic" => (
            Some(Effect::Acrylic),
            "acrylic",
            "Windows Acrylic blur applied. Lower Surface Opacity to reveal desktop blur.",
        ),
        "blur" => (
            Some(Effect::Blur),
            "blur",
            "Windows DWM blur applied. Lower Surface Opacity to reveal it.",
        ),
        _ => (
            None,
            "none",
            "Native backdrop effect disabled (standard surface rendering).",
        ),
    };

    if let Some(target_effect) = chosen {
        let config = EffectsBuilder::new().effect(target_effect).build();
        if let Err(err) = window.set_effects(config) {
            return WindowEffectResult {
                applied: "none".into(),
                supported: false,
                note: format!("Backdrop effect could not be applied on this system: {err}"),
            };
        }
    }

    WindowEffectResult {
        applied: label.into(),
        supported: true,
        note: note.into(),
    }
}

#[tauri::command]
pub fn apply_window_effects(window: WebviewWindow, effect: String) -> WindowEffectResult {
    apply_effect_to_window(&window, &effect)
}
