use super::ast::{CommandCategory, FutureCategoryKind, ParsedCommand, SourceMeta};
use super::errors::{CommandError, CommandErrorKind};
use super::registry::{CommandDefinition, CommandRegistry, CommandStatus};
use serde::{Deserialize, Serialize};

const MAX_SUGGESTIONS: usize = 5;

/// Indicates how the resolver matched a command inside the registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum MatchKind {
    ExactId,
    Alias,
}

/// Non-executing suggestion hint returned when input is unknown or ambiguous.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SuggestionHint {
    pub id: String,
    pub display_name: String,
    pub category: CommandCategory,
    pub status: CommandStatus,
    pub trigger: String,
}

/// Structured resolution failure including optional non-executing suggestions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolutionFailure {
    pub error: CommandError,
    pub suggestions: Vec<SuggestionHint>,
    pub ambiguous: bool,
}

/// Resolved command segment inside a multi-command sequence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResolvedSegment {
    pub index: usize,
    pub raw: String,
    pub outcome: Result<ResolvedCommand, ResolutionFailure>,
}

/// Output of D4.3 command resolution, ready for D4.4–D4.6 permission & execution checks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ResolvedCommand {
    Command {
        definition: CommandDefinition,
        args: Vec<String>,
        matched_via: MatchKind,
        matched_input: String,
        meta: SourceMeta,
    },
    Multi {
        segments: Vec<ResolvedSegment>,
        meta: SourceMeta,
    },
}

/// Resolves a `ParsedCommand` against `CommandRegistry` using exact ID match
/// first and alias lookup second. Fuzzy matches are returned strictly as
/// `SuggestionHint`s and are never auto-resolved or auto-executed.
pub fn resolve_command(
    parsed: &ParsedCommand,
    registry: &CommandRegistry,
) -> Result<ResolvedCommand, ResolutionFailure> {
    match parsed {
        ParsedCommand::Application { name, args, meta } => resolve_in_category(
            name,
            args.clone(),
            CommandCategory::Application,
            ">",
            meta,
            registry,
        ),

        ParsedCommand::Directory { target, args, meta } => resolve_in_category(
            target,
            args.clone(),
            CommandCategory::Directory,
            "/",
            meta,
            registry,
        ),

        ParsedCommand::Ai { prompt, meta } => {
            resolve_in_category("ask", vec![prompt.clone()], CommandCategory::Ai, "ask>", meta, registry)
        }

        ParsedCommand::Utility { name, args, meta } => resolve_in_category(
            name,
            args.clone(),
            CommandCategory::Utility,
            "",
            meta,
            registry,
        ),

        ParsedCommand::FutureCategory {
            kind,
            payload: _,
            args,
            meta,
        } => {
            let (id, prefix) = match kind {
                FutureCategoryKind::Screenshot => ("screenshot", "screenshot>"),
                FutureCategoryKind::Undo => ("undo", "undo>"),
                FutureCategoryKind::Redo => ("redo", "redo>"),
                FutureCategoryKind::Clipboard => ("clipboard", "clipboard>"),
                FutureCategoryKind::Volume => ("volume", "volume>"),
            };
            resolve_in_category(id, args.clone(), CommandCategory::Future, prefix, meta, registry)
        }

        ParsedCommand::Unknown { token, args, meta } => resolve_unknown(token, args.clone(), meta, registry),

        ParsedCommand::Multi { segments, meta } => {
            let mut resolved_segments = Vec::with_capacity(segments.len());
            for (index, seg) in segments.iter().enumerate() {
                let outcome = resolve_command(seg, registry);
                resolved_segments.push(ResolvedSegment {
                    index,
                    raw: seg.meta().trimmed_input.clone(),
                    outcome,
                });
            }
            Ok(ResolvedCommand::Multi {
                segments: resolved_segments,
                meta: meta.clone(),
            })
        }
    }
}

