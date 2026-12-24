import test from "node:test";
import assert from "node:assert/strict";

import {
  CommandRouter,
  cancelViaEngine,
  confirmViaEngine,
  executeConfirmationAction,
  executeViaEngine,
  extractUiActions,
  formatEngineResult,
  planResultRendering,
} from "../src/js/commandRouter.js";
import { CommandHistory } from "../src/js/history.js";
import {
  LocalSampleSuggestionProvider,
  SuggestionNavigator,
  fetchEngineSuggestions,
  formatSuggestionStatusBadge,
} from "../src/js/suggestions.js";
import {
  getAlternativeGreetings,
  getContextualSalutation,
  getStartupGreeting,
  getTimeGreeting,
  getTimePeriod,
} from "../src/js/greeting.js";
import { DEFAULT_SETTINGS, mergeSettings } from "../src/js/settingsStore.js";
import { getTheme, listThemes, resolveThemeId } from "../src/js/themes.js";

function withMockTauriInvoke(impl, fn) {
  const prev = globalThis.window;
  globalThis.window = { __TAURI__: { core: { invoke: impl } } };
  return Promise.resolve()
    .then(fn)
    .finally(() => {
      if (prev === undefined) {
        delete globalThis.window;
      } else {
        globalThis.window = prev;
      }
    });
}

test("commandRouter IPC helpers return null outside Tauri", async () => {
  assert.equal(await executeViaEngine("help"), null);
  assert.equal(await confirmViaEngine("cfm-abc"), null);
  assert.equal(await cancelViaEngine("cfm-abc"), null);
  assert.equal(await fetchEngineSuggestions(">chr", 5), null);
});

test("commandRouter IPC helpers pass expected commands and payloads", async () => {
  const calls = [];
  await withMockTauriInvoke(
    async (cmd, args) => {
      calls.push({ cmd, args });
      return { status: "success", cmd };
    },
    async () => {
      await executeViaEngine("help + status");
      await confirmViaEngine("cfm-123");
      await cancelViaEngine("cfm-456");
      await fetchEngineSuggestions("/d", 4);
    }
  );

  assert.deepEqual(calls, [
    { cmd: "execute_command", args: { input: "help + status" } },
    { cmd: "confirm_pending_command", args: { token: "cfm-123" } },
    { cmd: "cancel_pending_command", args: { token: "cfm-456" } },
    { cmd: "get_command_suggestions", args: { query: "/d", limit: 4 } },
  ]);
});

test("formatEngineResult maps all statuses truthfully", () => {
  assert.equal(formatEngineResult(null).tagLabel, "PIVOT · ERROR");

  const ok = formatEngineResult({ status: "success", message: "Done." });
  assert.equal(ok.tagLabel, "PIVOT · OK");
  assert.equal(ok.isPlaceholder, false);
  assert.equal(ok.message, "Done.");

  const confirm = formatEngineResult({
    status: "needsConfirmation",
    message: "Explicit confirmation required.",
  });
  assert.equal(confirm.tagLabel, "PIVOT · CONFIRM");
  assert.equal(confirm.isPlaceholder, true);

  const cancelled = formatEngineResult({ status: "cancelled", message: "Cancelled." });
  assert.equal(cancelled.tagLabel, "PIVOT · CANCELLED");
  assert.equal(cancelled.isPlaceholder, true);

  const unavail = formatEngineResult({
    status: "error",
    message: "Not enabled.",
    error: { kind: "commandUnavailable" },
  });
  assert.equal(unavail.tagLabel, "PIVOT · UNAVAILABLE");

  const withHints = formatEngineResult({
    status: "error",
    message: "Unknown command.",
    suggestions: [{ trigger: ">chrome" }, { trigger: ">calculator" }],
  });
  assert.match(withHints.message, /Suggestions: >chrome, >calculator/);
});

test("CommandRouter handles local preview commands safely", () => {
  const history = new CommandHistory();
  history.push("help");
  let cleared = false;
  let openedSettings = false;

  const router = new CommandRouter({
    history,
    clearOutput: () => {
      cleared = true;
    },
    getMetadata: () => ({ name: "PIVOT", version: "0.5.0", phase: "Phase 5" }),
    openSettings: () => {
      openedSettings = true;
    },
  });

  assert.equal(router.execute("help").status, "ok");
  assert.match(router.execute("greet").message, /Alternative greetings:/);
  assert.match(router.execute("status").message, /PIVOT v0\.5\.0/);
  assert.match(router.execute("history").message, /1\. help/);
  assert.equal(router.execute("settings").status, "ok");
  assert.equal(openedSettings, true);
  assert.equal(router.execute("clear").status, "clear");
  assert.equal(cleared, true);
  assert.equal(router.execute(">chrome").status, "placeholder");
});

