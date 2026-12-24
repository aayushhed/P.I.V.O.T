/**
 * Centralised retro-futuristic theme definitions for PIVOT.
 * Primary modes: Normal Mode (warm cream default) and Dark Mode (charcoal/olive).
 * Kept strictly separate from logic and extensible via `registerCustomTheme()`.
 */

/** @typedef {{ id: string, name: string, description: string, swatch: [string, string, string], tokens: Record<string, string>, defaults: { solidColor: string, gradientStart: string, gradientEnd: string } }} PivotTheme */

/** @type {Record<string, PivotTheme>} */
const BUILT_IN_THEMES = {
  normal: {
    id: "normal",
    name: "Normal Mode",
    description: "Warm cream, dark ink borders & muted gold accent",
    swatch: ["#F0E8C5", "#F5EED4", "#A18C61"],
    defaults: {
      solidColor: "#F0E8C5",
      gradientStart: "#F0E8C5",
      gradientEnd: "#E6DDB7",
    },
    tokens: {
      "--bg-root-rgb": "240, 232, 197",
      "--bg-surface-rgb": "230, 221, 183",
      "--bg-elevated-rgb": "245, 238, 212",
      "--bg-user-entry-rgb": "235, 226, 189",
      "--bg-system-entry-rgb": "245, 238, 212",
      "--chrome-bar-bg": "#151513",
      "--chrome-bar-border": "#2E2C24",
      "--chrome-bar-text": "#E9E3CE",
      "--chrome-bar-muted": "#9E9780",
      "--chrome-control-bg": "#23221D",
      "--sidebar-bg": "#E6DDB7",
      "--sidebar-active-bg": "#24231F",
      "--sidebar-active-text": "#F0E8C5",
      "--border-subtle": "#292820",
      "--border-muted": "#9E9576",
      "--border-focus": "#24231F",
      "--text-primary": "#24231F",
      "--text-secondary": "#5E5948",
      "--text-muted": "#77715C",
      "--accent-primary": "#A18C61",
      "--accent-secondary": "#7A6740",
      "--accent-primary-rgb": "161, 140, 97",
      "--accent-secondary-rgb": "122, 103, 64",
      "--accent-warn": "#8C5B19",
      "--signature-stroke": "#8E784B",
      "--signature-fill": "rgba(161, 140, 97, 0.14)",
      "--signature-shadow": "rgba(41, 40, 32, 0.18)",
      "--scrollbar-thumb": "#B8AE8B",
      "--scrollbar-thumb-hover": "#8E8566",
      "--paper-rule": "rgba(41, 40, 32, 0.045)",
      "--card-shadow": "2px 2px 0 rgba(41, 40, 32, 0.16)",
    },
  },

  dark: {
    id: "dark",
    name: "Dark Mode",
    description: "Deep charcoal, warm ivory ink & engraved gold accent",
    swatch: ["#171817", "#262823", "#C6A76B"],
    defaults: {
      solidColor: "#171817",
      gradientStart: "#1B1D1A",
      gradientEnd: "#131413",
    },
    tokens: {
      "--bg-root-rgb": "23, 24, 23",
      "--bg-surface-rgb": "32, 34, 31",
      "--bg-elevated-rgb": "38, 40, 35",
      "--bg-user-entry-rgb": "35, 37, 32",
      "--bg-system-entry-rgb": "38, 40, 35",
      "--chrome-bar-bg": "#0D0E0D",
      "--chrome-bar-border": "#3A3932",
      "--chrome-bar-text": "#E9E3CE",
      "--chrome-bar-muted": "#9E9985",
      "--chrome-control-bg": "#1D1E1B",
      "--sidebar-bg": "#20221F",
      "--sidebar-active-bg": "#C6A76B",
      "--sidebar-active-text": "#171817",
      "--border-subtle": "#77715C",
      "--border-muted": "#4B483D",
      "--border-focus": "#C6A76B",
      "--text-primary": "#E9E3CE",
      "--text-secondary": "#C9C3AE",
      "--text-muted": "#A6A18E",
      "--accent-primary": "#C6A76B",
      "--accent-secondary": "#DFC58E",
      "--accent-primary-rgb": "198, 167, 107",
      "--accent-secondary-rgb": "223, 197, 142",
      "--accent-warn": "#E0A44D",
      "--signature-stroke": "#C6A76B",
      "--signature-fill": "rgba(198, 167, 107, 0.12)",
      "--signature-shadow": "rgba(0, 0, 0, 0.55)",
      "--scrollbar-thumb": "#4A483E",
      "--scrollbar-thumb-hover": "#77715C",
      "--paper-rule": "rgba(233, 227, 206, 0.03)",
      "--card-shadow": "2px 2px 0 rgba(0, 0, 0, 0.42)",
    },
  },
};

const LEGACY_THEME_MAP = {
  midnight: "dark",
  cyberpunk: "dark",
  aurora: "dark",
  minimal: "dark",
  ice: "dark",
};

/** @type {Map<string, PivotTheme>} */
const themeRegistry = new Map(Object.entries(BUILT_IN_THEMES));

/**
 * Normalizes legacy Phase 2 theme IDs into the current two-mode system.
 * @param {string} themeId
 * @returns {string}
 */
export function resolveThemeId(themeId) {
  if (typeof themeId !== "string") return "normal";
  const id = themeId.trim().toLowerCase();
  if (themeRegistry.has(id)) return id;
  if (id in LEGACY_THEME_MAP) return LEGACY_THEME_MAP[id];
  return "normal";
}

/**
 * Returns all registered themes in display order.
 * @returns {PivotTheme[]}
 */
export function listThemes() {
  return [...themeRegistry.values()];
}

/**
 * Looks up a theme by id, mapping legacy IDs and falling back to `normal`.
 * @param {string} themeId
 * @returns {PivotTheme}
 */
export function getTheme(themeId) {
  return themeRegistry.get(resolveThemeId(themeId)) ?? BUILT_IN_THEMES.normal;
}

/**
 * Extension point for future custom themes.
 * @param {PivotTheme} theme
 */
export function registerCustomTheme(theme) {
  if (!theme || typeof theme.id !== "string" || !theme.id.trim() || !theme.tokens) {
    throw new Error("Invalid custom theme definition.");
  }
  themeRegistry.set(theme.id.trim(), theme);
}
