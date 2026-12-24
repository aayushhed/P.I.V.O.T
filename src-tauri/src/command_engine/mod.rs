pub mod ast;
pub mod directories;
pub mod errors;
pub mod executor;
pub mod launcher;
pub mod parser;
pub mod permissions;
pub mod registry;
pub mod resolver;
pub mod result;
pub mod suggestions;

use errors::{CommandError, CommandErrorKind};
use executor::{ExecutionContext, ExecutionEngine};
use parser::parse_command;
use permissions::{ConfirmationManager, PermissionManager, TokenConsumeError};
use registry::CommandRegistry;
use resolver::{resolve_command, ResolvedCommand};
use result::ResultStatus;
use suggestions::suggest_commands;
pub use registry::CommandDefinition;
pub use result::{CommandResult, UiAction};
pub use suggestions::EngineSuggestion;

use std::sync::Mutex;

/// Thread-safe Tauri managed state housing PIVOT's shared command engine.
/// Used identically by both the main terminal and the floating command widget.
pub struct CommandEngineState {
    registry: CommandRegistry,
    executor: ExecutionEngine,
    permissions: Mutex<PermissionManager>,
    confirmations: Mutex<ConfirmationManager>,
}

impl Default for CommandEngineState {
    fn default() -> Self {
        Self {
            registry: CommandRegistry::with_defaults(),
            executor: ExecutionEngine::with_default_handlers(),
            permissions: Mutex::new(PermissionManager::default()),
            confirmations: Mutex::new(ConfirmationManager::new()),
        }
    }
}

fn verify_expected_command_id(
    resolved: &ResolvedCommand,
    segment_index: Option<usize>,
    expected_command_id: &str,
    raw: &str,
) -> Result<(), CommandError> {
    let target = expected_command_id.trim().to_ascii_lowercase();
    let actual = match (resolved, segment_index) {
        (ResolvedCommand::Command { definition, .. }, None) => Some(definition.id.as_str()),
        (ResolvedCommand::Multi { segments, .. }, Some(idx)) => segments
            .get(idx)
            .and_then(|seg| seg.outcome.as_ref().ok())
            .and_then(|cmd| match cmd {
                ResolvedCommand::Command { definition, .. } => Some(definition.id.as_str()),
                _ => None,
            }),
        _ => None,
    };

    match actual {
        Some(id) if id.eq_ignore_ascii_case(&target) => Ok(()),
        _ => Err(CommandError::new(
            CommandErrorKind::PermissionDenied,
            "Pending command identity no longer matches the confirmed request.",
            raw.trim(),
            None,
        )),
    }
}

impl CommandEngineState {
    /// Parses, resolves, checks permissions, and executes `raw` safely for the `main` window.
    /// When confirmation is required, attaches a single-use, window-bound CSPRNG token.
    pub fn process_input(
        &self,
        raw: &str,
        floating_shortcut: String,
        floating_registered: bool,
    ) -> CommandResult {
        self.process_input_for_window(raw, floating_shortcut, floating_registered, "main")
    }