fn resolve_in_category(
    identifier: &str,
    args: Vec<String>,
    expected_category: CommandCategory,
    prefix: &str,
    meta: &SourceMeta,
    registry: &CommandRegistry,
) -> Result<ResolvedCommand, ResolutionFailure> {
    let key = identifier.trim().to_ascii_lowercase();

    // 1. Exact canonical ID match first.
    if let Some(def) = registry.get_by_id(&key) {
        if def.category == expected_category {
            return finalize_definition(def, args, MatchKind::ExactId, identifier, meta);
        }
    }

    // 2. Exact alias match second.
    if let Some(canonical_id) = registry.resolve_alias(&key) {
        if let Some(def) = registry.get_by_id(canonical_id) {
            if def.category == expected_category {
                return finalize_definition(def, args, MatchKind::Alias, identifier, meta);
            }
        }
    }

    // 3. Unknown in expected category — return non-executing suggestions only.
    let suggestions = find_suggestions(registry, &key, Some(expected_category));
    let ambiguous = suggestions.len() > 1;
    let message = if ambiguous {
        format!(
            "Ambiguous or unknown command \"{prefix}{identifier}\". Did you mean one of: {}?",
            format_suggestion_triggers(&suggestions)
        )
    } else if let Some(only) = suggestions.first() {
        format!(
            "Unknown command \"{prefix}{identifier}\". Did you mean \"{}\"?",
            only.trigger
        )
    } else {
        format!("Unknown command \"{prefix}{identifier}\".")
    };

    Err(ResolutionFailure {
        error: CommandError::new(
            CommandErrorKind::UnknownCommand,
            message,
            &meta.trimmed_input,
            None,
        ),
        suggestions,
        ambiguous,
    })
}

fn resolve_unknown(
    token: &str,
    args: Vec<String>,
    meta: &SourceMeta,
    registry: &CommandRegistry,
) -> Result<ResolvedCommand, ResolutionFailure> {
    let key = token.trim().to_ascii_lowercase();

    // Allow bare utility aliases like `?`, `cls`, or `config` to resolve cleanly.
    if let Some(def) = registry.get_by_id(&key) {
        if def.category == CommandCategory::Utility {
            return finalize_definition(def, args, MatchKind::ExactId, token, meta);
        }
        let hint = build_hint(def);
        return Err(ResolutionFailure {
            error: CommandError::new(
                CommandErrorKind::UnknownCommand,
                format!(
                    "\"{token}\" requires a category prefix. Did you mean \"{}\"?",
                    hint.trigger
                ),
                &meta.trimmed_input,
                None,
            ),
            suggestions: vec![hint],
            ambiguous: false,
        });
    }

    if let Some(canonical_id) = registry.resolve_alias(&key) {
        if let Some(def) = registry.get_by_id(canonical_id) {
            if def.category == CommandCategory::Utility {
                return finalize_definition(def, args, MatchKind::Alias, token, meta);
            }
            let hint = build_hint(def);
            return Err(ResolutionFailure {
                error: CommandError::new(
                    CommandErrorKind::UnknownCommand,
                    format!(
                        "\"{token}\" matches alias for {}. Use \"{}\" instead.",
                        def.display_name, hint.trigger
                    ),
                    &meta.trimmed_input,
                    None,
                ),
                suggestions: vec![hint],
                ambiguous: false,
            });
        }
    }

    let suggestions = find_suggestions(registry, &key, None);
    let ambiguous = suggestions.len() > 1;
    let message = if ambiguous {
        format!(
            "Unknown command \"{token}\". Similar commands: {}.",
            format_suggestion_triggers(&suggestions)
        )
    } else if let Some(only) = suggestions.first() {
        format!(
            "Unknown command \"{token}\". Did you mean \"{}\"?",
            only.trigger
        )
    } else {
        format!("Unknown command \"{token}\". Type \"help\" for available commands.")
    };

    Err(ResolutionFailure {
        error: CommandError::new(
            CommandErrorKind::UnknownCommand,
            message,
            &meta.trimmed_input,
            None,
        ),
        suggestions,
        ambiguous,
    })
}

fn finalize_definition(
    def: &CommandDefinition,
    args: Vec<String>,
    matched_via: MatchKind,
    matched_input: &str,
    meta: &SourceMeta,
) -> Result<ResolvedCommand, ResolutionFailure> {
    match def.status {
        CommandStatus::Available => Ok(ResolvedCommand::Command {
            definition: def.clone(),
            args,
            matched_via,
            matched_input: matched_input.to_string(),
            meta: meta.clone(),
        }),
        CommandStatus::Registered => Err(ResolutionFailure {
            error: CommandError::new(
                CommandErrorKind::CommandUnavailable,
                format!(
                    "\"{}\" is registered in PIVOT, but its execution handler is not enabled yet.",
                    def.display_name
                ),
                &meta.trimmed_input,
                None,
            ),
            suggestions: Vec::new(),
            ambiguous: false,
        }),
        CommandStatus::Planned => Err(ResolutionFailure {
            error: CommandError::new(
                CommandErrorKind::CommandUnavailable,
                format!(
                    "\"{}\" is planned for a future phase and is not available yet.",
                    def.display_name
                ),
                &meta.trimmed_input,
                None,
            ),
            suggestions: Vec::new(),
            ambiguous: false,
        }),
        CommandStatus::Disabled => Err(ResolutionFailure {
            error: CommandError::new(
                CommandErrorKind::CommandUnavailable,
                format!("\"{}\" is currently disabled.", def.display_name),
                &meta.trimmed_input,
                None,
            ),
            suggestions: Vec::new(),
            ambiguous: false,
        }),
    }
}

