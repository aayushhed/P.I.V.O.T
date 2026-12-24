import {
  getAlternativeGreetings,
  getContextualSalutation,
  getTimeGreeting,
} from "./greeting.js";

/**
 * Planned module extension points for future PIVOT phases.
 * Kept as metadata so the router boundary stays clean.
 */
export const FUTURE_CAPABILITIES = [
  "commandParser",
  "appLauncher",
  "directoryNavigator",
  "fileOperations",
  "undoRedo",
  "screenshot",
  "aiIntegration",
  "pluginSystem",
];

/**
 * Invokes the Rust Phase 4 command engine over Tauri IPC.
 * Returns `null` when running outside Tauri so callers can fall back safely.
 * @param {string} rawInput
 * @returns {Promise<any | null>}
 */
export async function executeViaEngine(rawInput) {
  const invoke = globalThis.window?.__TAURI__?.core?.invoke;
  if (typeof invoke !== "function") {
    return null;
  }
  return await invoke("execute_command", { input: rawInput });
}

/**
 * Approves a single-use pending confirmation token via Tauri IPC.
 * @param {string} token
 * @returns {Promise<any | null>}
 */
export async function confirmViaEngine(token) {
  const invoke = globalThis.window?.__TAURI__?.core?.invoke;
  if (typeof invoke !== "function") {
    return null;
  }
  return await invoke("confirm_pending_command", { token });
}

/**
 * Cancels a single-use pending confirmation token via Tauri IPC.
 * @param {string} token
 * @returns {Promise<any | null>}
 */
export async function cancelViaEngine(token) {
  const invoke = globalThis.window?.__TAURI__?.core?.invoke;
  if (typeof invoke !== "function") {
    return null;
  }
  return await invoke("cancel_pending_command", { token });
}

/**
 * Runs a confirmation or cancel IPC action while preventing duplicate clicks,
 * catching IPC rejections, and re-enabling buttons only when the call failed.
 * @param {{
 *   action: () => Promise<any | null>,
 *   buttons: Array<{ disabled: boolean }>,
 *   onSuccess: (result: any) => void,
 *   onError: (message: string) => void,
 * }} options
 */
export async function executeConfirmationAction({ action, buttons, onSuccess, onError }) {
  if (!Array.isArray(buttons) || buttons.some((b) => b.disabled)) {
    return;
  }
  for (const b of buttons) b.disabled = true;
  try {
    const result = await action();
    if (!result) {
      for (const b of buttons) b.disabled = false;
      onError("No response received from command engine. You may retry.");
      return;
    }
    onSuccess(result);
  } catch (err) {
    for (const b of buttons) b.disabled = false;
    const detail = err instanceof Error ? err.message : String(err);
    onError(`Confirmation request failed: ${detail}`);
  }
}

/**
 * Collects top-level and per-segment UI actions from a Rust `CommandResult`.
 * @param {any} engineResult
 * @returns {Array<any>}
 */
export function extractUiActions(engineResult) {
  const uiActions = [];
  if (engineResult?.uiAction) {
    uiActions.push(engineResult.uiAction);
  }
  if (Array.isArray(engineResult?.segments)) {
    for (const seg of engineResult.segments) {
      if (seg?.uiAction) {
        uiActions.push(seg.uiAction);
      }
    }
  }
  return uiActions;
}

/**
 * Computes terminal rendering order so `clear + help`, `help + clear`, and
 * resumed multi-command confirmations behave predictably without wiping summaries.
 * @param {any} engineResult
 * @returns {{ clearBefore: boolean, clearAfter: boolean, showMessage: boolean, postActions: Array<any> }}
 */
export function planResultRendering(engineResult) {
  const uiActions = extractUiActions(engineResult);
  const nonClearActions = uiActions.filter(
    (act) => act.kind !== "clearTerminal" && act.kind !== "showStatus"
  );
  const hasClear = uiActions.some((act) => act.kind === "clearTerminal");
  const isSuccess = engineResult?.status === "success";
  const segments = Array.isArray(engineResult?.segments) ? engineResult.segments : [];
  const isResumedMulti = segments.some(
    (seg) => seg?.message === "Already executed prior to confirmation."
  );

  if (!isSuccess || !hasClear) {
    return {
      clearBefore: false,
      clearAfter: false,
      showMessage: true,
      postActions: isSuccess ? nonClearActions : [],
    };
  }

  // Single `clear` command clears output without printing a banner.
  if (segments.length === 0 && uiActions.length === 1) {
    return {
      clearBefore: true,
      clearAfter: false,
      showMessage: false,
      postActions: [],
    };
  }

  // Multi-command containing `clear`:
  // - If resumed after confirmation, clear prior clutter but keep the summary visible.
  // - If `clear` is not the final segment (e.g. `clear + help`), clear first then show output.
  // - If `clear` is the final unresumed segment (e.g. `help + clear`), clear last.
  const lastSeg = segments[segments.length - 1];
  const endsWithClear = lastSeg?.uiAction?.kind === "clearTerminal";

  if (isResumedMulti || !endsWithClear) {
    return {
      clearBefore: true,
      clearAfter: false,
      showMessage: true,
      postActions: nonClearActions,
    };
  }

  return {
    clearBefore: false,
    clearAfter: true,
    showMessage: false,
    postActions: [],
  };
}

