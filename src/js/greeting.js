const DEFAULT_USER_NAME = "Aayushhed";

const ALTERNATIVE_GREETINGS = ["Bonjour", "Namaste", "Hola", "Ciao"];

const DEFAULT_GREETING_CONFIG = {
  displayName: DEFAULT_USER_NAME,
  timeBased: true,
  alternativeEnabled: true,
  alternativeFrequency: 28,
  style: "default",
};

function normalizeConfig(config) {
  const src = config && typeof config === "object" ? config : {};
  const rawName = typeof src.displayName === "string" ? src.displayName.trim() : "";
  const freq = Number(src.alternativeFrequency);
  return {
    displayName: rawName || DEFAULT_USER_NAME,
    timeBased: typeof src.timeBased === "boolean" ? src.timeBased : DEFAULT_GREETING_CONFIG.timeBased,
    alternativeEnabled:
      typeof src.alternativeEnabled === "boolean"
        ? src.alternativeEnabled
        : DEFAULT_GREETING_CONFIG.alternativeEnabled,
    alternativeFrequency: Number.isFinite(freq)
      ? Math.min(100, Math.max(0, freq))
      : DEFAULT_GREETING_CONFIG.alternativeFrequency,
    style: ["default", "minimal", "friendly", "formal"].includes(src.style)
      ? src.style
      : DEFAULT_GREETING_CONFIG.style,
  };
}

/**
 * Classifies local hour into morning, afternoon, evening, or night.
 * @param {Date} [now]
 * @returns {"morning" | "afternoon" | "evening" | "night"}
 */
export function getTimePeriod(now = new Date()) {
  const hour = now.getHours();
  if (hour >= 5 && hour < 12) return "morning";
  if (hour >= 12 && hour < 17) return "afternoon";
  if (hour >= 17 && hour < 21) return "evening";
  return "night";
}

/**
 * Returns the primary startup greeting, preserving the Phase 1 default
 * unless the user customises their display name or greeting style.
 * @param {Partial<typeof DEFAULT_GREETING_CONFIG>} [config]
 * @returns {string}
 */
export function getStartupGreeting(config) {
  const cfg = normalizeConfig(config);
  switch (cfg.style) {
    case "minimal":
      return `Ready, ${cfg.displayName}.`;
    case "friendly":
      return `Hey ${cfg.displayName}, great to see you — what are we building today?`;
    case "formal":
      return `Welcome back, ${cfg.displayName}. How may I assist you?`;
    default:
      return `Hello ${cfg.displayName}, what can I do for you today?`;
  }
}

/**
 * Returns a local time-of-day greeting based on the system clock.
 * @param {Date} [now]
 * @param {Partial<typeof DEFAULT_GREETING_CONFIG>} [config]
 * @returns {string}
 */
export function getTimeGreeting(now = new Date(), config) {
  const cfg = normalizeConfig(config);
  const period = getTimePeriod(now);

  if (period === "morning") {
    return `Good morning, ${cfg.displayName}.`;
  }
  if (period === "afternoon") {
    return `Good afternoon, ${cfg.displayName}.`;
  }
  if (period === "evening") {
    return `Good evening, ${cfg.displayName}.`;
  }
  return `Good night, ${cfg.displayName}.`;
}

/**
 * Returns a contextual local salutation honoring time-based and alternative
 * greeting toggles and frequency configuration.
 * @param {number} [roll] - Optional [0, 1) value for deterministic testing.
 * @param {Partial<typeof DEFAULT_GREETING_CONFIG>} [config]
 * @param {Date} [now]
 * @param {number} [altRoll] - Optional [0, 1) index picker for deterministic testing.
 * @returns {string}
 */
export function getContextualSalutation(
  roll = Math.random(),
  config,
  now = new Date(),
  altRoll = Math.random()
) {
  const cfg = normalizeConfig(config);
  const threshold = cfg.alternativeFrequency / 100;

  if (cfg.alternativeEnabled && roll < threshold) {
    const index = Math.floor(altRoll * ALTERNATIVE_GREETINGS.length) % ALTERNATIVE_GREETINGS.length;
    return `${ALTERNATIVE_GREETINGS[index]}, ${cfg.displayName}.`;
  }

  if (cfg.timeBased) {
    return getTimeGreeting(now, cfg);
  }

  return `Welcome, ${cfg.displayName}.`;
}

/**
 * Lists all supported alternative greetings for inspection.
 * @returns {string[]}
 */
export function getAlternativeGreetings() {
  return [...ALTERNATIVE_GREETINGS];
}