    /// Parses, resolves, checks permissions, and executes `raw` safely, binding any
    /// issued confirmation challenge to `window_label`.
    pub fn process_input_for_window(
        &self,
        raw: &str,
        floating_shortcut: String,
        floating_registered: bool,
        window_label: &str,
    ) -> CommandResult {
        self.process_input_inner(
            raw,
            floating_shortcut,
            floating_registered,
            window_label,
            false,
            0,
            None,
            None,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn process_input_inner(
        &self,
        raw: &str,
        floating_shortcut: String,
        floating_registered: bool,
        window_label: &str,
        confirmed_single: bool,
        start_segment: usize,
        confirmed_segment: Option<usize>,
        expected_command_id: Option<&str>,
    ) -> CommandResult {
        let parsed = match parse_command(raw) {
            Ok(cmd) => cmd,
            Err(err) => return CommandResult::error(raw, None, None, err, Vec::new()),
        };

        let resolved = match resolve_command(&parsed, &self.registry) {
            Ok(cmd) => cmd,
            Err(failure) => return CommandResult::from_resolution_failure(raw, failure),
        };

        if let Some(expected_id) = expected_command_id {
            if let Err(err) =
                verify_expected_command_id(&resolved, confirmed_segment, expected_id, raw)
            {
                return CommandResult::error(raw, None, None, err, Vec::new());
            }
        }

        // Fail closed: never substitute default permissions if the policy mutex is poisoned.
        let policy = match self.permissions.lock() {
            Ok(guard) => guard.clone(),
            Err(_) => {
                return CommandResult::error(
                    raw,
                    None,
                    None,
                    CommandError::new(
                        CommandErrorKind::ExecutionFailed,
                        "Security policy state is unavailable; command execution blocked.",
                        raw.trim(),
                        None,
                    ),
                    Vec::new(),
                );
            }
        };

        let mut ctx = ExecutionContext::from_registry(&self.registry);
        ctx.floating_shortcut = floating_shortcut;
        ctx.floating_registered = floating_registered;
        ctx.confirmed = confirmed_single;
        ctx.start_segment = start_segment;
        ctx.confirmed_segment = confirmed_segment;

        let mut result = self.executor.execute_with_policy(&resolved, &ctx, &policy);

        if result.status == ResultStatus::NeedsConfirmation {
            let halting_seg = result
                .segments
                .iter()
                .find(|s| s.status == ResultStatus::NeedsConfirmation);
            let cmd_id = result
                .command_id
                .clone()
                .or_else(|| halting_seg.and_then(|s| s.command_id.clone()))
                .unwrap_or_else(|| "multi".to_string());
            let seg_index = halting_seg.map(|s| s.index);

            let mut cm = match self.confirmations.lock() {
                Ok(guard) => guard,
                Err(_) => {
                    return CommandResult::error(
                        raw,
                        None,
                        None,
                        CommandError::new(
                            CommandErrorKind::ExecutionFailed,
                            "Confirmation state is unavailable; command execution blocked.",
                            raw.trim(),
                            None,
                        ),
                        Vec::new(),
                    );
                }
            };

            match cm.create_request_for_context(
                cmd_id,
                raw,
                &result.message,
                seg_index,
                window_label,
            ) {
                Ok(req) => result.confirmation = Some(req),
                Err(err) => return CommandResult::error(raw, None, None, err, Vec::new()),
            }
        }

        result
    }

    /// Consumes a single-use confirmation token for the `main` window.
    pub fn confirm_command(
        &self,
        token: &str,
        floating_shortcut: String,
        floating_registered: bool,
    ) -> CommandResult {
        self.confirm_command_for_window(token, floating_shortcut, floating_registered, "main")
    }

    /// Consumes a single-use, window-bound confirmation token and resumes only the
    /// confirmed command or multi-command segment without replaying prior segments.
    pub fn confirm_command_for_window(
        &self,
        token: &str,
        floating_shortcut: String,
        floating_registered: bool,
        window_label: &str,
    ) -> CommandResult {
        let mut cm = match self.confirmations.lock() {
            Ok(guard) => guard,
            Err(_) => {
                return CommandResult::error(
                    "",
                    None,
                    None,
                    CommandError::new(
                        CommandErrorKind::ExecutionFailed,
                        "Confirmation state is unavailable; command execution blocked.",
                        "",
                        None,
                    ),
                    Vec::new(),
                );
            }
        };

        let entry = match cm.consume_pending_for_window(token, window_label) {
            Ok(item) => item,
            Err(TokenConsumeError::WrongWindow) => {
                return CommandResult::error(
                    "",
                    None,
                    None,
                    CommandError::new(
                        CommandErrorKind::PermissionDenied,
                        "Confirmation token does not belong to this window.",
                        "",
                        None,
                    ),
                    Vec::new(),
                );
            }
            Err(TokenConsumeError::InvalidOrExpired) => {
                return CommandResult::error(
                    "",
                    None,
                    None,
                    CommandError::new(
                        CommandErrorKind::InvalidArguments,
                        "Confirmation token is invalid, already used, or expired.",
                        "",
                        None,
                    ),
                    Vec::new(),
                );
            }
        };
        drop(cm);

        match entry.segment_index {
            Some(seg_idx) => self.process_input_inner(
                &entry.request.raw_input,
                floating_shortcut,
                floating_registered,
                window_label,
                false,
                seg_idx,
                Some(seg_idx),
                Some(&entry.request.command_id),
            ),
            None => self.process_input_inner(
                &entry.request.raw_input,
                floating_shortcut,
                floating_registered,
                window_label,
                true,
                0,
                None,
                Some(&entry.request.command_id),
            ),
        }
    }

    /// Cancels a pending confirmation token for the `main` window.
    pub fn cancel_confirmation(&self, token: &str) -> CommandResult {
        self.cancel_confirmation_for_window(token, "main")
    }

    /// Cancels a pending confirmation token strictly for its originating window.
    pub fn cancel_confirmation_for_window(&self, token: &str, window_label: &str) -> CommandResult {
        let mut cm = match self.confirmations.lock() {
            Ok(guard) => guard,
            Err(_) => {
                return CommandResult::error(
                    "",
                    None,
                    None,
                    CommandError::new(
                        CommandErrorKind::ExecutionFailed,
                        "Confirmation state is unavailable.",
                        "",
                        None,
                    ),
                    Vec::new(),
                );
            }
        };

        match cm.cancel_for_window(token, window_label) {
            Ok(()) => CommandResult::cancelled("", None, None, "Pending command cancelled."),
            Err(TokenConsumeError::WrongWindow) => CommandResult::error(
                "",
                None,
                None,
                CommandError::new(
                    CommandErrorKind::PermissionDenied,
                    "Confirmation token does not belong to this window.",
                    "",
                    None,
                ),
                Vec::new(),
            ),
            Err(TokenConsumeError::InvalidOrExpired) => CommandResult::error(
                "",
                None,
                None,
                CommandError::new(
                    CommandErrorKind::InvalidArguments,
                    "Confirmation token is invalid, already used, or expired.",
                    "",
                    None,
                ),
                Vec::new(),
            ),
        }
    }

    pub fn get_suggestions(&self, query: &str, limit: usize) -> Vec<EngineSuggestion> {
        suggest_commands(&self.registry, query, limit)
    }

    pub fn list_commands(&self) -> Vec<CommandDefinition> {
        self.registry
            .list_all()
            .into_iter()
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn processes_valid_invalid_and_unavailable_inputs_end_to_end() {
        let state = CommandEngineState::default();

        let ok = state.process_input("help", "Ctrl+Shift+Space".into(), true);
        assert_eq!(ok.status, ResultStatus::Success);
        assert!(ok.message.contains("AVAILABLE"));

        let empty = state.process_input("   ", "Ctrl+Shift+Space".into(), true);
        assert_eq!(empty.status, ResultStatus::Error);
        assert_eq!(empty.error.unwrap().kind, CommandErrorKind::EmptyInput);

        let unavail = state.process_input(">whatsapp", "Ctrl+Shift+Space".into(), true);
        assert_eq!(unavail.status, ResultStatus::Error);
        assert_eq!(
            unavail.error.unwrap().kind,
            CommandErrorKind::CommandUnavailable
        );

        let hint = state.process_input(">chrom", "Ctrl+Shift+Space".into(), true);
        assert_eq!(hint.status, ResultStatus::Error);
        assert_eq!(hint.error.unwrap().kind, CommandErrorKind::UnknownCommand);
        assert_eq!(hint.suggestions[0].trigger, ">chrome");
    }

    #[test]
    fn confirmation_round_trip_executes_once_and_rejects_replay() {
        let state = CommandEngineState::default();
        state
            .permissions
            .lock()
            .unwrap()
            .require_confirmation_for("status");

        let pending = state.process_input("status", "Ctrl+Shift+Space".into(), true);
        assert_eq!(pending.status, ResultStatus::NeedsConfirmation);
        let token = pending.confirmation.expect("confirmation token issued").token;

        let executed = state.confirm_command(&token, "Ctrl+Shift+Space".into(), true);
        assert_eq!(executed.status, ResultStatus::Success);
        assert!(executed.message.contains("PIVOT"));

        let replay = state.confirm_command(&token, "Ctrl+Shift+Space".into(), true);
        assert_eq!(replay.status, ResultStatus::Error);
        assert_eq!(replay.error.unwrap().kind, CommandErrorKind::InvalidArguments);
    }

    #[test]
    fn confirmation_cancel_invalidates_token() {
        let state = CommandEngineState::default();
        state
            .permissions
            .lock()
            .unwrap()
            .require_confirmation_for("help");

        let pending = state.process_input("help", "Ctrl+Shift+Space".into(), true);
        let token = pending.confirmation.expect("token issued").token;

        let cancelled = state.cancel_confirmation(&token);
        assert_eq!(cancelled.status, ResultStatus::Cancelled);

        let after = state.confirm_command(&token, "Ctrl+Shift+Space".into(), true);
        assert_eq!(after.status, ResultStatus::Error);
        assert_eq!(after.error.unwrap().kind, CommandErrorKind::InvalidArguments);
    }

    #[test]
    fn multi_command_confirmation_does_not_replay_prior_or_bypass_next_segment() {
        let state = CommandEngineState::default();
        {
            let mut pm = state.permissions.lock().unwrap();
            pm.require_confirmation_for("status");
            pm.require_confirmation_for("greet");
        }

        let step1 = state.process_input("help + status + greet", "Ctrl+Shift+Space".into(), true);
        assert_eq!(step1.status, ResultStatus::NeedsConfirmation);
        assert_eq!(step1.segments[0].status, ResultStatus::Success);
        assert_eq!(step1.segments[1].status, ResultStatus::NeedsConfirmation);
        assert_eq!(step1.segments[2].status, ResultStatus::Cancelled);
        let tok1 = step1.confirmation.expect("token 1 issued").token;

        let step2 = state.confirm_command(&tok1, "Ctrl+Shift+Space".into(), true);
        assert_eq!(step2.status, ResultStatus::NeedsConfirmation);
        assert_eq!(
            step2.segments[0].message,
            "Already executed prior to confirmation."
        );
        assert_eq!(step2.segments[0].ui_action, None);
        assert_eq!(step2.segments[1].status, ResultStatus::Success);
        assert_eq!(step2.segments[1].ui_action, Some(UiAction::ShowStatus));
        assert_eq!(step2.segments[2].status, ResultStatus::NeedsConfirmation);
        let tok2 = step2.confirmation.expect("token 2 issued").token;
        assert_ne!(tok1, tok2);

        // Replay of token 1 must fail.
        let replay1 = state.confirm_command(&tok1, "Ctrl+Shift+Space".into(), true);
        assert_eq!(replay1.status, ResultStatus::Error);

        let step3 = state.confirm_command(&tok2, "Ctrl+Shift+Space".into(), true);
        assert_eq!(step3.status, ResultStatus::Success);
        assert_eq!(step3.segments[0].ui_action, None);
        assert_eq!(step3.segments[1].ui_action, None);
        assert_eq!(step3.segments[2].status, ResultStatus::Success);
        assert_eq!(step3.segments[2].ui_action, Some(UiAction::ShowGreeting));

        // Replay of token 2 must fail.
        let replay2 = state.confirm_command(&tok2, "Ctrl+Shift+Space".into(), true);
        assert_eq!(replay2.status, ResultStatus::Error);
    }

    #[test]
    fn poisoned_permission_mutex_fails_closed_without_executing() {
        let state = CommandEngineState::default();
        state.permissions.lock().unwrap().block_command("help");
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = state.permissions.lock().unwrap();
            panic!("simulated panic holding permissions lock");
        }));

        let res = state.process_input("help", "Ctrl+Shift+Space".into(), true);
        assert_eq!(res.status, ResultStatus::Error);
        assert_eq!(res.error.unwrap().kind, CommandErrorKind::ExecutionFailed);
        assert!(!res.message.contains("AVAILABLE"));
    }

