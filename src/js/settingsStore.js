import { getTheme } from "./themes.js";

/**
 * Local Windows-friendly font presets for UI, terminal, and greeting text.
 */
export const FONT_PRESETS = {
  ui: [
    { label: "Segoe UI Variable", value: '"Segoe UI Variable", "Segoe UI", system-ui, -apple-system, sans-serif' },
    { label: "Segoe UI", value: '"Segoe UI", system-ui, sans-serif' },
    { label: "Bahnschrift", value: '"Bahnschrift", "Segoe UI", sans-serif' },
    { label: "Calibri", value: '"Calibri", "Segoe UI", sans-serif' },
    { label: "System Sans", value: "system-ui, -apple-system, sans-serif" },
  ],
  terminal: [
    { label: "Cascadia Mono", value: '"Cascadia Mono", "Consolas", "Courier New", monospace' },
    { label: "Cascadia Code", value: '"Cascadia Code", "Cascadia Mono", "Consolas", monospace' },
    { label: "Consolas", value: '"Consolas", "Courier New", monospace' },
    { label: "Lucida Console", value: '"Lucida Console", "Consolas", monospace' },
    { label: "Courier New", value: '"Courier New", monospace' },
  ],
  greeting: [
    { label: "Segoe UI Variable", value: '"Segoe UI Variable", "Segoe UI", system-ui, -apple-system, sans-serif' },
    { label: "Bahnschrift", value: '"Bahnschrift", "Segoe UI", sans-serif' },
    { label: "Cascadia Mono", value: '"Cascadia Mono", "Consolas", monospace' },
    { label: "Georgia (Serif)", value: '"Georgia", "Times New Roman", serif' },
    { label: "Segoe UI Light", value: '"Segoe UI Light", "Segoe UI Variable", "Segoe UI", sans-serif' },
  ],
};

export const DEFAULT_SETTINGS = {
  theme: "normal",
  background: {
    mode: "solid",
    solidColor: "#f0e8c5",
    gradientStart: "#f0e8c5",
    gradientEnd: "#e6ddb7",
    gradientAngle: 180,
    intensity: 100,
    animated: false,
    hasCustomImage: false,
  },
  typography: {
    uiFont: FONT_PRESETS.terminal[0].value,
    terminalFont: FONT_PRESETS.terminal[0].value,
    greetingFont: FONT_PRESETS.greeting[1].value,
    fontSize: 13,
    fontWeight: 400,
  },
  window: {
    effect: "none",
    surfaceOpacity: 100,
    roundedCorners: false,
    neonBorder: false,
    windowShadow: true,
  },
  animations: {
    enabled: true,
    level: "subtle",
  },
  greetings: {
    displayName: "Aayushhed",
    timeBased: true,
    alternativeEnabled: true,
    alternativeFrequency: 28,
    style: "default",
  },
  shortcut: {
    floatingBar: "Ctrl+Shift+Space",
  },
};

function clampNumber(value, min, max, fallback) {
  const n = Number(value);
  if (!Number.isFinite(n)) {
    return fallback;
  }
  return Math.min(max, Math.max(min, Math.round(n)));
}

function safeHex(value, fallback) {
  if (typeof value === "string" && /^#[0-9a-fA-F]{6}$/.test(value.trim())) {
    return value.trim().toLowerCase();
  }
  return fallback;
}

/**
 * Merges a partial or untrusted settings object into a valid PivotSettings object.
 * @param {any} raw
 */
