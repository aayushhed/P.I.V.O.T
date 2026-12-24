use super::ast::{CommandCategory, SourceMeta};
use super::directories::{
    open_directory_in_explorer, resolve_known_directory, validate_target_directory, KnownDirectory,
};
use super::errors::{CommandError, CommandErrorKind};
use super::launcher::{launch_allowed_app, AllowedApp};
use super::permissions::{PermissionDecision, PermissionManager};
use super::registry::{CommandDefinition, CommandRegistry, CommandStatus};
use super::resolver::{ResolvedCommand, ResolvedSegment};
use super::result::{CommandResult, ResultStatus, SegmentResult, UiAction};
use std::collections::BTreeMap;

/// Lightweight snapshot of a registered command passed to `utility.help`.
#[derive(Debug, Clone)]
pub struct RegistrySummaryEntry {
    pub id: String,
    pub category: CommandCategory,
    pub status: CommandStatus,
    pub description: String,
}

/// Runtime context supplied to execution handlers without exposing raw OS shells.
#[derive(Debug, Clone)]
pub struct ExecutionContext {
    pub app_version: String,
    pub phase: String,
    pub floating_shortcut: String,
    pub floating_registered: bool,
    pub confirmed: bool,
    pub cancelled: bool,
    pub allow_restricted: bool,
    pub start_segment: usize,
    pub confirmed_segment: Option<usize>,
    pub registry_summary: Vec<RegistrySummaryEntry>,
}

impl ExecutionContext {
    pub fn from_registry(registry: &CommandRegistry) -> Self {
        let registry_summary = registry
            .list_all()
            .into_iter()
            .map(|def| RegistrySummaryEntry {
                id: def.id.clone(),
                category: def.category,
                status: def.status,
                description: def.description.clone(),
            })
            .collect();

        Self {
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            phase: "Phase 5 — Navigation & Launcher".to_string(),
            floating_shortcut: "Ctrl+Shift+Space".to_string(),
            floating_registered: false,
            confirmed: false,
            cancelled: false,
            allow_restricted: false,
            start_segment: 0,
            confirmed_segment: None,
            registry_summary,
        }
    }
}

/// Read-only request passed into an explicitly registered handler.
pub struct HandlerRequest<'a> {
    pub definition: &'a CommandDefinition,
    pub args: &'a [String],
    pub meta: &'a SourceMeta,
    pub ctx: &'a ExecutionContext,
}

/// Structured output returned by a handler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandlerOutput {
    pub message: String,
    pub ui_action: Option<UiAction>,
}

