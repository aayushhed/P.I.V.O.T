import { getTheme } from "./themes.js";

/**
 * Applies all visual, typography, background, window-frame, and animation
 * settings to the live DOM using CSS custom properties.
 * @param {import("./settingsStore.js").DEFAULT_SETTINGS} settings
 * @param {string | null} backgroundImageDataUrl
 */
export function applyAppearance(settings, backgroundImageDataUrl = null) {
  const root = document.documentElement;
  const theme = getTheme(settings.theme);

  // 1. Theme tokens
  root.dataset.theme = theme.id;
  for (const [token, value] of Object.entries(theme.tokens)) {
    root.style.setProperty(token, value);
  }

  // 2. Surface opacity (for real Windows 11 transparency / Mica / Acrylic / Blur)
  const opacity = settings.window.surfaceOpacity / 100;
  const elevatedOpacity = Math.min(1, opacity + 0.08);
  root.style.setProperty("--surface-opacity", opacity.toFixed(2));
  root.style.setProperty("--surface-elevated-opacity", elevatedOpacity.toFixed(2));

  // 3. Window appearance flags (shell-level frame, neon border, elevation shadow)
  root.dataset.rounded = settings.window.roundedCorners ? "true" : "false";
  root.dataset.neonBorder = settings.window.neonBorder ? "true" : "false";
  root.dataset.windowShadow = settings.window.windowShadow ? "true" : "false";
  root.dataset.windowEffect = settings.window.effect;

  // 4. Typography
  root.style.setProperty("--font-sans", settings.typography.uiFont);
  root.style.setProperty("--font-mono", settings.typography.terminalFont);
  root.style.setProperty("--font-greeting", settings.typography.greetingFont);
  root.style.setProperty("--font-size-base", `${settings.typography.fontSize}px`);
  root.style.setProperty("--font-weight-base", String(settings.typography.fontWeight));

  // 5. Animations
  const effectiveLevel = settings.animations.enabled ? settings.animations.level : "none";
  root.dataset.anim = effectiveLevel;

  // 6. Background layer
  const bgLayer = document.getElementById("bg-layer");
  if (bgLayer) {
    const { mode, solidColor, gradientStart, gradientEnd, gradientAngle, intensity, animated } =
      settings.background;
    const bgAlpha = Math.min(1, (intensity / 100) * opacity);
    bgLayer.style.opacity = bgAlpha.toFixed(2);
    bgLayer.dataset.mode = mode;
    bgLayer.dataset.animated = animated && effectiveLevel !== "none" ? "true" : "false";

    if (mode === "image" && backgroundImageDataUrl) {
      bgLayer.style.backgroundImage = `url("${backgroundImageDataUrl}")`;
      bgLayer.style.backgroundColor = solidColor;
      bgLayer.style.backgroundSize = "cover";
      bgLayer.style.backgroundPosition = "center";
      bgLayer.style.backgroundRepeat = "no-repeat";
    } else if (mode === "solid") {
      bgLayer.style.backgroundImage =
        "repeating-linear-gradient(0deg, transparent, transparent 23px, var(--paper-rule) 24px)";
      bgLayer.style.backgroundColor = solidColor;
      bgLayer.style.backgroundSize = "";
    } else {
      bgLayer.style.backgroundColor = "transparent";
      bgLayer.style.backgroundImage = `linear-gradient(${gradientAngle}deg, ${gradientStart} 0%, ${gradientEnd} 100%)`;
      bgLayer.style.backgroundSize = animated ? "180% 180%" : "100% 100%";
    }
  }

  // 7. Ambient glow overlay (subtle radial accent behind command centre)
  const ambientLayer = document.getElementById("ambient-layer");
  if (ambientLayer) {
    const intensityScale = (settings.background.intensity / 100) * (settings.window.neonBorder ? 1 : 0.45);
    ambientLayer.style.opacity = (0.55 * intensityScale).toFixed(2);
    ambientLayer.dataset.animated =
      settings.background.animated && effectiveLevel !== "none" ? "true" : "false";
  }
}