/// Finds non-executing prefix and substring matches across IDs and aliases.
pub fn find_suggestions(
    registry: &CommandRegistry,
    query: &str,
    category_filter: Option<CommandCategory>,
) -> Vec<SuggestionHint> {
    let q = query.trim().to_ascii_lowercase();
    if q.is_empty() {
        return Vec::new();
    }

    let mut prefix_hits = Vec::new();
    let mut contains_hits = Vec::new();

    for def in registry.list_all() {
        if let Some(cat) = category_filter {
            if def.category != cat {
                continue;
            }
        }

        let id_match = def.id.as_str();
        let is_prefix = id_match.starts_with(&q) || def.aliases.iter().any(|a| a.starts_with(&q));
        let is_contains = !is_prefix
            && (id_match.contains(&q) || def.aliases.iter().any(|a| a.contains(&q)));

        if is_prefix {
            prefix_hits.push(build_hint(def));
        } else if is_contains {
            contains_hits.push(build_hint(def));
        }
    }

    prefix_hits.extend(contains_hits);
    prefix_hits.truncate(MAX_SUGGESTIONS);
    prefix_hits
}

fn build_hint(def: &CommandDefinition) -> SuggestionHint {
    let trigger = match def.category {
        CommandCategory::Application => format!(">{}", def.id),
        CommandCategory::Directory => format!("/{}", def.id),
        CommandCategory::Ai => "ask> ".to_string(),
        CommandCategory::Future => format!("{}>", def.id),
        _ => def.id.clone(),
    };
    SuggestionHint {
        id: def.id.clone(),
        display_name: def.display_name.clone(),
        category: def.category,
        status: def.status,
        trigger,
    }
}