/**
 * Formats a structured Rust `CommandResult` for concise display.
 * @param {any} result
 * @returns {{ tagLabel: string, message: string, isPlaceholder: boolean }}
 */
export function formatEngineResult(result) {
  if (!result) {
    return {
      tagLabel: "PIVOT · ERROR",
      message: "No response received from command engine.",
      isPlaceholder: true,
    };
  }

  const messageParts = [];
  if (result.message) {
    messageParts.push(result.message);
  }
  if (Array.isArray(result.suggestions) && result.suggestions.length > 0 && !result.message?.includes("Did you mean")) {
    messageParts.push(`Suggestions: ${result.suggestions.map((s) => s.trigger).join(", ")}`);
  }

  switch (result.status) {
    case "success":
      return {
        tagLabel: "PIVOT · OK",
        message: messageParts.join("\n"),
        isPlaceholder: false,
      };
    case "needsConfirmation":
      return {
        tagLabel: "PIVOT · CONFIRM",
        message: messageParts.join("\n"),
        isPlaceholder: true,
      };
    case "cancelled":
      return {
        tagLabel: "PIVOT · CANCELLED",
        message: messageParts.join("\n"),
        isPlaceholder: true,
      };
    default: {
      const kind = result.error?.kind;
      const tagLabel = kind === "commandUnavailable" ? "PIVOT · UNAVAILABLE" : "PIVOT · ERROR";
      return {
        tagLabel,
        message: messageParts.join("\n") || "Command failed.",
        isPlaceholder: true,
      };
    }
  }
}

/**
 * Routes local terminal commands when running in browser preview without Tauri IPC.
 */
export class CommandRouter {
  /**
   * @param {{
   *   history: import("./history.js").CommandHistory,
   *   clearOutput: () => void,
   *   getMetadata: () => { name: string, version: string, phase: string },
   *   getGreetingConfig?: () => any,
   *   getFloatingStatus?: () => { shortcut: string, registered: boolean, note: string } | null,
   *   openSettings?: () => void,
   * }} context
   */
  constructor(context) {
    this.context = context;
  }

  /**
   * @param {string} rawInput
   * @returns {{ status: "ok" | "placeholder" | "clear", message: string }}
   */
  execute(rawInput) {
    const trimmed = rawInput.trim();
    const [commandName = ""] = trimmed.split(/\s+/);
    const cmd = commandName.toLowerCase();

    switch (cmd) {
      case "help":
        return {
          status: "ok",
          message: [
            "Available local commands:",
            "  help      Show available commands",
            "  greet     Display local time-based and alternative greetings",
            "  settings  Open the Personalisation & Settings drawer",
            "  status    Show PIVOT runtime and architecture readiness",
            "  history   List commands entered during this session",
            "  clear     Clear the terminal output",
            "",
            "Any other command returns a safe placeholder response (OS execution is scheduled for future phases).",
          ].join("\n"),
        };

      case "greet": {
        const cfg = this.context.getGreetingConfig?.();
        return {
          status: "ok",
          message: [
            `Time greeting: ${getTimeGreeting(new Date(), cfg)}`,
            `Contextual salutation: ${getContextualSalutation(undefined, cfg)}`,
            `Alternative greetings: ${getAlternativeGreetings().join(", ")}`,
          ].join("\n"),
        };
      }

      case "settings":
        if (this.context.openSettings) {
          this.context.openSettings();
          return {
            status: "ok",
            message: "Opened Personalisation & Settings drawer.",
          };
        }
        return {
          status: "placeholder",
          message: "Settings drawer is unavailable in this context.",
        };

      case "status": {
        const meta = this.context.getMetadata();
        const floating = this.context.getFloatingStatus?.();
        const floatingLine = floating
          ? `Floating bar: ${floating.shortcut} (${floating.registered ? "active" : "unavailable"})`
          : "Floating bar: unavailable in browser preview";
        return {
          status: "ok",
          message: [
            `Application: ${meta.name} v${meta.version}`,
            `Stage: ${meta.phase}`,
            floatingLine,
            "Execution mode: Local UI shell only (no OS execution enabled)",
            `Reserved modules: ${FUTURE_CAPABILITIES.join(", ")}`,
          ].join("\n"),
        };
      }

      case "history": {
        const entries = this.context.history.list();
        if (entries.length === 0) {
          return { status: "ok", message: "No commands recorded in this session yet." };
        }
        return {
          status: "ok",
          message: entries.map((item, idx) => `${idx + 1}. ${item}`).join("\n"),
        };
      }

      case "clear":
        this.context.clearOutput();
        return { status: "clear", message: "" };

      default:
        return {
          status: "placeholder",
          message: `Command "${trimmed}" received.\nBrowser preview mode — run inside the PIVOT desktop app for the Rust Phase 4 command engine.`,
        };
    }
  }
}
