import { getContextualSalutation, getStartupGreeting } from "./greeting.js";
import { CommandHistory } from "./history.js";
import {
  CommandRouter,
  cancelViaEngine,
  confirmViaEngine,
  executeConfirmationAction,
  executeViaEngine,
  formatEngineResult,
  planResultRendering,
} from "./commandRouter.js";
import { TerminalView } from "./terminal.js";
import { SettingsStore } from "./settingsStore.js";
import { applyAppearance } from "./appearance.js";
import { SettingsPanel } from "./settingsPanel.js";
import { createSignatureWordmark } from "./signature.js";
import { renderSidebar, setActiveSidebarItem, SIDEBAR_SECTIONS } from "./sidebar.js";

const DEFAULT_METADATA = {
  name: "PIVOT",
  version: "0.5.0",
  phase: "Phase 5 — Navigation & Launcher",
};

async function loadFloatingStatus() {
  const invoke = window.__TAURI__?.core?.invoke;
  if (typeof invoke !== "function") {
    return null;
  }
  try {
    return await invoke("get_floating_status");
  } catch {
    return null;
  }
}

async function loadAppMetadata() {
  const invoke = window.__TAURI__?.core?.invoke;
  if (typeof invoke !== "function") {
    return DEFAULT_METADATA;
  }
  try {
    return await invoke("get_app_metadata");
  } catch {
    return DEFAULT_METADATA;
  }
}

function updateThemeChrome(themeId, themeToggleBtn, metaModeBadge) {
  const isDark = themeId === "dark";
  if (themeToggleBtn) {
    themeToggleBtn.textContent = isDark ? "NORMAL" : "DARK";
    themeToggleBtn.title = isDark ? "Switch to Normal Mode" : "Switch to Dark Mode";
  }
  if (metaModeBadge) {
    metaModeBadge.textContent = `THEME: ${isDark ? "DARK" : "NORMAL"}`;
  }
}