export function mergeSettings(raw) {
  const src = raw && typeof raw === "object" ? raw : {};
  const bg = src.background && typeof src.background === "object" ? src.background : {};
  const typo = src.typography && typeof src.typography === "object" ? src.typography : {};
  const win = src.window && typeof src.window === "object" ? src.window : {};
  const anim = src.animations && typeof src.animations === "object" ? src.animations : {};
  const greet = src.greetings && typeof src.greetings === "object" ? src.greetings : {};
  const shortcut = src.shortcut && typeof src.shortcut === "object" ? src.shortcut : {};

  const theme = getTheme(typeof src.theme === "string" ? src.theme : DEFAULT_SETTINGS.theme).id;
  const bgMode = ["solid", "gradient", "image"].includes(bg.mode) ? bg.mode : DEFAULT_SETTINGS.background.mode;
  const effect = ["none", "mica-dark", "acrylic", "blur"].includes(win.effect) ? win.effect : DEFAULT_SETTINGS.window.effect;
  const animLevel = ["none", "subtle", "standard"].includes(anim.level) ? anim.level : DEFAULT_SETTINGS.animations.level;
  const fontWeight = [400, 500, 600, 700].includes(Number(typo.fontWeight)) ? Number(typo.fontWeight) : DEFAULT_SETTINGS.typography.fontWeight;
  const greetStyle = ["default", "minimal", "friendly", "formal"].includes(greet.style) ? greet.style : DEFAULT_SETTINGS.greetings.style;
  const displayName = typeof greet.displayName === "string" && greet.displayName.trim()
    ? greet.displayName.trim().slice(0, 40)
    : DEFAULT_SETTINGS.greetings.displayName;

  return {
    theme,
    background: {
      mode: bgMode,
      solidColor: safeHex(bg.solidColor, DEFAULT_SETTINGS.background.solidColor),
      gradientStart: safeHex(bg.gradientStart, DEFAULT_SETTINGS.background.gradientStart),
      gradientEnd: safeHex(bg.gradientEnd, DEFAULT_SETTINGS.background.gradientEnd),
      gradientAngle: clampNumber(bg.gradientAngle, 0, 359, DEFAULT_SETTINGS.background.gradientAngle),
      intensity: clampNumber(bg.intensity, 0, 100, DEFAULT_SETTINGS.background.intensity),
      animated: Boolean(bg.animated),
      hasCustomImage: Boolean(bg.hasCustomImage),
    },
    typography: {
      uiFont: typeof typo.uiFont === "string" && typo.uiFont.trim() ? typo.uiFont : DEFAULT_SETTINGS.typography.uiFont,
      terminalFont: typeof typo.terminalFont === "string" && typo.terminalFont.trim() ? typo.terminalFont : DEFAULT_SETTINGS.typography.terminalFont,
      greetingFont: typeof typo.greetingFont === "string" && typo.greetingFont.trim() ? typo.greetingFont : DEFAULT_SETTINGS.typography.greetingFont,
      fontSize: clampNumber(typo.fontSize, 12, 18, DEFAULT_SETTINGS.typography.fontSize),
      fontWeight,
    },
    window: {
      effect,
      surfaceOpacity: clampNumber(win.surfaceOpacity, 45, 100, DEFAULT_SETTINGS.window.surfaceOpacity),
      roundedCorners: typeof win.roundedCorners === "boolean" ? win.roundedCorners : DEFAULT_SETTINGS.window.roundedCorners,
      neonBorder: typeof win.neonBorder === "boolean" ? win.neonBorder : DEFAULT_SETTINGS.window.neonBorder,
      windowShadow: typeof win.windowShadow === "boolean" ? win.windowShadow : DEFAULT_SETTINGS.window.windowShadow,
    },
    animations: {
      enabled: typeof anim.enabled === "boolean" ? anim.enabled : DEFAULT_SETTINGS.animations.enabled,
      level: animLevel,
    },
    greetings: {
      displayName,
      timeBased: typeof greet.timeBased === "boolean" ? greet.timeBased : DEFAULT_SETTINGS.greetings.timeBased,
      alternativeEnabled: typeof greet.alternativeEnabled === "boolean" ? greet.alternativeEnabled : DEFAULT_SETTINGS.greetings.alternativeEnabled,
      alternativeFrequency: clampNumber(greet.alternativeFrequency, 0, 100, DEFAULT_SETTINGS.greetings.alternativeFrequency),
      style: greetStyle,
    },
    shortcut: {
      floatingBar: typeof shortcut.floatingBar === "string" && shortcut.floatingBar.trim()
        ? shortcut.floatingBar.trim().slice(0, 60)
        : DEFAULT_SETTINGS.shortcut.floatingBar,
    },
  };
}

/**
 * Manages loading, updating, saving, and resetting PIVOT settings via Tauri IPC.
 * Falls back cleanly to in-memory state when running outside Tauri.
 */
export class SettingsStore {
  constructor() {
    this.settings = mergeSettings(DEFAULT_SETTINGS);
    this.backgroundImageDataUrl = null;
    this.loadStatus = "default";
    this.warning = null;
    this.storagePath = "";
    /** @type {Set<(settings: typeof DEFAULT_SETTINGS, meta: { section?: string }) => void>} */
    this.listeners = new Set();
    this.saveTimer = null;
  }

