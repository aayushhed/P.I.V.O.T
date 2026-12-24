use serde::Serialize;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, LogicalSize, Manager, PhysicalPosition, WebviewWindow};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

pub const FLOATING_LABEL: &str = "floating";
pub const FLOATING_WIDTH: f64 = 500.0;
pub const FLOATING_MIN_HEIGHT: f64 = 145.0;
pub const FLOATING_MAX_HEIGHT: f64 = 410.0;
const BLUR_GRACE_MS: u64 = 280;
const TOP_MARGIN_RATIO: f64 = 0.08;
const MIN_TOP_MARGIN_PX: i32 = 24;
const EDGE_PADDING_LOGICAL: f64 = 24.0;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FloatingStatus {
    pub shortcut: String,
    pub registered: bool,
    pub visible: bool,
    pub note: String,
}

pub struct FloatingController {
    shortcut: Mutex<String>,
    registered: Mutex<bool>,
    note: Mutex<String>,
    last_shown_at: Mutex<Option<Instant>>,
}

impl Default for FloatingController {
    fn default() -> Self {
        Self {
            shortcut: Mutex::new("Ctrl+Shift+Space".into()),
            registered: Mutex::new(false),
            note: Mutex::new("Shortcut not yet registered.".into()),
            last_shown_at: Mutex::new(None),
        }
    }
}

impl FloatingController {
    pub fn record_shown(&self) {
        if let Ok(mut guard) = self.last_shown_at.lock() {
            *guard = Some(Instant::now());
        }
    }

    pub fn should_hide_on_blur(&self) -> bool {
        if let Ok(guard) = self.last_shown_at.lock() {
            if let Some(shown) = *guard {
                return shown.elapsed() >= Duration::from_millis(BLUR_GRACE_MS);
            }
        }
        true
    }

    pub fn set_registration(&self, shortcut: String, registered: bool, note: String) {
        if let Ok(mut s) = self.shortcut.lock() {
            *s = shortcut;
        }
        if let Ok(mut r) = self.registered.lock() {
            *r = registered;
        }
        if let Ok(mut n) = self.note.lock() {
            *n = note;
        }
    }

    pub fn status(&self, app: &AppHandle) -> FloatingStatus {
        let shortcut = self
            .shortcut
            .lock()
            .map(|s| s.clone())
            .unwrap_or_else(|_| "Ctrl+Shift+Space".into());
        let registered = self.registered.lock().map(|r| *r).unwrap_or(false);
        let note = self
            .note
            .lock()
            .map(|n| n.clone())
            .unwrap_or_default();
        let visible = app
            .get_webview_window(FLOATING_LABEL)
            .and_then(|w| w.is_visible().ok())
            .unwrap_or(false);

        FloatingStatus {
            shortcut,
            registered,
            visible,
            note,
        }
    }
}

/// Registers the configured global shortcut once, preventing duplicates and
/// failing gracefully if another application owns the hotkey.
pub fn register_shortcut(app: &AppHandle, shortcut_str: &str) -> FloatingStatus {
    let controller = app.state::<FloatingController>();
    let target = if shortcut_str.trim().is_empty() {
        "Ctrl+Shift+Space"
    } else {
        shortcut_str.trim()
    };

    let gs = app.global_shortcut();

    // Prevent duplicate registrations for the same active shortcut.
    if gs.is_registered(target) {
        controller.set_registration(
            target.into(),
            true,
            format!("Global shortcut {target} is active."),
        );
        return controller.status(app);
    }

    // Clear any previously registered PIVOT shortcut before registering a new one.
    let _ = gs.unregister_all();

    match gs.on_shortcut(target, |app_handle, _shortcut, event| {
        if event.state == ShortcutState::Pressed {
            toggle_floating_bar(app_handle);
        }
    }) {
        Ok(()) => {
            controller.set_registration(
                target.into(),
                true,
                format!("Global shortcut {target} registered."),
            );
        }
        Err(err) => {
            controller.set_registration(
                target.into(),
                false,
                format!(
                    "Could not register global shortcut \"{target}\" ({err}). It may already be in use by another app."
                ),
            );
        }
    }

    controller.status(app)
}

fn effective_width(window: &WebviewWindow) -> f64 {
    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten());
    if let Some(mon) = monitor {
        let logical_w = mon.size().width as f64 / mon.scale_factor();
        return FLOATING_WIDTH.min((logical_w - EDGE_PADDING_LOGICAL).max(300.0));
    }
    FLOATING_WIDTH
}

fn effective_max_height(window: &WebviewWindow) -> f64 {
    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten());
    if let Some(mon) = monitor {
        let logical_h = mon.size().height as f64 / mon.scale_factor();
        return FLOATING_MAX_HEIGHT.min((logical_h * 0.7).max(FLOATING_MIN_HEIGHT));
    }
    FLOATING_MAX_HEIGHT
}

pub fn position_upper_center(window: &WebviewWindow) {
    let monitor = window
        .current_monitor()
        .ok()
        .flatten()
        .or_else(|| window.primary_monitor().ok().flatten());

    if let Some(mon) = monitor {
        let scale = mon.scale_factor();
        let mon_pos = mon.position();
        let mon_size = mon.size();
        let target_w = effective_width(window);
        let win_w = (target_w * scale).round() as i32;
        let x = mon_pos.x + ((mon_size.width as i32 - win_w) / 2).max(0);
        let top_offset = ((mon_size.height as f64 * TOP_MARGIN_RATIO).round() as i32)
            .max((MIN_TOP_MARGIN_PX as f64 * scale).round() as i32);
        let y = mon_pos.y + top_offset;
        let _ = window.set_position(PhysicalPosition::new(x, y));
    }
}

pub fn show_floating_bar(app: &AppHandle) {
    let Some(window) = app.get_webview_window(FLOATING_LABEL) else {
        return;
    };

    let controller = app.state::<FloatingController>();
    controller.record_shown();

    position_upper_center(&window);
    let _ = window.set_always_on_top(true);
    let _ = window.unminimize();
    let _ = window.show();
    let _ = window.set_focus();
    let _ = window.emit("pivot://floating-shown", ());
}

pub fn hide_floating_bar(app: &AppHandle) {
    if let Some(window) = app.get_webview_window(FLOATING_LABEL) {
        let _ = window.hide();
    }
}

pub fn toggle_floating_bar(app: &AppHandle) {
    let Some(window) = app.get_webview_window(FLOATING_LABEL) else {
        return;
    };

    let is_visible = window.is_visible().unwrap_or(false);
    if is_visible {
        hide_floating_bar(app);
    } else {
        show_floating_bar(app);
    }
}

pub fn resize_floating_bar_window(app: &AppHandle, height: f64) {
    if let Some(window) = app.get_webview_window(FLOATING_LABEL) {
        let width = effective_width(&window);
        let max_h = effective_max_height(&window);
        let clamped = if height.is_finite() {
            height.clamp(FLOATING_MIN_HEIGHT, max_h)
        } else {
            FLOATING_MIN_HEIGHT
        };
        let _ = window.set_size(LogicalSize::new(width, clamped));
    }
}