    #[test]
    fn cross_window_confirmation_and_cancel_are_rejected() {
        let state = CommandEngineState::default();
        state
            .permissions
            .lock()
            .unwrap()
            .require_confirmation_for("status");

        let pending =
            state.process_input_for_window("status", "Ctrl+Shift+Space".into(), true, "floating");
        assert_eq!(pending.status, ResultStatus::NeedsConfirmation);
        let token = pending.confirmation.expect("token issued").token;

        // Main window must not be able to confirm or cancel floating's token.
        let wrong_confirm =
            state.confirm_command_for_window(&token, "Ctrl+Shift+Space".into(), true, "main");
        assert_eq!(wrong_confirm.status, ResultStatus::Error);
        assert_eq!(
            wrong_confirm.error.unwrap().kind,
            CommandErrorKind::PermissionDenied
        );

        let wrong_cancel = state.cancel_confirmation_for_window(&token, "main");
        assert_eq!(wrong_cancel.status, ResultStatus::Error);
        assert_eq!(
            wrong_cancel.error.unwrap().kind,
            CommandErrorKind::PermissionDenied
        );

        // Originating window can still confirm successfully once.
        let ok =
            state.confirm_command_for_window(&token, "Ctrl+Shift+Space".into(), true, "floating");
        assert_eq!(ok.status, ResultStatus::Success);
    }

