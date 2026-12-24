# PIVOT — Project Specification

**P.I.V.O.T.** (*Personal Interface for Versatile Operations & Tasks*) is a lightweight, extensible Windows 11 desktop command-centre application (`v0.5.0`).

## 1. Visual Direction (Retro-Futuristic)

- **Top Header:** Black browser-inspired top bar with minimal navigation controls (`←`, `→`, `↻`), central `PIVOT // pivot://...` identity/address bar, **Normal/Dark** theme toggle, and `CONFIG` button.
- **Left Sidebar:** Narrow vertical monochrome icon rail (`52px`) covering 10 sections (**Home**, **Commands**, **History**, **Notifications**, **Settings** functional; **Applications**, **Files**, **Workflows**, **AI Assistant**, **Bookmarks** planned).
- **AAYUSHHED Signature:** Custom slanted, geometric, outlined/engraved inline SVG wordmark (`src/js/signature.js`).
- **Themes:** **Normal Mode** (`#F0E8C5`, default) and **Dark Mode** (`#171817`), live-synced across main window, Settings drawer, and floating command widget (`500 × 145px` collapsed, expanding vertically up to `410px`), persisted locally in `%APPDATA%\com.pivot.desktop\settings.json`.

## 2. Phase 4 — Command Engine Architecture (`v0.4.0`)

Core command-processing lives in Rust (`src-tauri/src/command_engine/`) with zero extra Cargo dependencies (`std` + `serde`/`serde_json`), zero arbitrary shell execution, and no SQLite database:

| Milestone | Status | Module(s) | Scope |
| :--- | :--- | :--- | :--- |
| **D4.1 — Parser, AST & Errors** | `TESTED` | `ast.rs`, `errors.rs`, `parser.rs` | Prefix parsing (`>`, `/`, `ask>`, future prefixes, utility words), quote-aware args, `+` multi-command splitting, `ParsedCommand` AST, 9 `CommandErrorKind` variants. |
| **D4.2 — Command Registry & Aliases** | `TESTED` | `registry.rs` | Command metadata, statuses (`Available`, `Registered`, `Planned`, `Disabled`), `PermissionLevel`, atomic registration, alias manager. |
| **D4.3 — Command Resolver** | `TESTED` | `resolver.rs` | Exact ID / alias matching, category safety, status gating, ambiguity detection, non-executing suggestion hints. |
| **D4.4 — Execution Engine & Result** | `TESTED` | `executor.rs`, `result.rs` | Explicit registered handler map (6 utility, 3 directory, 5 allowlisted app handlers), `UiAction` descriptors, argument validation. |
| **D4.5 — Multi-Command Processor** | `TESTED` | `executor.rs` | Pre-flight validation + sequential execution, stops on first error/confirmation/cancel, segment-scoped confirmation resume (no prior replay), per-segment `SegmentResult` reporting. |
| **D4.6 — Permissions & Confirmations** | `TESTED` | `permissions.rs`, `mod.rs` | `PermissionManager` (policy gates, denylist, confirmation overrides, fail-closed poisoned-mutex handling) & `ConfirmationManager` (256-bit OS CSPRNG tokens via `getrandom 0.4`, single-use, `120s` TTL, max `32`, window-bound, command-ID-verified on resume). |
| **D4.7 — Frontend & IPC Integration** | `TESTED` | `suggestions.rs`, `mod.rs`, `commands/mod.rs`, `src/js/*`, `tests/frontend.test.js` | Shared `CommandEngineState` over Tauri IPC, inline `[CONFIRM]`/`[CANCEL]` buttons in both main & floating windows with `try/catch` error recovery & duplicate-click guards, `planResultRendering()` (`clear + help` / resumed summary), floating `ShowGreeting` rendering, live cross-window history & `segments[].ui_action` routing, `npm test` (`10/10` passing). |

## 3. Tauri IPC Surface

- Metadata & Engine: `get_app_metadata`, `execute_command`, `confirm_pending_command`, `cancel_pending_command`, `get_command_suggestions`, `list_registered_commands`.
- Settings & Appearance: `load_settings`, `save_settings`, `reset_settings`, `apply_window_effects`, `save_background_image`, `load_background_image`, `clear_background_image`.
- Floating Widget: `get_floating_status`, `show_floating_bar`, `hide_floating_bar`, `toggle_floating_bar`, `resize_floating_bar`.

## 4. Security Policy

- Zero arbitrary shell execution (`cmd`, `powershell`, `eval`, unvalidated process spawns).
- Only explicitly allowlisted Phase 5 directory openings (`explorer.exe`) and application launches (`chrome`, `notepad`, `calc`, `vscode`, `youtube`) are active; no general file mutation or AI calls are enabled yet.
- Explicit registered handlers only, strict category/permission validation, fail-closed `permissions`/`confirmations` mutex handling (no fallback to default policy), 256-bit OS CSPRNG confirmation tokens (`getrandom = "0.4"`, already in `Cargo.lock` at `0.4.4`), single-use expiring (`120s` TTL, max `32`), window-bound (`origin_window`), command-ID-verified on resume, no database/API keys on frontend, minimal `core:default` capabilities.

## 5. Phase 5 — Directory Navigation & Application Launcher

- **D5.1 — Directory Navigation (`TESTED`):** `command_engine/directories.rs` resolves `Downloads`, `Desktop`, and `Documents` dynamically via `%USERPROFILE%`, validates optional relative subfolders against traversal/absolute/null-byte attacks, strips Windows `\\?\` verbatim prefixes, and opens validated directories directly via `%WINDIR%\explorer.exe` (no shell).
- **D5.2 — Allowlisted Application Launcher (`TESTED`):** `command_engine/launcher.rs` resolves dynamic candidate paths for `chrome.exe`, `notepad.exe`, `calc.exe`, `Code.exe`, and `youtube` (via validated Chrome HTTPS URL). Strictly blocks flags (`-...`), null bytes, non-http/https Chrome URLs, and nonexistent file/folder args. `whatsapp` remains `Registered` until an executable path is verified.

## 6. Future Phases (Not Implemented)

Safe file operations, workflows/undo-redo, AI assistant provider integration, bookmarks, screenshot capture, and plugin system.