pub type CommandHandler = fn(&HandlerRequest<'_>) -> Result<HandlerOutput, CommandError>;

/// Safe command execution engine backed strictly by an explicit handler map.
///
/// Never executes arbitrary shell commands (`cmd`, `powershell`, `eval`, or
/// unvalidated process spawns).
#[derive(Default)]
pub struct ExecutionEngine {
    handlers: BTreeMap<String, CommandHandler>,
}

impl ExecutionEngine {
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates an engine pre-loaded with explicit local utility, directory,
    /// and allowlisted Windows application handlers.
    pub fn with_default_handlers() -> Self {
        let mut engine = Self::new();
        engine.register_handler("utility.help", handle_help);
        engine.register_handler("utility.status", handle_status);
        engine.register_handler("utility.history", handle_history);
        engine.register_handler("utility.clear", handle_clear);
        engine.register_handler("utility.greet", handle_greet);
        engine.register_handler("utility.settings", handle_settings);
        engine.register_handler("directory.downloads", handle_dir_downloads);
        engine.register_handler("directory.desktop", handle_dir_desktop);
        engine.register_handler("directory.documents", handle_dir_documents);
        engine.register_handler("app.chrome", handle_app_chrome);
        engine.register_handler("app.notepad", handle_app_notepad);
        engine.register_handler("app.calculator", handle_app_calculator);
        engine.register_handler("app.vscode", handle_app_vscode);
        engine.register_handler("app.youtube", handle_app_youtube);
        engine
    }

    /// Registers an explicit handler function under a unique handler identifier.
    pub fn register_handler(&mut self, handler_id: impl Into<String>, handler: CommandHandler) {
        self.handlers.insert(handler_id.into(), handler);
    }

    pub fn has_handler(&self, handler_id: &str) -> bool {
        self.handlers.contains_key(handler_id)
    }

    /// Executes a resolved single command or sequential multi-command chain using
    /// a default `PermissionManager` derived from `ctx.allow_restricted`.
    pub fn execute(
        &self,
        resolved: &ResolvedCommand,
        ctx: &ExecutionContext,
    ) -> CommandResult {
        let policy = PermissionManager::from_allow_restricted(ctx.allow_restricted);
        self.execute_with_policy(resolved, ctx, &policy)
    }

    /// Executes a resolved command against an explicit `PermissionManager` policy.
    pub fn execute_with_policy(
        &self,
        resolved: &ResolvedCommand,
        ctx: &ExecutionContext,
        policy: &PermissionManager,
    ) -> CommandResult {
        match resolved {
            ResolvedCommand::Multi { segments, meta } => {
                self.execute_multi(segments, meta, ctx, policy)
            }
            ResolvedCommand::Command { .. } => self.execute_single(resolved, ctx, policy),
        }
    }

    /// Validates all segments before execution, then runs them strictly in order.
    /// Stops immediately on the first failed, unconfirmed, or cancelled segment.
    fn execute_multi(
        &self,
        segments: &[ResolvedSegment],
        meta: &SourceMeta,
        ctx: &ExecutionContext,
        policy: &PermissionManager,
    ) -> CommandResult {
        if segments.is_empty() {
            return CommandResult::error(
                &meta.raw_input,
                None,
                Some(CommandCategory::Multi),
                CommandError::invalid_syntax(
                    &meta.trimmed_input,
                    "Multi-command sequence contains no segments.",
                    Some(0),
                ),
                Vec::new(),
            );
        }

        if ctx.cancelled {
            let cancelled_segments = segments
                .iter()
                .map(|seg| SegmentResult {
                    index: seg.index,
                    raw: seg.raw.clone(),
                    command_id: None,
                    status: ResultStatus::Cancelled,
                    message: "Cancelled before sequence started.".to_string(),
                    ui_action: None,
                    error: Some(CommandError::new(
                        CommandErrorKind::Cancelled,
                        "Sequence cancelled before execution.",
                        &seg.raw,
                        None,
                    )),
                    suggestions: Vec::new(),
                })
                .collect();
            let mut result = CommandResult::cancelled(
                &meta.raw_input,
                None,
                Some(CommandCategory::Multi),
                "Multi-command sequence was cancelled before execution.",
            );
            result.segments = cancelled_segments;
            return result;
        }

        // Phase 1: Pre-flight validation — do NOT run any segment if any segment is invalid or nested.
        let mut first_preflight_error: Option<(usize, String, CommandError)> = None;
        for seg in segments {
            match &seg.outcome {
                Err(failure) => {
                    if first_preflight_error.is_none() {
                        first_preflight_error =
                            Some((seg.index, seg.raw.clone(), failure.error.clone()));
                    }
                }
                Ok(ResolvedCommand::Multi { .. }) => {
                    if first_preflight_error.is_none() {
                        first_preflight_error = Some((
                            seg.index,
                            seg.raw.clone(),
                            CommandError::invalid_syntax(
                                &seg.raw,
                                "Nested multi-command sequences are not supported.",
                                None,
                            ),
                        ));
                    }
                }
                Ok(ResolvedCommand::Command { .. }) => {}
            }
        }

        if let Some((fail_idx, fail_raw, fail_err)) = first_preflight_error {
            let mut report_segments = Vec::with_capacity(segments.len());
            let mut lines = vec![format!(
                "Multi-command aborted during validation at segment #{} (\"{}\"): {}",
                fail_idx + 1,
                fail_raw,
                fail_err.message
            )];
            for seg in segments {
                match &seg.outcome {
                    Err(failure) => {
                        let converted =
                            CommandResult::from_resolution_failure(&seg.raw, failure.clone());
                        lines.push(format!(
                            "  [{}/{}] {} — ERROR: {}",
                            seg.index + 1,
                            segments.len(),
                            seg.raw,
                            failure.error.message
                        ));
                        report_segments.push(SegmentResult {
                            index: seg.index,
                            raw: seg.raw.clone(),
                            command_id: None,
                            status: ResultStatus::Error,
                            message: converted.message,
                            ui_action: None,
                            error: converted.error,
                            suggestions: converted.suggestions,
                        });
                    }
                    Ok(ResolvedCommand::Multi { .. }) => {
                        let err = CommandError::invalid_syntax(
                            &seg.raw,
                            "Nested multi-command sequences are not supported.",
                            None,
                        );
                        lines.push(format!(
                            "  [{}/{}] {} — ERROR: {}",
                            seg.index + 1,
                            segments.len(),
                            seg.raw,
                            err.message
                        ));
                        report_segments.push(SegmentResult {
                            index: seg.index,
                            raw: seg.raw.clone(),
                            command_id: None,
                            status: ResultStatus::Error,
                            message: err.message.clone(),
                            ui_action: None,
                            error: Some(err),
                            suggestions: Vec::new(),
                        });
                    }
                    Ok(ResolvedCommand::Command { definition, .. }) => {
                        lines.push(format!(
                            "  [{}/{}] {} — SKIPPED (not executed)",
                            seg.index + 1,
                            segments.len(),
                            seg.raw
                        ));
                        report_segments.push(SegmentResult {
                            index: seg.index,
                            raw: seg.raw.clone(),
                            command_id: Some(definition.id.clone()),
                            status: ResultStatus::Cancelled,
                            message: "Skipped because another segment failed validation."
                                .to_string(),
                            ui_action: None,
                            error: None,
                            suggestions: Vec::new(),
                        });
                    }
                }
            }

            let mut result = CommandResult::error(
                &meta.raw_input,
                None,
                Some(CommandCategory::Multi),
                fail_err,
                Vec::new(),
            );
            result.message = lines.join("\n");
            result.segments = report_segments;
            return result;
        }

        // Phase 2: Sequential execution — halt on first non-success segment.
        let total = segments.len();
        let mut results = Vec::with_capacity(total);
        let mut lines = Vec::with_capacity(total + 1);
        let mut halted: Option<(ResultStatus, usize, String, Option<CommandError>)> = None;

        for seg in segments {
            // Skip segments already executed before a confirmation pause so they never replay.
            if seg.index < ctx.start_segment {
                let cmd_id = match &seg.outcome {
                    Ok(ResolvedCommand::Command { definition, .. }) => {
                        Some(definition.id.clone())
                    }
                    _ => None,
                };
                lines.push(format!(
                    "  [{}/{}] {} — ALREADY EXECUTED",
                    seg.index + 1,
                    total,
                    seg.raw
                ));
                results.push(SegmentResult {
                    index: seg.index,
                    raw: seg.raw.clone(),
                    command_id: cmd_id,
                    status: ResultStatus::Success,
                    message: "Already executed prior to confirmation.".to_string(),
                    ui_action: None,
                    error: None,
                    suggestions: Vec::new(),
                });
                continue;
            }

            if let Some((_, stop_idx, _, _)) = &halted {
                let cmd_id = match &seg.outcome {
                    Ok(ResolvedCommand::Command { definition, .. }) => {
                        Some(definition.id.clone())
                    }
                    _ => None,
                };
                let skip_msg = format!(
                    "Skipped because segment #{} did not succeed.",
                    stop_idx + 1
                );
                lines.push(format!(
                    "  [{}/{}] {} — SKIPPED",
                    seg.index + 1,
                    total,
                    seg.raw
                ));
                results.push(SegmentResult {
                    index: seg.index,
                    raw: seg.raw.clone(),
                    command_id: cmd_id,
                    status: ResultStatus::Cancelled,
                    message: skip_msg,
                    ui_action: None,
                    error: None,
                    suggestions: Vec::new(),
                });
                continue;
            }

            let Ok(cmd) = &seg.outcome else {
                continue;
            };
            // Approval is scoped strictly to the single segment the user confirmed.
            let mut seg_ctx = ctx.clone();
            seg_ctx.confirmed = ctx.confirmed_segment == Some(seg.index);
            let single = self.execute_single(cmd, &seg_ctx, policy);
            let status_label = match single.status {
                ResultStatus::Success => "OK",
                ResultStatus::NeedsConfirmation => "CONFIRMATION REQUIRED",
                ResultStatus::Cancelled => "CANCELLED",
                ResultStatus::Error => "ERROR",
            };
            lines.push(format!(
                "  [{}/{}] {} — {}",
                seg.index + 1,
                total,
                seg.raw,
                status_label
            ));
            if !single.message.is_empty() {
                lines.push(format!("    {}", single.message.replace('\n', "\n    ")));
            }

            if single.status != ResultStatus::Success {
                halted = Some((
                    single.status,
                    seg.index,
                    seg.raw.clone(),
                    single.error.clone(),
                ));
            }

            results.push(SegmentResult {
                index: seg.index,
                raw: seg.raw.clone(),
                command_id: single.command_id,
                status: single.status,
                message: single.message,
                ui_action: single.ui_action,
                error: single.error,
                suggestions: single.suggestions,
            });
        }

        if let Some((halt_status, fail_idx, fail_raw, fail_err)) = halted {
            let summary = format!(
                "Multi-command stopped at segment #{} (\"{}\").\n{}",
                fail_idx + 1,
                fail_raw,
                lines.join("\n")
            );
            return CommandResult {
                status: halt_status,
                raw_input: meta.raw_input.clone(),
                command_id: None,
                category: Some(CommandCategory::Multi),
                message: summary,
                ui_action: None,
                error: fail_err,
                suggestions: Vec::new(),
                segments: results,
                confirmation: None,
            };
        }

        CommandResult {
            status: ResultStatus::Success,
            raw_input: meta.raw_input.clone(),
            command_id: None,
            category: Some(CommandCategory::Multi),
            message: format!(
                "Executed {total} command(s) sequentially:\n{}",
                lines.join("\n")
            ),
            ui_action: None,
            error: None,
            suggestions: Vec::new(),
            segments: results,
            confirmation: None,
        }
    }

    fn execute_single(
        &self,
        resolved: &ResolvedCommand,
        ctx: &ExecutionContext,
        policy: &PermissionManager,
    ) -> CommandResult {
        let ResolvedCommand::Command {
            definition,
            args,
            meta,
            ..
        } = resolved
        else {
            return CommandResult::error(
                "",
                None,
                Some(CommandCategory::Multi),
                CommandError::invalid_syntax(
                    "",
                    "Expected a single resolved command.",
                    None,
                ),
                Vec::new(),
            );
        };
                if ctx.cancelled {
                    return CommandResult::cancelled(
                        &meta.raw_input,
                        Some(definition.id.clone()),
                        Some(definition.category),
                        format!("Command \"{}\" was cancelled before execution.", definition.id),
                    );
                }

                // Delegate permission and confirmation checks to D4.6 PermissionManager.
                match policy.evaluate(definition, meta, ctx.confirmed) {
                    PermissionDecision::Allow => {}
                    PermissionDecision::Deny(err) => {
                        return CommandResult::error(
                            &meta.raw_input,
                            Some(definition.id.clone()),
                            Some(definition.category),
                            err,
                            Vec::new(),
                        );
                    }
                    PermissionDecision::RequireConfirmation { reason } => {
                        return CommandResult::confirmation_required(
                            &meta.raw_input,
                            &definition.id,
                            definition.category,
                            reason,
                        );
                    }
                }

                let Some(handler_id) = definition.handler_id.as_deref() else {
                    return CommandResult::error(
                        &meta.raw_input,
                        Some(definition.id.clone()),
                        Some(definition.category),
                        CommandError::new(
                            CommandErrorKind::CommandUnavailable,
                            format!(
                                "Command \"{}\" has no execution handler assigned.",
                                definition.id
                            ),
                            &meta.trimmed_input,
                            None,
                        ),
                        Vec::new(),
                    );
                };

                let Some(handler) = self.handlers.get(handler_id) else {
                    return CommandResult::error(
                        &meta.raw_input,
                        Some(definition.id.clone()),
                        Some(definition.category),
                        CommandError::new(
                            CommandErrorKind::CommandUnavailable,
                            format!(
                                "Handler \"{handler_id}\" is not registered in the execution engine."
                            ),
                            &meta.trimmed_input,
                            None,
                        ),
                        Vec::new(),
                    );
                };

                let request = HandlerRequest {
                    definition,
                    args,
                    meta,
                    ctx,
                };

                match handler(&request) {
                    Ok(output) => CommandResult::success(
                        &meta.raw_input,
                        &definition.id,
                        definition.category,
                        output.message,
                        output.ui_action,
                    ),
                    Err(err) => CommandResult::error(
                        &meta.raw_input,
                        Some(definition.id.clone()),
                        Some(definition.category),
                        err,
                        Vec::new(),
                    ),
                }
    }
}

fn ensure_no_args(req: &HandlerRequest<'_>) -> Result<(), CommandError> {
    if !req.args.is_empty() {
        return Err(CommandError::new(
            CommandErrorKind::InvalidArguments,
            format!(
                "Command \"{}\" does not accept arguments (received {}).",
                req.definition.id,
                req.args.len()
            ),
            &req.meta.trimmed_input,
            None,
        ));
    }
    Ok(())
}

fn handle_help(req: &HandlerRequest<'_>) -> Result<HandlerOutput, CommandError> {
    if req.args.len() > 1 {
        return Err(CommandError::new(
            CommandErrorKind::InvalidArguments,
            "Command \"help\" accepts at most one category filter.",
            &req.meta.trimmed_input,
            None,
        ));
    }

    let filter = match req.args.first().map(|s| s.to_ascii_lowercase()) {
        None => None,
        Some(f) if f == "utility" || f == "utilities" => Some(CommandCategory::Utility),
        Some(f) if f == "app" || f == "application" || f == "applications" => {
            Some(CommandCategory::Application)
        }
        Some(f) if f == "dir" || f == "directory" || f == "directories" => {
            Some(CommandCategory::Directory)
        }
        Some(f) if f == "ai" => Some(CommandCategory::Ai),
        Some(f) if f == "future" => Some(CommandCategory::Future),
        Some(other) => {
            return Err(CommandError::new(
                CommandErrorKind::InvalidArguments,
                format!("Unknown help category filter \"{other}\"."),
                &req.meta.trimmed_input,
                None,
            ));
        }
    };

    let mut lines = vec!["Registered commands:".to_string()];
    for entry in &req.ctx.registry_summary {
        if let Some(cat) = filter {
            if entry.category != cat {
                continue;
            }
        }
        let status = match entry.status {
            CommandStatus::Available => "AVAILABLE",
            CommandStatus::Registered => "REGISTERED",
            CommandStatus::Planned => "PLANNED",
            CommandStatus::Disabled => "DISABLED",
        };
        lines.push(format!("  {:<12} [{:<10}] {}", entry.id, status, entry.description));
    }

    Ok(HandlerOutput {
        message: lines.join("\n"),
        ui_action: None,
    })
}

fn handle_status(req: &HandlerRequest<'_>) -> Result<HandlerOutput, CommandError> {
    ensure_no_args(req)?;
    let shortcut_state = if req.ctx.floating_registered {
        "active"
    } else {
        "unavailable"
    };
    Ok(HandlerOutput {
        message: [
            format!("Application: PIVOT v{}", req.ctx.app_version),
            format!("Stage: {}", req.ctx.phase),
            format!(
                "Floating bar: {} ({shortcut_state})",
                req.ctx.floating_shortcut
            ),
            "Execution mode: Safe registered handlers only (no arbitrary shell execution)"
                .to_string(),
        ]
        .join("\n"),
        ui_action: Some(UiAction::ShowStatus),
    })
}

fn handle_history(req: &HandlerRequest<'_>) -> Result<HandlerOutput, CommandError> {
    if req.args.len() > 1 {
        return Err(CommandError::new(
            CommandErrorKind::InvalidArguments,
            "Command \"history\" accepts at most one numeric limit.",
            &req.meta.trimmed_input,
            None,
        ));
    }

    let limit = match req.args.first() {
        None => None,
        Some(raw_limit) => {
            let parsed = raw_limit.parse::<usize>().map_err(|_| {
                CommandError::new(
                    CommandErrorKind::InvalidArguments,
                    format!("History limit must be a positive integer (got \"{raw_limit}\")."),
                    &req.meta.trimmed_input,
                    None,
                )
            })?;
            if parsed == 0 {
                return Err(CommandError::new(
                    CommandErrorKind::InvalidArguments,
                    "History limit must be greater than zero.",
                    &req.meta.trimmed_input,
                    None,
                ));
            }
            Some(parsed)
        }
    };

    Ok(HandlerOutput {
        message: "Displaying session command history.".to_string(),
        ui_action: Some(UiAction::ShowHistory { limit }),
    })
}

fn handle_clear(req: &HandlerRequest<'_>) -> Result<HandlerOutput, CommandError> {
    ensure_no_args(req)?;
    Ok(HandlerOutput {
        message: String::new(),
        ui_action: Some(UiAction::ClearTerminal),
    })
}

fn handle_greet(req: &HandlerRequest<'_>) -> Result<HandlerOutput, CommandError> {
    ensure_no_args(req)?;
    Ok(HandlerOutput {
        message: "Displaying local greeting.".to_string(),
        ui_action: Some(UiAction::ShowGreeting),
    })
}

fn handle_settings(req: &HandlerRequest<'_>) -> Result<HandlerOutput, CommandError> {
    ensure_no_args(req)?;
    Ok(HandlerOutput {
        message: "Opening configuration drawer.".to_string(),
        ui_action: Some(UiAction::OpenSettings),
    })
}

fn handle_known_directory(
    req: &HandlerRequest<'_>,
    dir: KnownDirectory,
) -> Result<HandlerOutput, CommandError> {
    if req.args.len() > 1 {
        return Err(CommandError::new(
            CommandErrorKind::InvalidArguments,
            format!(
                "Directory command \"/{}\" accepts at most one relative subfolder argument.",
                dir.folder_name().to_ascii_lowercase()
            ),
            &req.meta.trimmed_input,
            None,
        ));
    }

    let base = resolve_known_directory(dir)?;
    let validated = validate_target_directory(
        &base,
        req.args.first().map(String::as_str),
        &req.meta.trimmed_input,
    )?;
    open_directory_in_explorer(&validated, &req.meta.trimmed_input)?;

    Ok(HandlerOutput {
        message: format!("Opened {} folder: {}", dir.display_name(), validated.display()),
        ui_action: None,
    })
}

fn handle_dir_downloads(req: &HandlerRequest<'_>) -> Result<HandlerOutput, CommandError> {
    handle_known_directory(req, KnownDirectory::Downloads)
}

fn handle_dir_desktop(req: &HandlerRequest<'_>) -> Result<HandlerOutput, CommandError> {
    handle_known_directory(req, KnownDirectory::Desktop)
}

fn handle_dir_documents(req: &HandlerRequest<'_>) -> Result<HandlerOutput, CommandError> {
    handle_known_directory(req, KnownDirectory::Documents)
}

fn handle_allowed_app(
    req: &HandlerRequest<'_>,
    app: AllowedApp,
) -> Result<HandlerOutput, CommandError> {
    let message = launch_allowed_app(app, req.args, &req.meta.trimmed_input)?;
    Ok(HandlerOutput {
        message,
        ui_action: None,
    })
}

fn handle_app_chrome(req: &HandlerRequest<'_>) -> Result<HandlerOutput, CommandError> {
    handle_allowed_app(req, AllowedApp::Chrome)
}

fn handle_app_notepad(req: &HandlerRequest<'_>) -> Result<HandlerOutput, CommandError> {
    handle_allowed_app(req, AllowedApp::Notepad)
}

fn handle_app_calculator(req: &HandlerRequest<'_>) -> Result<HandlerOutput, CommandError> {
    handle_allowed_app(req, AllowedApp::Calculator)
}

fn handle_app_vscode(req: &HandlerRequest<'_>) -> Result<HandlerOutput, CommandError> {
    handle_allowed_app(req, AllowedApp::VsCode)
}

fn handle_app_youtube(req: &HandlerRequest<'_>) -> Result<HandlerOutput, CommandError> {
    handle_allowed_app(req, AllowedApp::Youtube)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command_engine::parser::parse_command;
    use crate::command_engine::registry::PermissionLevel;
    use crate::command_engine::resolver::resolve_command;
    use crate::command_engine::result::ResultStatus;

    fn setup() -> (CommandRegistry, ExecutionEngine, ExecutionContext) {
        let registry = CommandRegistry::with_defaults();
        let engine = ExecutionEngine::with_default_handlers();
        let ctx = ExecutionContext::from_registry(&registry);
        (registry, engine, ctx)
    }

    fn run_input(
        input: &str,
        registry: &CommandRegistry,
        engine: &ExecutionEngine,
        ctx: &ExecutionContext,
    ) -> CommandResult {
        let parsed = parse_command(input).expect("parses");
        let resolved = resolve_command(&parsed, registry).expect("resolves");
        engine.execute(&resolved, ctx)
    }

    #[test]
    fn executes_valid_registered_utility_handlers() {
        let (registry, engine, ctx) = setup();
        assert!(engine.has_handler("utility.help"));

        let help = run_input("help", &registry, &engine, &ctx);
        assert_eq!(help.status, ResultStatus::Success);
        assert!(help.message.contains("AVAILABLE"));
        assert!(help.message.contains("REGISTERED"));
        assert!(help.message.contains("PLANNED"));

        let clear = run_input("clear", &registry, &engine, &ctx);
        assert_eq!(clear.ui_action, Some(UiAction::ClearTerminal));

        let settings = run_input("config", &registry, &engine, &ctx);
        assert_eq!(settings.ui_action, Some(UiAction::OpenSettings));

        let history = run_input("history 10", &registry, &engine, &ctx);
        assert_eq!(history.ui_action, Some(UiAction::ShowHistory { limit: Some(10) }));

        let status = run_input("status", &registry, &engine, &ctx);
        assert_eq!(status.ui_action, Some(UiAction::ShowStatus));

        let greet = run_input("greet", &registry, &engine, &ctx);
        assert_eq!(greet.ui_action, Some(UiAction::ShowGreeting));
    }

    #[test]
    fn rejects_invalid_arguments_on_utility_commands() {
        let (registry, engine, ctx) = setup();
        for bad in ["clear extra", "history abc", "history 0", "help invalid"] {
            let res = run_input(bad, &registry, &engine, &ctx);
            assert_eq!(res.status, ResultStatus::Error, "input: {bad}");
            assert_eq!(
                res.error.unwrap().kind,
                CommandErrorKind::InvalidArguments,
                "input: {bad}"
            );
        }
    }

    #[test]
    fn reports_missing_or_unregistered_handler_safely() {
        let mut registry = CommandRegistry::with_defaults();
        registry
            .register(CommandDefinition::new(
                "ghost",
                "Ghost",
                "No handler id",
                CommandCategory::Utility,
                CommandStatus::Available,
                PermissionLevel::Safe,
            ))
            .unwrap();
        registry
            .register(
                CommandDefinition::new(
                    "orphan",
                    "Orphan",
                    "Handler id not in engine",
                    CommandCategory::Utility,
                    CommandStatus::Available,
                    PermissionLevel::Safe,
                )
                .with_handler("utility.missing"),
            )
            .unwrap();

        let engine = ExecutionEngine::with_default_handlers();
        let ctx = ExecutionContext::from_registry(&registry);

        let ghost = ResolvedCommand::Command {
            definition: registry.get_by_id("ghost").unwrap().clone(),
            args: Vec::new(),
            matched_via: super::super::resolver::MatchKind::ExactId,
            matched_input: "ghost".into(),
            meta: SourceMeta::from_raw("ghost"),
        };
        assert_eq!(
            engine.execute(&ghost, &ctx).error.unwrap().kind,
            CommandErrorKind::CommandUnavailable
        );

        let orphan = ResolvedCommand::Command {
            definition: registry.get_by_id("orphan").unwrap().clone(),
            args: Vec::new(),
            matched_via: super::super::resolver::MatchKind::ExactId,
            matched_input: "orphan".into(),
            meta: SourceMeta::from_raw("orphan"),
        };
        assert_eq!(
            engine.execute(&orphan, &ctx).error.unwrap().kind,
            CommandErrorKind::CommandUnavailable
        );
    }

    #[test]
    fn enforces_permission_denied_and_confirmation_required() {
        fn noop(_: &HandlerRequest<'_>) -> Result<HandlerOutput, CommandError> {
            Ok(HandlerOutput {
                message: "ok".into(),
                ui_action: None,
            })
        }

        let mut registry = CommandRegistry::with_defaults();
        let restricted = CommandDefinition::new(
            "admin",
            "Admin",
            "Restricted",
            CommandCategory::Utility,
            CommandStatus::Available,
            PermissionLevel::Restricted,
        )
        .with_handler("test.noop");
        let confirm = CommandDefinition::new(
            "purge",
            "Purge",
            "Needs confirm",
            CommandCategory::Utility,
            CommandStatus::Available,
            PermissionLevel::ConfirmRequired,
        )
        .with_handler("test.noop");
        registry.register(restricted.clone()).unwrap();
        registry.register(confirm.clone()).unwrap();

        let mut engine = ExecutionEngine::new();
        engine.register_handler("test.noop", noop);
        let mut ctx = ExecutionContext::from_registry(&registry);

        let res_restricted = engine.execute(
            &ResolvedCommand::Command {
                definition: restricted.clone(),
                args: Vec::new(),
                matched_via: super::super::resolver::MatchKind::ExactId,
                matched_input: "admin".into(),
                meta: SourceMeta::from_raw("admin"),
            },
            &ctx,
        );
        assert_eq!(res_restricted.status, ResultStatus::Error);
        assert_eq!(
            res_restricted.error.unwrap().kind,
            CommandErrorKind::PermissionDenied
        );

        let confirm_cmd = ResolvedCommand::Command {
            definition: confirm,
            args: Vec::new(),
            matched_via: super::super::resolver::MatchKind::ExactId,
            matched_input: "purge".into(),
            meta: SourceMeta::from_raw("purge"),
        };
        assert_eq!(
            engine.execute(&confirm_cmd, &ctx).status,
            ResultStatus::NeedsConfirmation
        );
        ctx.confirmed = true;
        assert_eq!(
            engine.execute(&confirm_cmd, &ctx).status,
            ResultStatus::Success
        );
    }

    #[test]
    fn reports_handler_execution_failure_and_cancellation() {
        fn failing(req: &HandlerRequest<'_>) -> Result<HandlerOutput, CommandError> {
            Err(CommandError::new(
                CommandErrorKind::ExecutionFailed,
                "simulated handler error",
                &req.meta.trimmed_input,
                None,
            ))
        }

        let mut registry = CommandRegistry::with_defaults();
        let boom = CommandDefinition::new(
            "boom",
            "Boom",
            "Fails",
            CommandCategory::Utility,
            CommandStatus::Available,
            PermissionLevel::Safe,
        )
        .with_handler("test.fail");
        registry.register(boom.clone()).unwrap();

        let mut engine = ExecutionEngine::new();
        engine.register_handler("test.fail", failing);
        let mut ctx = ExecutionContext::from_registry(&registry);

        let resolved = ResolvedCommand::Command {
            definition: boom,
            args: Vec::new(),
            matched_via: super::super::resolver::MatchKind::ExactId,
            matched_input: "boom".into(),
            meta: SourceMeta::from_raw("boom"),
        };

        let failed = engine.execute(&resolved, &ctx);
        assert_eq!(failed.status, ResultStatus::Error);
        assert_eq!(failed.error.unwrap().kind, CommandErrorKind::ExecutionFailed);

        ctx.cancelled = true;
        let cancelled = engine.execute(&resolved, &ctx);
        assert_eq!(cancelled.status, ResultStatus::Cancelled);
        assert_eq!(cancelled.error.unwrap().kind, CommandErrorKind::Cancelled);
    }

    #[test]
    fn executes_multi_command_sequence_in_order() {
        let (registry, engine, ctx) = setup();
        let res = run_input("help + status + greet", &registry, &engine, &ctx);
        assert_eq!(res.status, ResultStatus::Success);
        assert_eq!(res.category, Some(CommandCategory::Multi));
        assert_eq!(res.segments.len(), 3);
        assert_eq!(res.segments[0].command_id.as_deref(), Some("help"));
        assert_eq!(res.segments[1].command_id.as_deref(), Some("status"));
        assert_eq!(res.segments[2].command_id.as_deref(), Some("greet"));
        assert!(res.segments.iter().all(|s| s.status == ResultStatus::Success));
        assert_eq!(res.segments[1].ui_action, Some(UiAction::ShowStatus));
        assert_eq!(res.segments[2].ui_action, Some(UiAction::ShowGreeting));
    }

    #[test]
    fn aborts_multi_command_during_preflight_when_any_segment_fails_resolution() {
        let (registry, engine, ctx) = setup();
        let res = run_input("help + nope + status", &registry, &engine, &ctx);
        assert_eq!(res.status, ResultStatus::Error);
        assert_eq!(res.error.unwrap().kind, CommandErrorKind::UnknownCommand);
        assert!(res.message.contains("segment #2"));
        assert_eq!(res.segments.len(), 3);
        assert_eq!(res.segments[0].status, ResultStatus::Cancelled);
        assert_eq!(res.segments[1].status, ResultStatus::Error);
        assert_eq!(res.segments[2].status, ResultStatus::Cancelled);
    }

    #[test]
    fn aborts_unavailable_multi_command_with_registered_whatsapp() {
        let (registry, engine, ctx) = setup();
        let res = run_input("chrome + whatsapp", &registry, &engine, &ctx);
        assert_eq!(res.status, ResultStatus::Error);
        assert_eq!(
            res.error.unwrap().kind,
            CommandErrorKind::CommandUnavailable
        );
        assert_eq!(res.segments.len(), 2);
        assert_eq!(res.segments[0].status, ResultStatus::Cancelled);
        assert_eq!(res.segments[1].status, ResultStatus::Error);
    }

    #[test]
    fn stops_multi_command_sequentially_on_runtime_failure_or_confirmation() {
        fn ok_handler(_: &HandlerRequest<'_>) -> Result<HandlerOutput, CommandError> {
            Ok(HandlerOutput {
                message: "ok".into(),
                ui_action: None,
            })
        }
        fn fail_handler(req: &HandlerRequest<'_>) -> Result<HandlerOutput, CommandError> {
            Err(CommandError::new(
                CommandErrorKind::ExecutionFailed,
                "segment failed",
                &req.meta.trimmed_input,
                None,
            ))
        }

        let mut registry = CommandRegistry::with_defaults();
        registry
            .register(
                CommandDefinition::new(
                    "failnow",
                    "Fail Now",
                    "Simulated failure",
                    CommandCategory::Utility,
                    CommandStatus::Available,
                    PermissionLevel::Safe,
                )
                .with_handler("test.fail"),
            )
            .unwrap();
        registry
            .register(
                CommandDefinition::new(
                    "needsok",
                    "Needs Confirm",
                    "Needs confirmation",
                    CommandCategory::Utility,
                    CommandStatus::Available,
                    PermissionLevel::ConfirmRequired,
                )
                .with_handler("test.ok"),
            )
            .unwrap();

        let mut engine = ExecutionEngine::with_default_handlers();
        engine.register_handler("test.ok", ok_handler);
        engine.register_handler("test.fail", fail_handler);
        let ctx = ExecutionContext::from_registry(&registry);

        let fail_seq = ResolvedCommand::Multi {
            segments: vec![
                ResolvedSegment {
                    index: 0,
                    raw: "help".into(),
                    outcome: resolve_command(&parse_command("help").unwrap(), &registry),
                },
                ResolvedSegment {
                    index: 1,
                    raw: "failnow".into(),
                    outcome: Ok(ResolvedCommand::Command {
                        definition: registry.get_by_id("failnow").unwrap().clone(),
                        args: Vec::new(),
                        matched_via: super::super::resolver::MatchKind::ExactId,
                        matched_input: "failnow".into(),
                        meta: SourceMeta::from_raw("failnow"),
                    }),
                },
                ResolvedSegment {
                    index: 2,
                    raw: "status".into(),
                    outcome: resolve_command(&parse_command("status").unwrap(), &registry),
                },
            ],
            meta: SourceMeta::from_raw("help + failnow + status"),
        };

        let failed = engine.execute(&fail_seq, &ctx);
        assert_eq!(failed.status, ResultStatus::Error);
        assert_eq!(failed.error.unwrap().kind, CommandErrorKind::ExecutionFailed);
        assert_eq!(failed.segments[0].status, ResultStatus::Success);
        assert_eq!(failed.segments[1].status, ResultStatus::Error);
        assert_eq!(failed.segments[2].status, ResultStatus::Cancelled);

        let confirm_seq = ResolvedCommand::Multi {
            segments: vec![
                ResolvedSegment {
                    index: 0,
                    raw: "help".into(),
                    outcome: resolve_command(&parse_command("help").unwrap(), &registry),
                },
                ResolvedSegment {
                    index: 1,
                    raw: "needsok".into(),
                    outcome: Ok(ResolvedCommand::Command {
                        definition: registry.get_by_id("needsok").unwrap().clone(),
                        args: Vec::new(),
                        matched_via: super::super::resolver::MatchKind::ExactId,
                        matched_input: "needsok".into(),
                        meta: SourceMeta::from_raw("needsok"),
                    }),
                },
                ResolvedSegment {
                    index: 2,
                    raw: "status".into(),
                    outcome: resolve_command(&parse_command("status").unwrap(), &registry),
                },
            ],
            meta: SourceMeta::from_raw("help + needsok + status"),
        };

        let halted = engine.execute(&confirm_seq, &ctx);
        assert_eq!(halted.status, ResultStatus::NeedsConfirmation);
        assert_eq!(halted.segments[0].status, ResultStatus::Success);
        assert_eq!(halted.segments[1].status, ResultStatus::NeedsConfirmation);
        assert_eq!(halted.segments[2].status, ResultStatus::Cancelled);
    }

    #[test]
    fn rejects_nested_multi_command_safely() {
        let (registry, engine, ctx) = setup();
        let nested = ResolvedCommand::Multi {
            segments: vec![ResolvedSegment {
                index: 0,
                raw: "help + status".into(),
                outcome: resolve_command(&parse_command("help + status").unwrap(), &registry),
            }],
            meta: SourceMeta::from_raw("(help + status)"),
        };
        let res = engine.execute(&nested, &ctx);
        assert_eq!(res.status, ResultStatus::Error);
        assert_eq!(res.error.unwrap().kind, CommandErrorKind::InvalidSyntax);
    }

    #[test]
    fn cancels_multi_command_before_execution_when_flagged() {
        let (registry, engine, mut ctx) = setup();
        ctx.cancelled = true;
        let res = run_input("help + status", &registry, &engine, &ctx);
        assert_eq!(res.status, ResultStatus::Cancelled);
        assert_eq!(res.segments.len(), 2);
        assert!(res
            .segments
            .iter()
            .all(|s| s.status == ResultStatus::Cancelled));
    }

    #[test]
    fn executes_with_explicit_permission_policy_denylist() {
        let (registry, engine, ctx) = setup();
        let mut policy = PermissionManager::new();
        policy.block_command("help");

        let parsed = parse_command("help").unwrap();
        let resolved = resolve_command(&parsed, &registry).unwrap();
        let res = engine.execute_with_policy(&resolved, &ctx, &policy);
        assert_eq!(res.status, ResultStatus::Error);
        assert_eq!(
            res.error.unwrap().kind,
            CommandErrorKind::PermissionDenied
        );
    }

    #[test]
    fn multi_command_resume_skips_prior_segments_and_prompts_each_confirmation() {
        use std::sync::atomic::{AtomicUsize, Ordering};
        static SEG0_RUNS: AtomicUsize = AtomicUsize::new(0);
        SEG0_RUNS.store(0, Ordering::SeqCst);

        fn count_handler(_: &HandlerRequest<'_>) -> Result<HandlerOutput, CommandError> {
            SEG0_RUNS.fetch_add(1, Ordering::SeqCst);
            Ok(HandlerOutput {
                message: "counted".into(),
                ui_action: Some(UiAction::ShowStatus),
            })
        }
        fn ok_handler(_: &HandlerRequest<'_>) -> Result<HandlerOutput, CommandError> {
            Ok(HandlerOutput {
                message: "confirmed ok".into(),
                ui_action: None,
            })
        }

        let mut registry = CommandRegistry::with_defaults();
        for (id, handler, perm) in [
            ("step0", "test.count", PermissionLevel::Safe),
            ("confirm1", "test.ok", PermissionLevel::ConfirmRequired),
            ("confirm2", "test.ok", PermissionLevel::ConfirmRequired),
        ] {
            registry
                .register(
                    CommandDefinition::new(id, id, "test", CommandCategory::Utility, CommandStatus::Available, perm)
                        .with_handler(handler),
                )
                .unwrap();
        }

        let mut engine = ExecutionEngine::new();
        engine.register_handler("test.count", count_handler);
        engine.register_handler("test.ok", ok_handler);

        let seq = ResolvedCommand::Multi {
            segments: ["step0", "confirm1", "confirm2"]
                .into_iter()
                .enumerate()
                .map(|(index, id)| ResolvedSegment {
                    index,
                    raw: id.into(),
                    outcome: Ok(ResolvedCommand::Command {
                        definition: registry.get_by_id(id).unwrap().clone(),
                        args: Vec::new(),
                        matched_via: super::super::resolver::MatchKind::ExactId,
                        matched_input: id.into(),
                        meta: SourceMeta::from_raw(id),
                    }),
                })
                .collect(),
            meta: SourceMeta::from_raw("step0 + confirm1 + confirm2"),
        };

        let ctx0 = ExecutionContext::from_registry(&registry);
        let run1 = engine.execute(&seq, &ctx0);
        assert_eq!(run1.status, ResultStatus::NeedsConfirmation);
        assert_eq!(SEG0_RUNS.load(Ordering::SeqCst), 1);
        assert_eq!(run1.segments[0].status, ResultStatus::Success);
        assert_eq!(run1.segments[1].status, ResultStatus::NeedsConfirmation);
        assert_eq!(run1.segments[2].status, ResultStatus::Cancelled);

        // Resume at segment 1: segment 0 must NOT re-execute and segment 2 must NOT auto-approve.
        let mut ctx1 = ExecutionContext::from_registry(&registry);
        ctx1.start_segment = 1;
        ctx1.confirmed_segment = Some(1);
        ctx1.confirmed = true; // Must NOT bypass segment 2 inside multi-command execution.
        let run2 = engine.execute(&seq, &ctx1);
        assert_eq!(run2.status, ResultStatus::NeedsConfirmation);
        assert_eq!(SEG0_RUNS.load(Ordering::SeqCst), 1);
        assert_eq!(run2.segments[0].ui_action, None);
        assert_eq!(run2.segments[1].status, ResultStatus::Success);
        assert_eq!(run2.segments[2].status, ResultStatus::NeedsConfirmation);

        // Resume at segment 2: completes without re-running prior segments.
        let mut ctx2 = ExecutionContext::from_registry(&registry);
        ctx2.start_segment = 2;
        ctx2.confirmed_segment = Some(2);
        let run3 = engine.execute(&seq, &ctx2);
        assert_eq!(run3.status, ResultStatus::Success);
        assert_eq!(SEG0_RUNS.load(Ordering::SeqCst), 1);
        assert_eq!(run3.segments[0].ui_action, None);
        assert_eq!(run3.segments[1].ui_action, None);
        assert_eq!(run3.segments[2].status, ResultStatus::Success);
    }
}