fn format_suggestion_triggers(hints: &[SuggestionHint]) -> String {
    hints
        .iter()
        .map(|h| h.trigger.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command_engine::parser::parse_command;

    fn default_reg() -> CommandRegistry {
        CommandRegistry::with_defaults()
    }

    #[test]
    fn resolves_exact_available_utility_command() {
        let reg = default_reg();
        let parsed = parse_command("help").unwrap();
        let resolved = resolve_command(&parsed, &reg).expect("help resolves");
        match resolved {
            ResolvedCommand::Command {
                definition,
                matched_via,
                ..
            } => {
                assert_eq!(definition.id, "help");
                assert_eq!(matched_via, MatchKind::ExactId);
            }
            _ => panic!("expected Command"),
        }
    }

    #[test]
    fn resolves_utility_aliases_from_unknown_bare_tokens() {
        let reg = default_reg();
        for (input, expected_id) in [("?", "help"), ("cls", "clear"), ("CONFIG", "settings")] {
            let parsed = parse_command(input).unwrap();
            let resolved = resolve_command(&parsed, &reg).expect("alias resolves");
            match resolved {
                ResolvedCommand::Command {
                    definition,
                    matched_via,
                    ..
                } => {
                    assert_eq!(definition.id, expected_id);
                    assert_eq!(matched_via, MatchKind::Alias);
                }
                _ => panic!("expected Command"),
            }
        }
    }

    #[test]
    fn reports_registered_whatsapp_as_unavailable_and_resolves_allowlisted_apps() {
        let reg = default_reg();
        let wa_parsed = parse_command(">whatsapp").unwrap();
        let wa_fail = resolve_command(&wa_parsed, &reg).unwrap_err();
        assert_eq!(wa_fail.error.kind, CommandErrorKind::CommandUnavailable);
        assert!(wa_fail.error.message.contains("registered"));

        for (input, expected_id) in [
            (">chrome", "chrome"),
            (">googlechrome", "chrome"),
            (">texteditor", "notepad"),
            (">calc", "calculator"),
            (">code", "vscode"),
            (">yt", "youtube"),
        ] {
            let parsed = parse_command(input).unwrap();
            let resolved = resolve_command(&parsed, &reg).expect("app resolves");
            match resolved {
                ResolvedCommand::Command { definition, .. } => {
                    assert_eq!(definition.id, expected_id);
                    assert_eq!(definition.status, CommandStatus::Available);
                }
                _ => panic!("expected Command"),
            }
        }
    }

    #[test]
    fn reports_planned_ai_and_future_commands_as_unavailable() {
        let reg = default_reg();
        for input in ["ask> What is Java?", "screenshot>"] {
            let parsed = parse_command(input).unwrap();
            let failure = resolve_command(&parsed, &reg).unwrap_err();
            assert_eq!(failure.error.kind, CommandErrorKind::CommandUnavailable);
            assert!(failure.error.message.contains("planned"));
        }

        // Directories are Available in D5.1 (and aliases like `/docs` resolve cleanly).
        for (input, expected_id) in [
            ("/downloads", "downloads"),
            ("/desktop", "desktop"),
            ("/docs", "documents"),
        ] {
            let parsed = parse_command(input).unwrap();
            let resolved = resolve_command(&parsed, &reg).expect("directory resolves");
            match resolved {
                ResolvedCommand::Command { definition, .. } => {
                    assert_eq!(definition.id, expected_id);
                    assert_eq!(definition.status, CommandStatus::Available);
                }
                _ => panic!("expected Command"),
            }
        }
    }

    #[test]
    fn reports_disabled_command_as_unavailable() {
        let mut reg = default_reg();
        reg.set_status("help", CommandStatus::Disabled).unwrap();
        let parsed = parse_command("help").unwrap();
        let failure = resolve_command(&parsed, &reg).unwrap_err();
        assert_eq!(failure.error.kind, CommandErrorKind::CommandUnavailable);
        assert!(failure.error.message.contains("disabled"));
    }

    #[test]
    fn suggests_single_close_match_without_auto_resolving() {
        let reg = default_reg();
        let parsed = parse_command(">chrom").unwrap();
        let failure = resolve_command(&parsed, &reg).unwrap_err();
        assert_eq!(failure.error.kind, CommandErrorKind::UnknownCommand);
        assert!(!failure.ambiguous);
        assert_eq!(failure.suggestions.len(), 1);
        assert_eq!(failure.suggestions[0].trigger, ">chrome");
    }

    #[test]
    fn flags_ambiguous_prefix_with_multiple_suggestions() {
        let reg = default_reg();
        let parsed = parse_command(">c").unwrap();
        let failure = resolve_command(&parsed, &reg).unwrap_err();
        assert_eq!(failure.error.kind, CommandErrorKind::UnknownCommand);
        assert!(failure.ambiguous);
        let ids: Vec<&str> = failure.suggestions.iter().map(|s| s.id.as_str()).collect();
        assert!(ids.contains(&"chrome"));
        assert!(ids.contains(&"calculator"));
    }

    #[test]
    fn prevents_cross_category_resolution_mismatch() {
        let reg = default_reg();
        // `help` is Utility, so `>help` must NOT resolve it as an Application.
        let parsed = parse_command(">help").unwrap();
        let failure = resolve_command(&parsed, &reg).unwrap_err();
        assert_eq!(failure.error.kind, CommandErrorKind::UnknownCommand);

        // Bare non-utility alias `googlechrome` must guide the user to `>chrome`.
        let bare = parse_command("googlechrome").unwrap();
        let bare_fail = resolve_command(&bare, &reg).unwrap_err();
        assert_eq!(bare_fail.error.kind, CommandErrorKind::UnknownCommand);
        assert_eq!(bare_fail.suggestions[0].trigger, ">chrome");
    }

    #[test]
    fn resolves_multi_command_segments_independently() {
        let reg = default_reg();
        let parsed = parse_command("whatsapp + nope + help").unwrap();
        let resolved = resolve_command(&parsed, &reg).expect("multi container resolves");
        match resolved {
            ResolvedCommand::Multi { segments, .. } => {
                assert_eq!(segments.len(), 3);
                assert_eq!(
                    segments[0].outcome.as_ref().unwrap_err().error.kind,
                    CommandErrorKind::CommandUnavailable
                );
                assert_eq!(
                    segments[1].outcome.as_ref().unwrap_err().error.kind,
                    CommandErrorKind::UnknownCommand
                );
                assert!(segments[2].outcome.is_ok());
            }
            _ => panic!("expected Multi"),
        }
    }
}
