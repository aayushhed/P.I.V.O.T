use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;
use tauri::{AppHandle, Manager};

const SETTINGS_FILE: &str = "settings.json";
const SETTINGS_TMP_FILE: &str = "settings.json.tmp";
const BACKGROUND_IMAGE_FILE: &str = "background.dataurl";
const MAX_BACKGROUND_DATA_URL_LEN: usize = 5_500_000; // ~4 MB binary image

const VALID_THEMES: &[&str] = &["normal", "dark"];
const VALID_BG_MODES: &[&str] = &["solid", "gradient", "image"];
const VALID_EFFECTS: &[&str] = &["none", "mica-dark", "acrylic", "blur"];
const VALID_ANIM_LEVELS: &[&str] = &["none", "subtle", "standard"];
const VALID_GREETING_STYLES: &[&str] = &["default", "minimal", "friendly", "formal"];
const VALID_FONT_WEIGHTS: &[u16] = &[400, 500, 600, 700];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct BackgroundSettings {
    pub mode: String,
    pub solid_color: String,
    pub gradient_start: String,
    pub gradient_end: String,
    pub gradient_angle: u16,
    pub intensity: u8,
    pub animated: bool,
    pub has_custom_image: bool,
}

impl Default for BackgroundSettings {
    fn default() -> Self {
        Self {
            mode: "solid".into(),
            solid_color: "#f0e8c5".into(),
            gradient_start: "#f0e8c5".into(),
            gradient_end: "#e6ddb7".into(),
            gradient_angle: 180,
            intensity: 100,
            animated: false,
            has_custom_image: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct TypographySettings {
    pub ui_font: String,
    pub terminal_font: String,
    pub greeting_font: String,
    pub font_size: u8,
    pub font_weight: u16,
}

impl Default for TypographySettings {
    fn default() -> Self {
        Self {
            ui_font: "\"Cascadia Mono\", \"Consolas\", \"Courier New\", monospace".into(),
            terminal_font: "\"Cascadia Mono\", \"Consolas\", \"Courier New\", monospace".into(),
            greeting_font: "\"Bahnschrift\", \"Segoe UI Variable\", \"Segoe UI\", sans-serif".into(),
            font_size: 13,
            font_weight: 400,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct WindowSettings {
    pub effect: String,
    pub surface_opacity: u8,
    pub rounded_corners: bool,
    pub neon_border: bool,
    pub window_shadow: bool,
}

impl Default for WindowSettings {
    fn default() -> Self {
        Self {
            effect: "none".into(),
            surface_opacity: 100,
            rounded_corners: false,
            neon_border: false,
            window_shadow: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AnimationSettings {
    pub enabled: bool,
    pub level: String,
}

impl Default for AnimationSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            level: "subtle".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct GreetingSettings {
    pub display_name: String,
    pub time_based: bool,
    pub alternative_enabled: bool,
    pub alternative_frequency: u8,
    pub style: String,
}

impl Default for GreetingSettings {
    fn default() -> Self {
        Self {
            display_name: "Aayushhed".into(),
            time_based: true,
            alternative_enabled: true,
            alternative_frequency: 28,
            style: "default".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ShortcutSettings {
    pub floating_bar: String,
}

impl Default for ShortcutSettings {
    fn default() -> Self {
        Self {
            floating_bar: "Ctrl+Shift+Space".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct PivotSettings {
    pub theme: String,
    pub background: BackgroundSettings,
    pub typography: TypographySettings,
    pub window: WindowSettings,
    pub animations: AnimationSettings,
    pub greetings: GreetingSettings,
    pub shortcut: ShortcutSettings,
}

impl Default for PivotSettings {
    fn default() -> Self {
        Self {
            theme: "normal".into(),
            background: BackgroundSettings::default(),
            typography: TypographySettings::default(),
            window: WindowSettings::default(),
            animations: AnimationSettings::default(),
            greetings: GreetingSettings::default(),
            shortcut: ShortcutSettings::default(),
        }
    }
}

impl PivotSettings {
    /// Clamps numeric fields and normalizes enumerated strings so corrupted or
    /// hand-edited JSON cannot put the UI into an invalid state.
    pub fn sanitized(mut self) -> Self {
        let lower_theme = self.theme.trim().to_lowercase();
        if matches!(
            lower_theme.as_str(),
            "midnight" | "cyberpunk" | "aurora" | "minimal" | "ice"
        ) {
            self.theme = "dark".into();
        } else if !VALID_THEMES.contains(&lower_theme.as_str()) {
            self.theme = "normal".into();
        } else {
            self.theme = lower_theme;
        }
        if !VALID_BG_MODES.contains(&self.background.mode.as_str()) {
            self.background.mode = "solid".into();
        }
        self.background.solid_color = sanitize_hex(&self.background.solid_color, "#f0e8c5");
        self.background.gradient_start = sanitize_hex(&self.background.gradient_start, "#f0e8c5");
        self.background.gradient_end = sanitize_hex(&self.background.gradient_end, "#e6ddb7");
        self.background.gradient_angle = self.background.gradient_angle % 360;
        self.background.intensity = self.background.intensity.min(100);

        self.typography.font_size = self.typography.font_size.clamp(12, 18);
        if !VALID_FONT_WEIGHTS.contains(&self.typography.font_weight) {
            self.typography.font_weight = 400;
        }
        if self.typography.ui_font.trim().is_empty() {
            self.typography.ui_font = TypographySettings::default().ui_font;
        }
        if self.typography.terminal_font.trim().is_empty() {
            self.typography.terminal_font = TypographySettings::default().terminal_font;
        }
        if self.typography.greeting_font.trim().is_empty() {
            self.typography.greeting_font = TypographySettings::default().greeting_font;
        }

        if !VALID_EFFECTS.contains(&self.window.effect.as_str()) {
            self.window.effect = "none".into();
        }
        self.window.surface_opacity = self.window.surface_opacity.clamp(45, 100);

        if !VALID_ANIM_LEVELS.contains(&self.animations.level.as_str()) {
            self.animations.level = "subtle".into();
        }

        let trimmed_name = self.greetings.display_name.trim();
        self.greetings.display_name = if trimmed_name.is_empty() {
            "Aayushhed".into()
        } else {
            trimmed_name.chars().take(40).collect()
        };
        self.greetings.alternative_frequency = self.greetings.alternative_frequency.min(100);
        if !VALID_GREETING_STYLES.contains(&self.greetings.style.as_str()) {
            self.greetings.style = "default".into();
        }

        let trimmed_shortcut = self.shortcut.floating_bar.trim();
        self.shortcut.floating_bar = if trimmed_shortcut.is_empty() {
            ShortcutSettings::default().floating_bar
        } else {
            trimmed_shortcut.chars().take(60).collect()
        };

        self
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LoadSettingsResponse {
    pub settings: PivotSettings,
    pub status: String,
    pub warning: Option<String>,
    pub path: String,
}

fn sanitize_hex(value: &str, fallback: &str) -> String {
    let v = value.trim();
    if v.len() == 7 && v.starts_with('#') && v[1..].chars().all(|c| c.is_ascii_hexdigit()) {
        v.to_lowercase()
    } else {
        fallback.to_string()
    }
}

fn config_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("Failed to resolve config directory: {e}"))?;
    fs::create_dir_all(&dir).map_err(|e| format!("Failed to create config directory: {e}"))?;
    Ok(dir)
}

pub fn load_settings_from_disk(app: &AppHandle) -> LoadSettingsResponse {
    let dir = match config_dir(app) {
        Ok(d) => d,
        Err(e) => {
            return LoadSettingsResponse {
                settings: PivotSettings::default(),
                status: "recovered".into(),
                warning: Some(e),
                path: String::new(),
            }
        }
    };
    let path = dir.join(SETTINGS_FILE);
    let path_str = path.to_string_lossy().to_string();

    if !path.exists() {
        return LoadSettingsResponse {
            settings: PivotSettings::default(),
            status: "default".into(),
            warning: None,
            path: path_str,
        };
    }

    match fs::read_to_string(&path) {
        Ok(raw) => match serde_json::from_str::<PivotSettings>(&raw) {
            Ok(parsed) => {
                let mut settings = parsed.sanitized();
                if settings.background.has_custom_image && !dir.join(BACKGROUND_IMAGE_FILE).exists()
                {
                    settings.background.has_custom_image = false;
                }
                LoadSettingsResponse {
                    settings,
                    status: "loaded".into(),
                    warning: None,
                    path: path_str,
                }
            }
            Err(e) => LoadSettingsResponse {
                settings: PivotSettings::default(),
                status: "recovered".into(),
                warning: Some(format!(
                    "Settings file was invalid and defaults were loaded ({e})."
                )),
                path: path_str,
            },
        },
        Err(e) => LoadSettingsResponse {
            settings: PivotSettings::default(),
            status: "recovered".into(),
            warning: Some(format!(
                "Could not read settings file; defaults were loaded ({e})."
            )),
            path: path_str,
        },
    }
}

pub fn save_settings_to_disk(
    app: &AppHandle,
    settings: PivotSettings,
) -> Result<PivotSettings, String> {
    let dir = config_dir(app)?;
    let sanitized = settings.sanitized();
    let target = dir.join(SETTINGS_FILE);
    let tmp = dir.join(SETTINGS_TMP_FILE);

    let json = serde_json::to_string_pretty(&sanitized)
        .map_err(|e| format!("Failed to serialize settings: {e}"))?;

    fs::write(&tmp, json).map_err(|e| format!("Failed to write temporary settings file: {e}"))?;
    if let Err(rename_err) = fs::rename(&tmp, &target) {
        // On Windows, fallback if an existing file prevents direct rename.
        if target.exists() {
            let _ = fs::remove_file(&target);
            fs::rename(&tmp, &target)
                .map_err(|e| format!("Failed to replace settings file: {e} ({rename_err})"))?;
        } else {
            return Err(format!("Failed to save settings file: {rename_err}"));
        }
    }

    Ok(sanitized)
}

pub fn save_background_image_to_disk(app: &AppHandle, data_url: &str) -> Result<(), String> {
    let trimmed = data_url.trim();
    let valid_prefix = trimmed.starts_with("data:image/png;base64,")
        || trimmed.starts_with("data:image/jpeg;base64,")
        || trimmed.starts_with("data:image/webp;base64,")
        || trimmed.starts_with("data:image/gif;base64,");
    if !valid_prefix {
        return Err("Unsupported image format. Use PNG, JPEG, WebP, or GIF.".into());
    }
    if trimmed.len() > MAX_BACKGROUND_DATA_URL_LEN {
        return Err("Image is too large. Please choose an image under 4 MB.".into());
    }

    let dir = config_dir(app)?;
    let target = dir.join(BACKGROUND_IMAGE_FILE);
    let tmp = dir.join("background.dataurl.tmp");
    fs::write(&tmp, trimmed).map_err(|e| format!("Failed to write background image: {e}"))?;
    if target.exists() {
        let _ = fs::remove_file(&target);
    }
    fs::rename(&tmp, &target).map_err(|e| format!("Failed to save background image: {e}"))?;
    Ok(())
}

pub fn load_background_image_from_disk(app: &AppHandle) -> Result<Option<String>, String> {
    let dir = config_dir(app)?;
    let target = dir.join(BACKGROUND_IMAGE_FILE);
    if !target.exists() {
        return Ok(None);
    }
    let data = fs::read_to_string(&target)
        .map_err(|e| format!("Failed to read background image: {e}"))?;
    if data.len() > MAX_BACKGROUND_DATA_URL_LEN {
        return Ok(None);
    }
    Ok(Some(data))
}

pub fn clear_background_image_from_disk(app: &AppHandle) -> Result<(), String> {
    let dir = config_dir(app)?;
    let target = dir.join(BACKGROUND_IMAGE_FILE);
    if target.exists() {
        fs::remove_file(&target).map_err(|e| format!("Failed to remove background image: {e}"))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partial_json_merges_with_defaults() {
        let raw = r#"{"theme":"dark","typography":{"fontSize":16}}"#;
        let parsed: PivotSettings = serde_json::from_str(raw).expect("valid partial JSON");
        let clean = parsed.sanitized();
        assert_eq!(clean.theme, "dark");
        assert_eq!(clean.typography.font_size, 16);
        assert_eq!(clean.greetings.display_name, "Aayushhed");
        assert_eq!(clean.window.effect, "none");
    }

    #[test]
    fn legacy_theme_maps_to_dark() {
        let raw = r#"{"theme":"cyberpunk"}"#;
        let parsed: PivotSettings = serde_json::from_str(raw).expect("valid legacy JSON");
        assert_eq!(parsed.sanitized().theme, "dark");
    }

    #[test]
    fn invalid_values_are_sanitized() {
        let raw = r#"{
            "theme": "unknown",
            "background": { "mode": "video", "solidColor": "nope", "gradientAngle": 450, "intensity": 200 },
            "typography": { "fontSize": 50, "fontWeight": 333, "uiFont": "  " },
            "window": { "effect": "tabbed", "surfaceOpacity": 10 },
            "animations": { "level": "wild" },
            "greetings": { "displayName": "   ", "alternativeFrequency": 250, "style": "silly" }
        }"#;
        let parsed: PivotSettings = serde_json::from_str(raw).expect("deserializes");
        let clean = parsed.sanitized();
        assert_eq!(clean.theme, "normal");
        assert_eq!(clean.background.mode, "solid");
        assert_eq!(clean.background.solid_color, "#f0e8c5");
        assert_eq!(clean.background.gradient_angle, 90);
        assert_eq!(clean.background.intensity, 100);
        assert_eq!(clean.typography.font_size, 18);
        assert_eq!(clean.typography.font_weight, 400);
        assert_eq!(clean.window.effect, "none");
        assert_eq!(clean.window.surface_opacity, 45);
        assert_eq!(clean.animations.level, "subtle");
        assert_eq!(clean.greetings.display_name, "Aayushhed");
        assert_eq!(clean.greetings.alternative_frequency, 100);
        assert_eq!(clean.greetings.style, "default");
    }

    #[test]
    fn corrupted_json_fails_cleanly() {
        let res = serde_json::from_str::<PivotSettings>("{broken json!!!");
        assert!(res.is_err());
    }
}
