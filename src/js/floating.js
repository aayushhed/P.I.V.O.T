import { SettingsStore, mergeSettings } from "./settingsStore.js";
import { applyAppearance } from "./appearance.js";
import {
  LocalSampleSuggestionProvider,
  SuggestionNavigator,
  fetchEngineSuggestions,
  formatSuggestionStatusBadge,
} from "./suggestions.js";
import {
  cancelViaEngine,
  confirmViaEngine,
  executeConfirmationAction,
  executeViaEngine,
  extractUiActions,
  formatEngineResult,
} from "./commandRouter.js";
import { getContextualSalutation, getStartupGreeting } from "./greeting.js";
import { createSignatureWordmark } from "./signature.js";

const MIN_WINDOW_HEIGHT = 145;
const MAX_WINDOW_HEIGHT = 410;
const VERTICAL_PADDING = 18;

function getInvoke() {
  const fn = globalThis.window?.__TAURI__?.core?.invoke;
  return typeof fn === "function" ? fn : null;
}

function getListen() {
  const fn = globalThis.window?.__TAURI__?.event?.listen;
  return typeof fn === "function" ? fn : null;
}

async function syncWindowHeight(cardEl, hasExpandedContent) {
  const invoke = getInvoke();
  if (!invoke || !cardEl) return;
  const desired = hasExpandedContent
    ? Math.min(MAX_WINDOW_HEIGHT, Math.max(MIN_WINDOW_HEIGHT, Math.ceil(cardEl.scrollHeight + VERTICAL_PADDING)))
    : MIN_WINDOW_HEIGHT;
  try {
    await invoke("resize_floating_bar", { height: desired });
  } catch {
    // Non-fatal outside Tauri or if window is unavailable.
  }
}

async function hideFloatingBar() {
  const invoke = getInvoke();
  if (!invoke) return;
  try {
    await invoke("hide_floating_bar");
  } catch {
    // Ignore hide errors during teardown.
  }
}