    #[test]
    fn verifies_command_identity_on_resume() {
        let reg = CommandRegistry::with_defaults();
        let single = resolve_command(&parse_command("status").unwrap(), &reg).unwrap();
        assert!(verify_expected_command_id(&single, None, "status", "status").is_ok());
        assert_eq!(
            verify_expected_command_id(&single, None, "help", "status")
                .unwrap_err()
                .kind,
            CommandErrorKind::PermissionDenied
        );

        let multi = resolve_command(&parse_command("help + status").unwrap(), &reg).unwrap();
        assert!(
            verify_expected_command_id(&multi, Some(1), "status", "help + status").is_ok()
        );
        assert_eq!(
            verify_expected_command_id(&multi, Some(1), "greet", "help + status")
                .unwrap_err()
                .kind,
            CommandErrorKind::PermissionDenied
        );
        assert_eq!(
            verify_expected_command_id(&multi, Some(9), "status", "help + status")
                .unwrap_err()
                .kind,
            CommandErrorKind::PermissionDenied
        );
    }

    #[test]
    fn expired_confirmation_token_is_rejected_end_to_end() {
        let state = CommandEngineState::default();
        {
            let mut cm = state.confirmations.lock().unwrap();
            *cm = ConfirmationManager::with_limits(std::time::Duration::from_millis(20), 8);
        }
        state
            .permissions
            .lock()
            .unwrap()
            .require_confirmation_for("status");

        let pending = state.process_input("status", "Ctrl+Shift+Space".into(), true);
        let token = pending.confirmation.expect("token issued").token;
        std::thread::sleep(std::time::Duration::from_millis(40));

        let expired = state.confirm_command(&token, "Ctrl+Shift+Space".into(), true);
        assert_eq!(expired.status, ResultStatus::Error);
        assert_eq!(
            expired.error.unwrap().kind,
            CommandErrorKind::InvalidArguments
        );
    }
}