test("CommandHistory trims, deduplicates consecutive entries, and navigates", () => {
  const history = new CommandHistory();
  assert.equal(history.previous(), null);
  assert.equal(history.next(), null);

  history.push("  help  ");
  history.push("help");
  history.push("   ");
  history.push("status");
  assert.equal(history.count(), 2);
  assert.deepEqual(history.list(), ["help", "status"]);

  assert.equal(history.previous(), "status");
  assert.equal(history.previous(), "help");
  assert.equal(history.previous(), "help");
  assert.equal(history.next(), "status");
  assert.equal(history.next(), "");

  history.previous();
  history.resetCursor();
  assert.equal(history.previous(), "status");
});

test("suggestions provider, badges, and navigator behave consistently", () => {
  const provider = new LocalSampleSuggestionProvider();
  const chromeHits = provider.getSuggestions(">chr", 5);
  assert.equal(chromeHits[0].text, ">chrome");

  assert.equal(formatSuggestionStatusBadge({ isSample: true, status: "available" }), "SAMPLE");
  assert.equal(formatSuggestionStatusBadge({ status: "available" }), "AVAIL");
  assert.equal(formatSuggestionStatusBadge({ status: "registered" }), "REG");
  assert.equal(formatSuggestionStatusBadge({ status: "planned" }), "PLAN");
  assert.equal(formatSuggestionStatusBadge({ status: "disabled" }), "OFF");

  const nav = new SuggestionNavigator();
  assert.equal(nav.moveDown(), -1);
  assert.equal(nav.getActive(), null);

  nav.setItems(provider.getSuggestions("", 3));
  assert.equal(nav.activeIndex, 0);
  assert.equal(nav.moveUp(), 2);
  assert.equal(nav.moveDown(), 0);
  nav.clearActive();
  assert.equal(nav.getActive(), null);
});

test("greeting helpers respect local clock, styles, and deterministic rolls", () => {
  assert.equal(getTimePeriod(new Date(2026, 0, 1, 8, 0)), "morning");
  assert.equal(getTimePeriod(new Date(2026, 0, 1, 14, 0)), "afternoon");
  assert.equal(getTimePeriod(new Date(2026, 0, 1, 19, 0)), "evening");
  assert.equal(getTimePeriod(new Date(2026, 0, 1, 23, 0)), "night");

  assert.equal(
    getStartupGreeting({ displayName: "Aayush", style: "default" }),
    "Hello Aayush, what can I do for you today?"
  );
  assert.equal(
    getTimeGreeting(new Date(2026, 0, 1, 9, 0), { displayName: "Aayush" }),
    "Good morning, Aayush."
  );

  const alt = getContextualSalutation(
    0.01,
    { displayName: "Aayush", alternativeEnabled: true, alternativeFrequency: 50 },
    new Date(2026, 0, 1, 9, 0),
    0.5
  );
  assert.equal(alt, `${getAlternativeGreetings()[2]}, Aayush.`);
});

test("mergeSettings and theme helpers sanitize legacy and invalid inputs", () => {
  assert.equal(listThemes().length, 2);
  assert.equal(resolveThemeId("cyberpunk"), "dark");
  assert.equal(resolveThemeId("nonexistent"), "normal");
  assert.equal(getTheme("midnight").id, "dark");

  const merged = mergeSettings({
    theme: "aurora",
    background: { mode: "video", solidColor: "bad", gradientAngle: 999, intensity: -5 },
    typography: { fontSize: 99, fontWeight: 123, uiFont: "   " },
    window: { effect: "invalid", surfaceOpacity: 10 },
    greetings: { displayName: "   ", alternativeFrequency: 200, style: "weird" },
  });

  assert.equal(merged.theme, "dark");
  assert.equal(merged.background.mode, "solid");
  assert.equal(merged.background.solidColor, DEFAULT_SETTINGS.background.solidColor);
  assert.equal(merged.background.gradientAngle, 359);
  assert.equal(merged.background.intensity, 0);
  assert.equal(merged.typography.fontSize, 18);
  assert.equal(merged.typography.fontWeight, DEFAULT_SETTINGS.typography.fontWeight);
  assert.equal(merged.window.effect, "none");
  assert.equal(merged.window.surfaceOpacity, 45);
  assert.equal(merged.greetings.displayName, "Aayushhed");
  assert.equal(merged.greetings.alternativeFrequency, 100);
  assert.equal(merged.greetings.style, "default");
});