async function bootstrap() {
  const signatureSlot = document.getElementById("floating-signature-slot");
  const statusTextEl = document.getElementById("floating-status-text");
  const hotkeyLabelEl = document.getElementById("floating-hotkey-label");
  const cardEl = document.getElementById("floating-card");
  const formEl = document.getElementById("floating-form");
  const inputEl = document.getElementById("floating-input");
  const listEl = document.getElementById("suggestion-list");
  const feedbackEl = document.getElementById("floating-feedback");

  if (!cardEl || !formEl || !inputEl || !listEl || !feedbackEl) {
    return;
  }

  if (signatureSlot) {
    signatureSlot.replaceChildren(
      createSignatureWordmark({ className: "aayushhed-wordmark-compact", compact: true })
    );
  }

  const store = new SettingsStore();
  await store.load();
  applyAppearance(store.settings, null);
  if (hotkeyLabelEl) {
    hotkeyLabelEl.textContent = (store.settings.shortcut.floatingBar || "CTRL+SHIFT+SPACE").toUpperCase();
  }

  const provider = new LocalSampleSuggestionProvider();
  const navigator = new SuggestionNavigator();
  let userNavigatedSuggestions = false;

  const setStatus = (label) => {
    if (statusTextEl) statusTextEl.textContent = label;
  };

  const focusInput = () => {
    requestAnimationFrame(() => {
      inputEl.focus();
      const len = inputEl.value.length;
      inputEl.setSelectionRange(len, len);
    });
  };

  const replayEntrance = () => {
    cardEl.classList.remove("is-entering");
    void cardEl.offsetWidth;
    cardEl.classList.add("is-entering");
  };

  const showFeedback = (message) => {
    feedbackEl.textContent = message;
    feedbackEl.hidden = false;
    setStatus("PREVIEW");
    void syncWindowHeight(cardEl, true);
  };

  const hideFeedback = () => {
    if (!feedbackEl.hidden) {
      feedbackEl.hidden = true;
      feedbackEl.replaceChildren();
      setStatus("READY");
    }
  };

  const renderEngineFeedback = (engineResult, fallbackText = "") => {
    const formatted = formatEngineResult(engineResult);
    const badge =
      engineResult.status === "success"
        ? "OK"
        : engineResult.status === "needsConfirmation"
          ? "CONFIRM"
          : engineResult.status === "cancelled"
            ? "CANCEL"
            : "ERROR";

    let displayMessage = formatted.message || `${badge}: ${fallbackText}`;
    if (engineResult.status === "success") {
      const uiActions = extractUiActions(engineResult);
      const hasGreeting = uiActions.some((act) => act.kind === "showGreeting");
      if (hasGreeting) {
        const greetingText = `${getContextualSalutation(undefined, store.settings.greetings)}\n${getStartupGreeting(store.settings.greetings)}`;
        const isSingleGreet =
          !Array.isArray(engineResult.segments) || engineResult.segments.length === 0;
        displayMessage = isSingleGreet
          ? greetingText
          : `${displayMessage}\n\n${greetingText}`;
      }
    }

    feedbackEl.replaceChildren();

    const textEl = document.createElement("div");
    textEl.className = "floating-feedback-text";
    textEl.textContent = displayMessage;
    feedbackEl.append(textEl);

    const token = engineResult.confirmation?.token;
    if (engineResult.status === "needsConfirmation" && token) {
      const actionBar = document.createElement("div");
      actionBar.className = "floating-feedback-actions";
      const errorEl = document.createElement("div");
      errorEl.className = "floating-feedback-text";
      errorEl.hidden = true;
      const buttons = [];

      const createActionBtn = (label, handler) => {
        const btn = document.createElement("button");
        btn.type = "button";
        btn.className = "floating-action-btn";
        btn.textContent = label;
        btn.addEventListener("mousedown", (event) => {
          event.preventDefault();
        });
        btn.addEventListener("click", async () => {
          errorEl.hidden = true;
          await executeConfirmationAction({
            action: handler,
            buttons,
            onSuccess: (nextResult) => {
              renderEngineFeedback(nextResult, fallbackText);
              focusInput();
            },
            onError: (message) => {
              errorEl.textContent = message;
              errorEl.hidden = false;
              setStatus("ERROR");
              void syncWindowHeight(cardEl, true);
              focusInput();
            },
          });
        });
        buttons.push(btn);
        return btn;
      };

      actionBar.append(
        createActionBtn("CONFIRM", () => confirmViaEngine(token)),
        createActionBtn("CANCEL", () => cancelViaEngine(token))
      );
      feedbackEl.append(actionBar, errorEl);
    }

    feedbackEl.hidden = false;
    setStatus(badge);
    void syncWindowHeight(cardEl, true);
  };

  const renderSuggestions = async (query) => {
    const trimmed = String(query ?? "").trim();
    userNavigatedSuggestions = false;
    listEl.replaceChildren();

    if (!trimmed) {
      navigator.setItems([]);
      listEl.hidden = true;
      void syncWindowHeight(cardEl, !feedbackEl.hidden);
      return;
    }

    const remoteItems = await fetchEngineSuggestions(trimmed, 5);
    const items = remoteItems ?? provider.getSuggestions(trimmed, 5);
    // Guard against stale async responses after the user kept typing.
    if (inputEl.value.trim() !== trimmed) {
      return;
    }

    navigator.setItems(items);
    listEl.hidden = false;

    if (items.length === 0) {
      const empty = document.createElement("li");
      empty.className = "suggestion-empty";
      empty.textContent = "NO MATCHING REGISTERED COMMANDS.";
      listEl.append(empty);
      void syncWindowHeight(cardEl, true);
      return;
    }

    items.forEach((item, index) => {
      const li = document.createElement("li");
      li.className = "suggestion-item";
      li.setAttribute("role", "option");
      li.setAttribute("aria-selected", index === navigator.activeIndex ? "true" : "false");
      if (index === navigator.activeIndex) {
        li.classList.add("active");
      }

      const cat = document.createElement("span");
      cat.className = "suggestion-cat";
      cat.textContent = item.category;

      const textGroup = document.createElement("div");
      textGroup.className = "suggestion-text-group";

      const label = document.createElement("span");
      label.className = "suggestion-label";
      label.textContent = item.label;

      const desc = document.createElement("span");
      desc.className = "suggestion-desc";
      desc.textContent = item.description;

      textGroup.append(label, desc);

      const badge = document.createElement("span");
      badge.className = "suggestion-sample-tag";
      badge.textContent = formatSuggestionStatusBadge(item);

      li.append(cat, textGroup, badge);

      li.addEventListener("mousedown", (event) => {
        event.preventDefault();
      });

      li.addEventListener("click", () => {
        inputEl.value = item.text;
        hideFeedback();
        void renderSuggestions(item.text);
        focusInput();
      });

      listEl.append(li);
    });

    void syncWindowHeight(cardEl, true);
  };

  const updateActiveClasses = () => {
    const nodes = listEl.querySelectorAll(".suggestion-item");
    nodes.forEach((node, idx) => {
      const isActive = idx === navigator.activeIndex;
      node.classList.toggle("active", isActive);
      node.setAttribute("aria-selected", isActive ? "true" : "false");
      if (isActive) {
        node.scrollIntoView({ block: "nearest" });
      }
    });
  };

  inputEl.addEventListener("input", () => {
    hideFeedback();
    renderSuggestions(inputEl.value);
  });

  inputEl.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      event.preventDefault();
      void hideFloatingBar();
      return;
    }

    if (event.key === "ArrowDown" && !listEl.hidden) {
      event.preventDefault();
      navigator.moveDown();
      userNavigatedSuggestions = true;
      updateActiveClasses();
      return;
    }

    if (event.key === "ArrowUp" && !listEl.hidden) {
      event.preventDefault();
      navigator.moveUp();
      userNavigatedSuggestions = true;
      updateActiveClasses();
      return;
    }

    if (event.key === "Tab" && !listEl.hidden) {
      const active = navigator.getActive();
      if (active) {
        event.preventDefault();
        inputEl.value = active.text;
        hideFeedback();
        renderSuggestions(active.text);
        focusInput();
      }
    }
  });

  formEl.addEventListener("submit", async (event) => {
    event.preventDefault();
    const active = navigator.getActive();
    const submitted = userNavigatedSuggestions && active ? active.text : inputEl.value.trim();
    if (!submitted) {
      return;
    }

    if (userNavigatedSuggestions && active) {
      inputEl.value = active.text;
    }

    const engineResult = await executeViaEngine(submitted);
    if (engineResult !== null) {
      renderEngineFeedback(engineResult, submitted);
    } else {
      showFeedback(
        `PREVIEW: "${submitted}"\nRun inside the PIVOT desktop app for the Rust command engine.`
      );
    }
    focusInput();
  });

  const listen = getListen();
  if (listen) {
    await listen("pivot://floating-shown", () => {
      replayEntrance();
      renderSuggestions(inputEl.value);
      focusInput();
    });

    await listen("pivot://settings-updated", (event) => {
      const next = mergeSettings(event.payload);
      store.settings = next;
      applyAppearance(next, null);
      if (hotkeyLabelEl) {
        hotkeyLabelEl.textContent = (next.shortcut.floatingBar || "CTRL+SHIFT+SPACE").toUpperCase();
      }
    });
  }

  renderSuggestions(inputEl.value);
  focusInput();
}

bootstrap();