  getInvoke() {
    const fn = globalThis.window?.__TAURI__?.core?.invoke;
    return typeof fn === "function" ? fn : null;
  }

  async load() {
    const invoke = this.getInvoke();
    if (!invoke) {
      this.settings = mergeSettings(DEFAULT_SETTINGS);
      this.loadStatus = "default";
      this.warning = null;
      return this.settings;
    }

    try {
      const response = await invoke("load_settings");
      this.settings = mergeSettings(response?.settings);
      this.loadStatus = response?.status ?? "loaded";
      this.warning = response?.warning ?? null;
      this.storagePath = response?.path ?? "";

      if (this.settings.background.hasCustomImage) {
        const img = await invoke("load_background_image");
        if (typeof img === "string" && img.startsWith("data:image/")) {
          this.backgroundImageDataUrl = img;
        } else {
          this.settings.background.hasCustomImage = false;
        }
      }
    } catch (err) {
      this.settings = mergeSettings(DEFAULT_SETTINGS);
      this.loadStatus = "recovered";
      this.warning = `Failed to load local settings; defaults applied (${String(err)}).`;
    }

    return this.settings;
  }

  /**
   * @param {(settings: typeof DEFAULT_SETTINGS, meta: { section?: string }) => void} fn
   */
  subscribe(fn) {
    this.listeners.add(fn);
    return () => this.listeners.delete(fn);
  }

  emit(section) {
    for (const listener of this.listeners) {
      listener(this.settings, { section });
    }
  }

  /**
   * Updates settings immediately for live preview and debounces disk persistence.
   * @param {(draft: typeof DEFAULT_SETTINGS) => void} updater
   * @param {string} [section]
   */
  update(updater, section) {
    const draft = structuredClone(this.settings);
    updater(draft);
    this.settings = mergeSettings(draft);
    this.emit(section);
    this.scheduleSave();
  }

  scheduleSave() {
    if (this.saveTimer !== null) {
      clearTimeout(this.saveTimer);
    }
    this.saveTimer = setTimeout(() => {
      this.saveTimer = null;
      void this.persistNow();
    }, 180);
  }

  async persistNow() {
    const invoke = this.getInvoke();
    if (!invoke) {
      return true;
    }
    try {
      await invoke("save_settings", { settings: this.settings });
      return true;
    } catch {
      return false;
    }
  }

  async reset() {
    if (this.saveTimer !== null) {
      clearTimeout(this.saveTimer);
      this.saveTimer = null;
    }
    this.backgroundImageDataUrl = null;
    const invoke = this.getInvoke();
    if (invoke) {
      try {
        const fresh = await invoke("reset_settings");
        this.settings = mergeSettings(fresh);
      } catch {
        this.settings = mergeSettings(DEFAULT_SETTINGS);
      }
    } else {
      this.settings = mergeSettings(DEFAULT_SETTINGS);
    }
    this.emit("reset");
    return this.settings;
  }

  /**
   * Persists a validated local image data URL separately from settings.json.
   * @param {string} dataUrl
   */
  async setBackgroundImage(dataUrl) {
    const invoke = this.getInvoke();
    if (invoke) {
      await invoke("save_background_image", { dataUrl });
    }
    this.backgroundImageDataUrl = dataUrl;
    this.update((draft) => {
      draft.background.hasCustomImage = true;
      draft.background.mode = "image";
    }, "background");
  }

  async clearBackgroundImage() {
    const invoke = this.getInvoke();
    if (invoke) {
      await invoke("clear_background_image");
    }
    this.backgroundImageDataUrl = null;
    this.update((draft) => {
      draft.background.hasCustomImage = false;
      if (draft.background.mode === "image") {
        draft.background.mode = "gradient";
      }
    }, "background");
  }

  /**
   * Applies native Windows DWM/window-vibrancy effects via Rust IPC.
   * @param {string} effect
   */
  async applyWindowEffect(effect) {
    const invoke = this.getInvoke();
    if (!invoke) {
      return {
        applied: "none",
        supported: false,
        note: "Native window effects require running inside the PIVOT desktop window.",
      };
    }
    try {
      return await invoke("apply_window_effects", { effect });
    } catch (err) {
      return {
        applied: "none",
        supported: false,
        note: `Failed to apply window effect: ${String(err)}`,
      };
    }
  }
}