test("executeConfirmationAction handles IPC rejection, null response, and duplicate clicks", async () => {
  // Rejection re-enables buttons and reports error.
  const btns1 = [{ disabled: false }, { disabled: false }];
  let errMsg = "";
  let okCalled = false;
  await executeConfirmationAction({
    action: async () => {
      throw new Error("IPC transport offline");
    },
    buttons: btns1,
    onSuccess: () => {
      okCalled = true;
    },
    onError: (msg) => {
      errMsg = msg;
    },
  });
  assert.equal(okCalled, false);
  assert.match(errMsg, /IPC transport offline/);
  assert.equal(btns1[0].disabled, false);
  assert.equal(btns1[1].disabled, false);

  // Null response re-enables buttons.
  const btns2 = [{ disabled: false }, { disabled: false }];
  let nullErr = "";
  await executeConfirmationAction({
    action: async () => null,
    buttons: btns2,
    onSuccess: () => {},
    onError: (msg) => {
      nullErr = msg;
    },
  });
  assert.match(nullErr, /No response received/);
  assert.equal(btns2[0].disabled, false);
  assert.equal(btns2[1].disabled, false);

  // Success keeps buttons disabled and blocks duplicate calls.
  const btns3 = [{ disabled: false }, { disabled: false }];
  let invocations = 0;
  let successPayload = null;
  await executeConfirmationAction({
    action: async () => {
      invocations += 1;
      return { status: "success" };
    },
    buttons: btns3,
    onSuccess: (res) => {
      successPayload = res;
    },
    onError: () => {},
  });
  assert.equal(invocations, 1);
  assert.deepEqual(successPayload, { status: "success" });
  assert.equal(btns3[0].disabled, true);
  assert.equal(btns3[1].disabled, true);

  await executeConfirmationAction({
    action: async () => {
      invocations += 1;
      return { status: "success" };
    },
    buttons: btns3,
    onSuccess: () => {},
    onError: () => {},
  });
  assert.equal(invocations, 1);
});

test("extractUiActions and planResultRendering handle clear and multi-command ordering", () => {
  assert.deepEqual(
    planResultRendering({ status: "success", uiAction: { kind: "clearTerminal" }, segments: [] }),
    { clearBefore: true, clearAfter: false, showMessage: false, postActions: [] }
  );

  // `clear + help`: clear first, then display summary and ignore showStatus.
  const clearThenHelp = {
    status: "success",
    segments: [
      { uiAction: { kind: "clearTerminal" }, message: "" },
      { uiAction: { kind: "showStatus" }, message: "status" },
    ],
  };
  assert.deepEqual(planResultRendering(clearThenHelp), {
    clearBefore: true,
    clearAfter: false,
    showMessage: true,
    postActions: [],
  });

  // Unresumed `help + clear`: clear after.
  const helpThenClear = {
    status: "success",
    segments: [
      { uiAction: null, message: "Registered commands" },
      { uiAction: { kind: "clearTerminal" }, message: "" },
    ],
  };
  assert.deepEqual(planResultRendering(helpThenClear), {
    clearBefore: false,
    clearAfter: true,
    showMessage: false,
    postActions: [],
  });

  // Resumed multi-command with `clear`: clear before so summary remains visible.
  const resumedClear = {
    status: "success",
    segments: [
      { uiAction: null, message: "Already executed prior to confirmation." },
      { uiAction: { kind: "clearTerminal" }, message: "" },
    ],
  };
  assert.deepEqual(planResultRendering(resumedClear), {
    clearBefore: true,
    clearAfter: false,
    showMessage: true,
    postActions: [],
  });

  // Errors / confirmations never clear output.
  assert.deepEqual(
    planResultRendering({
      status: "needsConfirmation",
      uiAction: { kind: "clearTerminal" },
      segments: [],
    }),
    { clearBefore: false, clearAfter: false, showMessage: true, postActions: [] }
  );

  assert.equal(extractUiActions(clearThenHelp).length, 2);
});