async function bootstrap() {
  const signatureSlot = document.getElementById("signature-slot");
  const sidebarEl = document.getElementById("left-sidebar");
  const routeIndicatorEl = document.getElementById("route-indicator");
  const navBackBtn = document.getElementById("nav-back-btn");
  const navFwdBtn = document.getElementById("nav-fwd-btn");
  const navRefreshBtn = document.getElementById("nav-refresh-btn");
  const themeToggleBtn = document.getElementById("theme-toggle-btn");
  const metaModeBadge = document.getElementById("meta-mode-badge");
  const shortcutMetaLine = document.getElementById("shortcut-meta-line");
  const signatureCard = document.getElementById("signature-card");
  const sectionPanel = document.getElementById("section-panel");
  const terminalCard = document.getElementById("terminal-card");
  const salutationEl = document.getElementById("salutation-line");
  const startupGreetingEl = document.getElementById("startup-greeting");
  const versionLabelEl = document.getElementById("version-label");
  const settingsBtn = document.getElementById("settings-toggle-btn");
  const formEl = document.getElementById("command-form");
  const inputEl = document.getElementById("command-input");
  const outputEl = document.getElementById("terminal-output");
  const historyCounterEl = document.getElementById("history-counter");

  if (!salutationEl || !startupGreetingEl || !formEl || !inputEl || !outputEl || !historyCounterEl) {
    return;
  }

  // Mount custom geometric AAYUSHHED wordmark
  if (signatureSlot) {
    signatureSlot.replaceChildren(createSignatureWordmark());
  }

  const store = new SettingsStore();
  await store.load();

  const renderGreetings = (greetingCfg) => {
    salutationEl.textContent = getContextualSalutation(undefined, greetingCfg);
    startupGreetingEl.textContent = getStartupGreeting(greetingCfg);
  };

  applyAppearance(store.settings, store.backgroundImageDataUrl);
  updateThemeChrome(store.settings.theme, themeToggleBtn, metaModeBadge);
  renderGreetings(store.settings.greetings);

  store.subscribe((settings, meta) => {
    applyAppearance(settings, store.backgroundImageDataUrl);
    updateThemeChrome(settings.theme, themeToggleBtn, metaModeBadge);
    if (meta?.section === "greetings" || meta?.section === "reset") {
      renderGreetings(settings.greetings);
    }
  });

  if (themeToggleBtn) {
    themeToggleBtn.addEventListener("click", (event) => {
      event.stopPropagation();
      store.update((draft) => {
        draft.theme = draft.theme === "dark" ? "normal" : "dark";
        const isDark = draft.theme === "dark";
        draft.background.mode = "solid";
        draft.background.solidColor = isDark ? "#171817" : "#f0e8c5";
        draft.background.gradientStart = isDark ? "#1b1d1a" : "#f0e8c5";
        draft.background.gradientEnd = isDark ? "#131413" : "#e6ddb7";
      }, "theme");
    });
  }

  const metadata = await loadAppMetadata();
  const floatingStatus = await loadFloatingStatus();
  if (versionLabelEl) {
    versionLabelEl.textContent = `v${metadata.version}`;
  }
  if (shortcutMetaLine) {
    const label = floatingStatus?.shortcut ? floatingStatus.shortcut.toUpperCase() : "CTRL+SHIFT+SPACE";
    shortcutMetaLine.textContent = `KEY: ${label}`;
  }

  const history = new CommandHistory();
  const terminal = new TerminalView({ outputEl, inputEl, historyCounterEl });
  const notices = [];

  if (floatingStatus) {
    notices.push({
      tag: floatingStatus.registered ? "SHORTCUT · ACTIVE" : "SHORTCUT · ALERT",
      text: floatingStatus.note,
    });
  }
  if (store.warning) {
    notices.push({ tag: "SETTINGS · RECOVERY", text: store.warning });
  }
  notices.push({
    tag: "SYSTEM · READY",
    text: `PIVOT v${metadata.version} loaded in ${store.settings.theme.toUpperCase()} mode.`,
  });

  const settingsPanel = new SettingsPanel({
    store,
    onClose: () => {
      if (sidebarEl) setActiveSidebarItem(sidebarEl, currentSectionId);
      if (routeIndicatorEl) {
        const sec = SIDEBAR_SECTIONS.find((s) => s.id === currentSectionId);
        if (sec) routeIndicatorEl.textContent = sec.route;
      }
      terminal.focusInput();
    },
  });

  if (settingsBtn) {
    settingsBtn.addEventListener("click", (event) => {
      event.stopPropagation();
      settingsPanel.toggle();
    });
  }

  // Sidebar navigation state (with browser-style Back/Forward session history)
  const navStack = ["home"];
  let navIndex = 0;
  let currentSectionId = "home";

  const updateNavButtons = () => {
    if (navBackBtn) navBackBtn.disabled = navIndex <= 0;
    if (navFwdBtn) navFwdBtn.disabled = navIndex >= navStack.length - 1;
  };

  const renderSectionPanel = (section) => {
    if (!sectionPanel) return;
    sectionPanel.replaceChildren();

    const metaBar = document.createElement("div");
    metaBar.className = "card-meta-bar";
    const left = document.createElement("span");
    left.textContent = `SECTION // ${section.label.toUpperCase()}`;
    const right = document.createElement("span");
    right.textContent = section.functional ? "STATUS: ACTIVE" : "STATUS: PLANNED";
    metaBar.append(left, right);

    const body = document.createElement("div");
    body.className = "section-panel-body";

    const title = document.createElement("h2");
    title.className = "section-title";
    title.textContent = section.label;

    const desc = document.createElement("p");
    desc.className = "section-desc";
    desc.textContent = section.description;
    body.append(title, desc);

    if (!section.functional) {
      const badge = document.createElement("span");
      badge.className = "planned-banner";
      badge.textContent = "PLANNED // FUTURE MODULE — NOT IMPLEMENTED YET";
      body.append(badge);
    } else if (section.id === "history") {
      const entries = history.list();
      if (entries.length === 0) {
        const empty = document.createElement("p");
        empty.className = "section-desc";
        empty.textContent = "No commands submitted in this session yet.";
        body.append(empty);
      } else {
        const list = document.createElement("ul");
        list.className = "section-list";
        entries.forEach((cmd, idx) => {
          const li = document.createElement("li");
          li.className = "section-list-item";
          const txt = document.createElement("span");
          txt.textContent = cmd;
          const num = document.createElement("span");
          num.textContent = `#${String(idx + 1).padStart(2, "0")}`;
          li.append(txt, num);
          list.append(li);
        });
        body.append(list);
      }
    } else if (section.id === "notifications") {
      const list = document.createElement("ul");
      list.className = "section-list";
      for (const n of notices) {
        const li = document.createElement("li");
        li.className = "section-list-item";
        const txt = document.createElement("span");
        txt.textContent = n.text;
        const tag = document.createElement("span");
        tag.textContent = n.tag;
        li.append(txt, tag);
        list.append(li);
      }
      body.append(list);
    }

    sectionPanel.append(metaBar, body);
  };

  const navigateTo = (section, { pushHistory = true } = {}) => {
    if (section.id === "settings") {
      if (routeIndicatorEl) routeIndicatorEl.textContent = section.route;
      if (sidebarEl) setActiveSidebarItem(sidebarEl, "settings");
      settingsPanel.open();
      return;
    }

    settingsPanel.close();
    currentSectionId = section.id;
    if (pushHistory && navStack[navIndex] !== section.id) {
      navStack.splice(navIndex + 1);
      navStack.push(section.id);
      navIndex = navStack.length - 1;
    }
    updateNavButtons();

    if (sidebarEl) setActiveSidebarItem(sidebarEl, section.id);
    if (routeIndicatorEl) routeIndicatorEl.textContent = section.route;

    if (signatureCard) signatureCard.hidden = section.id !== "home";
    if (terminalCard) terminalCard.hidden = !(section.id === "home" || section.id === "commands");
    if (sectionPanel) {
      const showPanel = section.id !== "home" && section.id !== "commands";
      sectionPanel.hidden = !showPanel;
      if (showPanel) {
        renderSectionPanel(section);
      }
    }

    if (section.id === "home" || section.id === "commands") {
      terminal.focusInput();
    }
  };

  if (sidebarEl) {
    renderSidebar(sidebarEl, (section) => navigateTo(section));
    setActiveSidebarItem(sidebarEl, "home");
  }
  updateNavButtons();

  if (navBackBtn) {
    navBackBtn.addEventListener("click", (event) => {
      event.stopPropagation();
      if (navIndex > 0) {
        navIndex -= 1;
        const target = SIDEBAR_SECTIONS.find((s) => s.id === navStack[navIndex]);
        if (target) navigateTo(target, { pushHistory: false });
      }
    });
  }

  if (navFwdBtn) {
    navFwdBtn.addEventListener("click", (event) => {
      event.stopPropagation();
      if (navIndex < navStack.length - 1) {
        navIndex += 1;
        const target = SIDEBAR_SECTIONS.find((s) => s.id === navStack[navIndex]);
        if (target) navigateTo(target, { pushHistory: false });
      }
    });
  }

  if (navRefreshBtn) {
    navRefreshBtn.addEventListener("click", (event) => {
      event.stopPropagation();
      renderGreetings(store.settings.greetings);
      if (currentSectionId === "history" || currentSectionId === "notifications") {
        const active = SIDEBAR_SECTIONS.find((s) => s.id === currentSectionId);
        if (active) renderSectionPanel(active);
      }
    });
  }

  const router = new CommandRouter({
    history,
    clearOutput: () => terminal.clearOutput(),
    getMetadata: () => metadata,
    getGreetingConfig: () => store.settings.greetings,
    getFloatingStatus: () => floatingStatus,
    openSettings: () => settingsPanel.open(),
  });

  const shortcutHint = floatingStatus?.registered
    ? ` Press ${floatingStatus.shortcut} to toggle the floating command widget.`
    : "";
  terminal.appendEntry(
    "system",
    `PIVOT v${metadata.version} (${metadata.phase}) ready. Type "help" for registered commands or "settings" for configuration.${shortcutHint}`
  );
  if (floatingStatus && !floatingStatus.registered) {
    terminal.appendEntry("system", floatingStatus.note, { isPlaceholder: true });
  }
  if (store.warning) {
    terminal.appendEntry("system", store.warning, { isPlaceholder: true });
  }
  terminal.focusInput();

  const applyUiAction = (action) => {
    if (!action || typeof action !== "object") return false;
    switch (action.kind) {
      case "clearTerminal":
        terminal.clearOutput();
        return true;
      case "openSettings":
        settingsPanel.open();
        return false;
      case "showGreeting":
        terminal.appendEntry(
          "system",
          `${getContextualSalutation(undefined, store.settings.greetings)}\n${getStartupGreeting(store.settings.greetings)}`,
          { tagLabel: "PIVOT · GREETING" }
        );
        return true;
      case "showHistory": {
        const all = history.list();
        const limit = typeof action.limit === "number" && action.limit > 0 ? action.limit : null;
        const slice = limit ? all.slice(-limit) : all;
        if (slice.length === 0) {
          terminal.appendEntry("system", "No commands recorded in this session yet.", {
            tagLabel: "PIVOT · HISTORY",
          });
        } else {
          const offset = all.length - slice.length;
          terminal.appendEntry(
            "system",
            slice.map((item, idx) => `${offset + idx + 1}. ${item}`).join("\n"),
            { tagLabel: "PIVOT · HISTORY" }
          );
        }
        return true;
      }
      case "showStatus":
      default:
        return false;
    }
  };

  const listen = window.__TAURI__?.event?.listen;
  if (typeof listen === "function") {
    await listen("pivot://command-executed", (event) => {
      const payload = event.payload;
      if (payload?.source === "floating" && typeof payload.input === "string" && payload.input.trim()) {
        history.push(payload.input.trim());
        terminal.updateHistoryCount(history.count());
        if (currentSectionId === "history") {
          const active = SIDEBAR_SECTIONS.find((s) => s.id === "history");
          if (active) renderSectionPanel(active);
        }
      }
    });

    await listen("pivot://ui-action", (event) => {
      applyUiAction(event.payload);
    });
  }

  formEl.addEventListener("submit", async (event) => {
    event.preventDefault();
    const trimmed = inputEl.value.trim();
    if (!trimmed) {
      return;
    }

    terminal.appendEntry("user", trimmed);
    history.push(trimmed);
    terminal.updateHistoryCount(history.count());
    inputEl.value = "";

    const renderEngineResult = (engineResult) => {
      const plan = planResultRendering(engineResult);
      if (plan.clearBefore) {
        applyUiAction({ kind: "clearTerminal" });
      }

      const formatted = formatEngineResult(engineResult);
      const token = engineResult.confirmation?.token;
      const runConfirmAction = (actionFn) => (buttons) =>
        executeConfirmationAction({
          action: actionFn,
          buttons,
          onSuccess: (res) => {
            renderEngineResult(res);
            if (!settingsPanel.isOpen) terminal.focusInput();
          },
          onError: (message) => {
            terminal.appendEntry("system", message, {
              isPlaceholder: true,
              tagLabel: "PIVOT · ERROR",
            });
            if (!settingsPanel.isOpen) terminal.focusInput();
          },
        });

      const entryActions =
        engineResult.status === "needsConfirmation" && token
          ? [
              {
                label: "CONFIRM",
                onClick: runConfirmAction(() => confirmViaEngine(token)),
              },
              {
                label: "CANCEL",
                onClick: runConfirmAction(() => cancelViaEngine(token)),
              },
            ]
          : undefined;

      if (plan.showMessage && formatted.message) {
        terminal.appendEntry("system", formatted.message, {
          isPlaceholder: formatted.isPlaceholder,
          tagLabel: formatted.tagLabel,
          actions: entryActions,
        });
      }
      for (const act of plan.postActions) {
        applyUiAction(act);
      }
      if (plan.clearAfter) {
        applyUiAction({ kind: "clearTerminal" });
      }
    };

    const engineResult = await executeViaEngine(trimmed);
    if (engineResult !== null) {
      renderEngineResult(engineResult);
    } else {
      // Browser-preview fallback when Tauri IPC is unavailable.
      const result = router.execute(trimmed);
      if (result.status !== "clear") {
        terminal.appendEntry("system", result.message, {
          isPlaceholder: result.status === "placeholder",
        });
      }
    }

    if (currentSectionId === "history") {
      const active = SIDEBAR_SECTIONS.find((s) => s.id === "history");
      if (active) renderSectionPanel(active);
    }
    if (!settingsPanel.isOpen) {
      terminal.focusInput();
    }
  });

  inputEl.addEventListener("keydown", (event) => {
    if (event.key === "Escape") {
      event.preventDefault();
      inputEl.value = "";
      history.resetCursor();
      return;
    }

    if (event.key === "ArrowUp") {
      const prev = history.previous();
      if (prev !== null) {
        event.preventDefault();
        inputEl.value = prev;
        inputEl.setSelectionRange(prev.length, prev.length);
      }
      return;
    }

    if (event.key === "ArrowDown") {
      const next = history.next();
      if (next !== null) {
        event.preventDefault();
        inputEl.value = next;
        inputEl.setSelectionRange(next.length, next.length);
      }
    }
  });

  document.addEventListener("keydown", (event) => {
    if (event.key === "Escape" && settingsPanel.isOpen) {
      event.preventDefault();
      settingsPanel.close();
    }
  });

  document.addEventListener("click", (event) => {
    if (settingsPanel.isOpen) return;
    if (event.target instanceof Element && event.target.closest("button, input, select, aside")) {
      return;
    }
    const selection = window.getSelection();
    if (!selection || selection.isCollapsed) {
      if (currentSectionId === "home" || currentSectionId === "commands") {
        terminal.focusInput();
      }
    }
  });
}

bootstrap();
