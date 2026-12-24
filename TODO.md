# PIVOT — Task List

## Completed
- [x] Phase 1: Tauri 2 foundation, greeting system, terminal interface (`v0.1.0`)
- [x] Phase 2: Customisation engine, Settings drawer, atomic local JSON persistence (`v0.2.0`)
- [x] Phase 3: Floating command bar, `Ctrl+Shift+Space` global shortcut, sample suggestions (`v0.3.0`)
- [x] Retro-Futuristic Redesign: Normal (`#F0E8C5`) & Dark (`#171817`) modes, custom `AAYUSHHED` SVG wordmark, black browser-inspired top header, 10-icon monochrome sidebar, `500 × 145px` floating command widget
- [x] Phase 4 — Command Engine (`D4.1–D4.7`, `v0.4.0`): Parser/AST/Errors, Registry & Aliases, Resolver, Safe Execution Engine & Result Handler, Sequential Multi-Command Processor, Permission & Confirmation Manager, IPC/UI Integration + registry-backed suggestions
- [x] Phase 5 — Navigation & Launcher (`D5.1–D5.2`, `v0.5.0`):
  - [x] Safe Directory Navigation (`directories.rs`): `/downloads`, `/desktop`, `/documents` (`/docs`) via `%WINDIR%\explorer.exe`
  - [x] Allowlisted Application Launcher (`launcher.rs`): `>chrome`, `>notepad`, `>calculator`, `>vscode`, `>youtube` (`whatsapp` stays `Registered`)
- [x] Gap Fix Pass (`v0.5.0`): Interactive `ConfirmationManager` IPC (`confirm_pending_command`, `cancel_pending_command`) + inline `[CONFIRM]`/`[CANCEL]` terminal buttons + doc/comment cleanup
- [x] Phase 4/5 Hardening Pass (`v0.5.0`): Segment-scoped multi-command confirmation resume (no replay/bypass), non-sequential expiring bounded confirmation tokens (`120s` TTL, max `32`), floating widget `[CONFIRM]`/`[CANCEL]` buttons, `segments[].ui_action` routing, shared `DEFAULT_UTILITY_IDS`, stale doc cleanup, committed `npm test` (`tests/frontend.test.js`, 8/8 passing), `74/74` Rust tests passing
- [x] Phase 4 Final Security Hardening (`v0.5.0`): 256-bit OS CSPRNG tokens (`getrandom = "0.4"` from existing `Cargo.lock`), fail-closed `permissions`/`confirmations` mutex handling, window-bound confirmation tokens & command-ID resume verification, frontend `try/catch` button recovery & duplicate-click guard (`executeConfirmationAction`), `planResultRendering()` (`clear + help` / resumed summary), floating `ShowGreeting` display (`79/79` Rust tests, `10/10` Node tests passing, `pivot.exe` rebuilt & launch/shutdown verified)

## Remaining (Interactive Desktop Verification & Optional Improvements)
- [ ] Run `pivot.exe` (`v0.5.0`) and verify live navigation/launches from main terminal and floating widget: `/downloads`, `/desktop`, `/documents`, `>chrome`, `>notepad`, `>calculator`, `>vscode`, `chrome + youtube`, `>whatsapp` (`UNAVAILABLE`), `>chrom` (suggests `>chrome`)
- [ ] Verify cross-window history sync (submit in floating widget → appears in main `history` view) and floating-triggered multi-command UI actions (e.g., `help + clear`)
- [ ] Verify Normal/Dark themes, `AAYUSHHED` SVG wordmark, `%APPDATA%` persistence across restart, `Ctrl+Shift+Space`, `Escape` hide, `↑`/`↓`/`Tab`/`Enter`, and click-outside hide
- [ ] Attach reference image if fine-tuning visual proportions is desired
- [ ] Optional: initialize Git repository (`git init`) for version history and rollback safety
- [ ] Optional: expose runtime `PermissionManager` policy UI/IPC and main-terminal autocomplete dropdown

## Planned Future Modules (Not Implemented)
- [ ] WhatsApp Desktop Store/AppX launch support
- [ ] General file operations (read/create/move/rename/delete with confirmation)
- [ ] Workflows & undo/redo stack
- [ ] AI Assistant provider integration (`ask>`)
- [ ] Bookmarks, screenshot capture, clipboard & volume commands, plugin system
