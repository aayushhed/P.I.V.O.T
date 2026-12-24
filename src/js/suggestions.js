/**
 * Suggestion provider module for PIVOT (Phase 4+ registry-backed IPC with
 * local sample fallback for offline browser previews).
 */

/**
 * @typedef {{
 *   id: string,
 *   text: string,
 *   label: string,
 *   description: string,
 *   category: "APP" | "DIR" | "ASK" | "SYS",
 *   isSample: boolean,
 * }} SuggestionItem
 */

/** @type {SuggestionItem[]} */
export const SAMPLE_SUGGESTIONS = [
  {
    id: "sample-chrome",
    text: ">chrome",
    label: ">chrome",
    description: "Launch Google Chrome (sample suggestion)",
    category: "APP",
    isSample: true,
  },
  {
    id: "sample-notepad",
    text: ">notepad",
    label: ">notepad",
    description: "Open Notepad (sample suggestion)",
    category: "APP",
    isSample: true,
  },
  {
    id: "sample-downloads",
    text: "/downloads",
    label: "/downloads",
    description: "Navigate to Downloads folder (sample suggestion)",
    category: "DIR",
    isSample: true,
  },
  {
    id: "sample-desktop",
    text: "/desktop",
    label: "/desktop",
    description: "Navigate to Desktop folder (sample suggestion)",
    category: "DIR",
    isSample: true,
  },
  {
    id: "sample-ask-java",
    text: "ask> What is Java?",
    label: "ask> What is Java?",
    description: "Sample AI prompt format (not executed in Phase 3)",
    category: "ASK",
    isSample: true,
  },
  {
    id: "sample-documents",
    text: "/documents",
    label: "/documents",
    description: "Navigate to Documents folder (sample suggestion)",
    category: "DIR",
    isSample: true,
  },
  {
    id: "sample-calc",
    text: ">calculator",
    label: ">calculator",
    description: "Open Calculator (sample suggestion)",
    category: "APP",
    isSample: true,
  },
];

/**
 * Default Phase 3 suggestion provider backed by static local sample entries.
 */
export class LocalSampleSuggestionProvider {
  /**
   * @param {SuggestionItem[]} [items]
   */
  constructor(items = SAMPLE_SUGGESTIONS) {
    this.items = [...items];
  }

  /**
   * Returns matching sample suggestions for the given input text.
   * @param {string} query
   * @param {number} [limit]
   * @returns {SuggestionItem[]}
   */
  getSuggestions(query, limit = 5) {
    const q = String(query ?? "").trim().toLowerCase();
    if (!q) {
      return this.items.slice(0, limit);
    }

    const prefixMatches = [];
    const substringMatches = [];

    for (const item of this.items) {
      const text = item.text.toLowerCase();
      const desc = item.description.toLowerCase();
      if (text.startsWith(q)) {
        prefixMatches.push(item);
      } else if (text.includes(q) || desc.includes(q)) {
        substringMatches.push(item);
      }
    }

    return [...prefixMatches, ...substringMatches].slice(0, limit);
  }
}

/**
 * Fetches registry-backed autocomplete suggestions from the Rust Phase 4 command engine.
 * Returns `null` when running outside Tauri so callers can fall back to local samples.
 * @param {string} query
 * @param {number} [limit]
 * @returns {Promise<SuggestionItem[] | null>}
 */
export async function fetchEngineSuggestions(query, limit = 5) {
  const invoke = globalThis.window?.__TAURI__?.core?.invoke;
  if (typeof invoke !== "function") {
    return null;
  }
  try {
    return await invoke("get_command_suggestions", { query, limit });
  } catch {
    return null;
  }
}

/**
 * Formats a compact truthful status badge for a suggestion row.
 * @param {{ status?: string, isSample?: boolean }} item
 * @returns {string}
 */
export function formatSuggestionStatusBadge(item) {
  if (item?.isSample) return "SAMPLE";
  switch (item?.status) {
    case "available":
      return "AVAIL";
    case "registered":
      return "REG";
    case "planned":
      return "PLAN";
    case "disabled":
      return "OFF";
    default:
      return "";
  }
}

/**
 * Tracks keyboard selection index across a list of suggestions.
 */
export class SuggestionNavigator {
  constructor() {
    this.items = [];
    this.activeIndex = -1;
  }

  /**
   * Replaces current items and resets active selection.
   * @param {SuggestionItem[]} items
   */
  setItems(items) {
    this.items = Array.isArray(items) ? items : [];
    this.activeIndex = this.items.length > 0 ? 0 : -1;
  }

  moveDown() {
    if (this.items.length === 0) {
      this.activeIndex = -1;
      return -1;
    }
    this.activeIndex = this.activeIndex < this.items.length - 1 ? this.activeIndex + 1 : 0;
    return this.activeIndex;
  }

  moveUp() {
    if (this.items.length === 0) {
      this.activeIndex = -1;
      return -1;
    }
    this.activeIndex = this.activeIndex > 0 ? this.activeIndex - 1 : this.items.length - 1;
    return this.activeIndex;
  }

  /**
   * Returns the currently highlighted suggestion, if any.
   * @returns {SuggestionItem | null}
   */
  getActive() {
    if (this.activeIndex < 0 || this.activeIndex >= this.items.length) {
      return null;
    }
    return this.items[this.activeIndex] ?? null;
  }

  clearActive() {
    this.activeIndex = -1;
  }
}
