use super::ast::{FutureCategoryKind, ParsedCommand, SourceMeta};
use super::errors::CommandError;
use super::registry::DEFAULT_UTILITY_IDS;

const FUTURE_PREFIXES: &[(&str, FutureCategoryKind)] = &[
    ("screenshot>", FutureCategoryKind::Screenshot),
    ("clipboard>", FutureCategoryKind::Clipboard),
    ("volume>", FutureCategoryKind::Volume),
    ("undo>", FutureCategoryKind::Undo),
    ("redo>", FutureCategoryKind::Redo),
];

/// Parses raw user input into a structured `ParsedCommand` AST without
/// performing resolution or executing any actions.
pub fn parse_command(raw: &str) -> Result<ParsedCommand, CommandError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CommandError::empty_input(raw));
    }

    // Named free-text AI prefix (`ask>`) is matched before `+` splitting so
    // prompts like `ask> What is 2 + 2?` or `ask> What's C++?` remain intact.
    if has_prefix_ci(trimmed, "ask>") {
        return parse_ai_command(raw, trimmed);
    }

    // Check for quote-aware top-level `+` multi-command separators.
    let segments = split_multi_segments(raw, trimmed)?;
    if segments.len() > 1 {
        let mut parsed_segments = Vec::with_capacity(segments.len());
        for (offset, seg_raw) in segments {
            let seg_trimmed = seg_raw.trim();
            if seg_trimmed.is_empty() {
                return Err(CommandError::invalid_syntax(
                    raw,
                    "Empty command segment around '+' separator.",
                    Some(offset),
                ));
            }
            let leading_ws = seg_raw.len() - seg_raw.trim_start().len();
            let parsed = parse_single_segment(seg_raw, true).map_err(|mut err| {
                err.position = err.position.map(|p| offset + leading_ws + p);
                err
            })?;
            parsed_segments.push(parsed);
        }

        return Ok(ParsedCommand::Multi {
            segments: parsed_segments,
            meta: SourceMeta::from_raw(raw),
        });
    }

    parse_single_segment(raw, false)
}

fn parse_ai_command(raw: &str, trimmed: &str) -> Result<ParsedCommand, CommandError> {
    let prompt = trimmed["ask>".len()..].trim();
    if prompt.is_empty() {
        return Err(CommandError::invalid_syntax(
            raw,
            "AI command 'ask>' requires a prompt.",
            Some("ask>".len()),
        ));
    }

    Ok(ParsedCommand::Ai {
        prompt: prompt.to_string(),
        meta: SourceMeta::from_raw(raw),
    })
}

fn parse_single_segment(raw: &str, in_multi: bool) -> Result<ParsedCommand, CommandError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(CommandError::empty_input(raw));
    }

    let meta = SourceMeta::from_raw(raw);

    // Longest named prefixes first so `ask>` / `screenshot>` never fall through to `>`.
    if has_prefix_ci(trimmed, "ask>") {
        return parse_ai_command(raw, trimmed);
    }

    for &(prefix, kind) in FUTURE_PREFIXES {
        if has_prefix_ci(trimmed, prefix) {
            let rest = trimmed[prefix.len()..].trim();
            let args = if rest.is_empty() {
                Vec::new()
            } else {
                tokenize_args(raw, rest, prefix.len())?
            };
            return Ok(ParsedCommand::FutureCategory {
                kind,
                payload: rest.to_string(),
                args,
                meta,
            });
        }
    }

    // Application prefix: `>chrome`, `>notepad "My File.txt"`
    if let Some(after_gt) = trimmed.strip_prefix('>') {
        let rest = after_gt.trim();
        if rest.is_empty() {
            return Err(CommandError::invalid_syntax(
                raw,
                "Application command '>' requires a command name.",
                Some(1),
            ));
        }
        if rest.starts_with('>') {
            return Err(CommandError::invalid_syntax(
                raw,
                "Malformed application command prefix '>>'.",
                Some(1),
            ));
        }

        let tokens = tokenize_args(raw, rest, 1)?;
        let (first, tail) = split_first_token(tokens, raw)?;
        if !is_valid_identifier(&first) {
            return Err(CommandError::invalid_syntax(
                raw,
                format!("Invalid application command identifier \"{first}\"."),
                Some(1),
            ));
        }

        return Ok(ParsedCommand::Application {
            name: first.to_ascii_lowercase(),
            args: tail,
            meta,
        });
    }

    // Directory prefix: `/downloads`, `/"My Folder"`
    if let Some(after_slash) = trimmed.strip_prefix('/') {
        let rest = after_slash.trim();
        if rest.is_empty() {
            return Err(CommandError::invalid_syntax(
                raw,
                "Directory command '/' requires a target folder or path.",
                Some(1),
            ));
        }
        if rest.starts_with('/') {
            return Err(CommandError::invalid_syntax(
                raw,
                "Malformed directory command prefix '//'.",
                Some(1),
            ));
        }

        let tokens = tokenize_args(raw, rest, 1)?;
        let (target, tail) = split_first_token(tokens, raw)?;
        return Ok(ParsedCommand::Directory {
            target,
            args: tail,
            meta,
        });
    }

    // Unprefixed command: utility command, bare app identifier inside multi-command, or unknown.
    let tokens = tokenize_args(raw, trimmed, 0)?;
    let (first, tail) = split_first_token(tokens, raw)?;
    let lower = first.to_ascii_lowercase();

    if DEFAULT_UTILITY_IDS.contains(&lower.as_str()) {
        return Ok(ParsedCommand::Utility {
            name: lower,
            args: tail,
            meta,
        });
    }

    if in_multi && tail.is_empty() && is_valid_identifier(&first) {
        return Ok(ParsedCommand::Application {
            name: lower,
            args: Vec::new(),
            meta,
        });
    }

    Ok(ParsedCommand::Unknown {
        token: first,
        args: tail,
        meta,
    })
}

fn split_first_token(tokens: Vec<String>, raw: &str) -> Result<(String, Vec<String>), CommandError> {
    let mut iter = tokens.into_iter();
    let first = iter
        .next()
        .ok_or_else(|| CommandError::empty_input(raw))?;
    Ok((first, iter.collect()))
}

fn has_prefix_ci(text: &str, prefix: &str) -> bool {
    text.get(..prefix.len())
        .map(|slice| slice.eq_ignore_ascii_case(prefix))
        .unwrap_or(false)
}

fn is_valid_identifier(token: &str) -> bool {
    let mut chars = token.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_ascii_alphanumeric() {
        return false;
    }
    chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// Splits `trimmed` on unquoted `+` separators, returning `(byte_offset, segment)` pairs.
fn split_multi_segments<'a>(
    raw: &str,
    trimmed: &'a str,
) -> Result<Vec<(usize, &'a str)>, CommandError> {
    let mut segments = Vec::new();
    let mut start = 0usize;
    let mut in_quote: Option<(char, usize)> = None;
    let mut escaped = false;

    for (idx, ch) in trimmed.char_indices() {
        if let Some((quote_ch, _)) = in_quote {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == quote_ch {
                in_quote = None;
            }
            continue;
        }

        if ch == '"' || ch == '\'' {
            in_quote = Some((ch, idx));
            continue;
        }

        if ch == '+' {
            segments.push((start, &trimmed[start..idx]));
            start = idx + ch.len_utf8();
        }
    }

    if let Some((quote_ch, quote_pos)) = in_quote {
        return Err(CommandError::invalid_syntax(
            raw,
            format!("Unclosed quotation mark ({quote_ch})."),
            Some(quote_pos),
        ));
    }

    segments.push((start, &trimmed[start..]));
    Ok(segments)
}

/// Quote-aware argument tokenizer preserving exact argument casing.
/// Backslash escaping is active inside quotes so Windows paths outside quotes
/// (e.g., `C:\Users\name`) are preserved verbatim.
fn tokenize_args(
    raw: &str,
    input: &str,
    base_offset: usize,
) -> Result<Vec<String>, CommandError> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_token = false;
    let mut in_quote: Option<(char, usize)> = None;
    let mut escaped = false;

    for (idx, ch) in input.char_indices() {
        if let Some((quote_ch, _)) = in_quote {
            if escaped {
                current.push(ch);
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == quote_ch {
                in_quote = None;
            } else {
                current.push(ch);
            }
            continue;
        }

        if ch == '"' || ch == '\'' {
            in_token = true;
            in_quote = Some((ch, idx));
            continue;
        }

        if ch.is_whitespace() {
            if in_token {
                tokens.push(std::mem::take(&mut current));
                in_token = false;
            }
            continue;
        }

        in_token = true;
        current.push(ch);
    }

    if let Some((quote_ch, quote_pos)) = in_quote {
        return Err(CommandError::invalid_syntax(
            raw,
            format!("Unclosed quotation mark ({quote_ch})."),
            Some(base_offset + quote_pos),
        ));
    }

    if in_token {
        tokens.push(current);
    }

    Ok(tokens)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command_engine::ast::CommandCategory;
    use crate::command_engine::errors::CommandErrorKind;

    #[test]
    fn parses_application_command_with_case_insensitive_prefix() {
        let cmd = parse_command("  >Chrome  ").expect("valid app command");
        assert_eq!(cmd.category(), CommandCategory::Application);
        assert_eq!(cmd.meta().raw_input, "  >Chrome  ");
        assert_eq!(cmd.meta().trimmed_input, ">Chrome");
        match cmd {
            ParsedCommand::Application { name, args, .. } => {
                assert_eq!(name, "chrome");
                assert!(args.is_empty());
            }
            _ => panic!("expected Application variant"),
        }
    }

    #[test]
    fn parses_application_command_with_quoted_arguments_preserving_case() {
        let cmd = parse_command(r#">notepad "My Project Notes.txt" 'Read Only'"#)
            .expect("valid app command with quoted args");
        match cmd {
            ParsedCommand::Application { name, args, .. } => {
                assert_eq!(name, "notepad");
                assert_eq!(args, vec!["My Project Notes.txt", "Read Only"]);
            }
            _ => panic!("expected Application variant"),
        }
    }

    #[test]
    fn parses_escaped_quote_inside_argument() {
        let cmd = parse_command(r#">notepad "Say \"Hello\"""#).expect("valid escaped quote");
        match cmd {
            ParsedCommand::Application { name, args, .. } => {
                assert_eq!(name, "notepad");
                assert_eq!(args, vec![r#"Say "Hello""#]);
            }
            _ => panic!("expected Application variant"),
        }
    }

    #[test]
    fn preserves_windows_backslash_path_outside_quotes() {
        let cmd = parse_command(r#"/C:\Users\Aayush\Downloads"#).expect("valid directory path");
        match cmd {
            ParsedCommand::Directory { target, args, .. } => {
                assert_eq!(target, r#"C:\Users\Aayush\Downloads"#);
                assert!(args.is_empty());
            }
            _ => panic!("expected Directory variant"),
        }
    }

    #[test]
    fn parses_directory_command_and_quoted_folder_name() {
        let cmd = parse_command(r#"/"My Documents""#).expect("valid quoted directory");
        match cmd {
            ParsedCommand::Directory { target, args, .. } => {
                assert_eq!(target, "My Documents");
                assert!(args.is_empty());
            }
            _ => panic!("expected Directory variant"),
        }
    }

    #[test]
    fn parses_ai_command_preserving_prompt_apostrophe_and_plus() {
        let cmd = parse_command("ASK> What's 2 + 2 in C++?").expect("valid ai command");
        assert_eq!(cmd.category(), CommandCategory::Ai);
        match cmd {
            ParsedCommand::Ai { prompt, .. } => {
                assert_eq!(prompt, "What's 2 + 2 in C++?");
            }
            _ => panic!("expected Ai variant"),
        }
    }

    #[test]
    fn parses_utility_commands_case_insensitively() {
        for util in ["help", "STATUS", "History", "clear", "Greet", "settings"] {
            let cmd = parse_command(util).expect("valid utility command");
            assert_eq!(cmd.category(), CommandCategory::Utility);
            match cmd {
                ParsedCommand::Utility { name, .. } => {
                    assert_eq!(name, util.to_ascii_lowercase());
                }
                _ => panic!("expected Utility variant"),
            }
        }
    }

    #[test]
    fn parses_future_category_prefixes_before_app_prefix() {
        let shot = parse_command("SCREENSHOT> Active Window").expect("valid screenshot");
        match shot {
            ParsedCommand::FutureCategory {
                kind,
                payload,
                args,
                ..
            } => {
                assert_eq!(kind, FutureCategoryKind::Screenshot);
                assert_eq!(payload, "Active Window");
                assert_eq!(args, vec!["Active", "Window"]);
            }
            _ => panic!("expected FutureCategory"),
        }

        let undo = parse_command("undo>").expect("valid undo");
        match undo {
            ParsedCommand::FutureCategory { kind, payload, .. } => {
                assert_eq!(kind, FutureCategoryKind::Undo);
                assert_eq!(payload, "");
            }
            _ => panic!("expected FutureCategory"),
        }
    }

    #[test]
    fn parses_multi_command_with_bare_and_prefixed_segments() {
        let cmd = parse_command("chrome + youtube").expect("valid multi command");
        assert_eq!(cmd.category(), CommandCategory::Multi);
        match cmd {
            ParsedCommand::Multi { segments, .. } => {
                assert_eq!(segments.len(), 2);
                assert!(matches!(
                    &segments[0],
                    ParsedCommand::Application { name, .. } if name == "chrome"
                ));
                assert!(matches!(
                    &segments[1],
                    ParsedCommand::Application { name, .. } if name == "youtube"
                ));
            }
            _ => panic!("expected Multi variant"),
        }

        let mixed = parse_command(">chrome + /downloads").expect("valid mixed multi command");
        match mixed {
            ParsedCommand::Multi { segments, .. } => {
                assert_eq!(segments.len(), 2);
                assert_eq!(segments[0].category(), CommandCategory::Application);
                assert_eq!(segments[1].category(), CommandCategory::Directory);
            }
            _ => panic!("expected Multi variant"),
        }
    }

    #[test]
    fn ignores_plus_separator_inside_quotes() {
        let cmd = parse_command(r#">notepad "A + B""#).expect("plus in quotes must not split");
        assert_eq!(cmd.category(), CommandCategory::Application);
        match cmd {
            ParsedCommand::Application { name, args, .. } => {
                assert_eq!(name, "notepad");
                assert_eq!(args, vec!["A + B"]);
            }
            _ => panic!("expected single Application command"),
        }
    }

    #[test]
    fn classifies_unrecognized_input_as_unknown() {
        let cmd = parse_command("hello world").expect("unknown parses without executing");
        assert_eq!(cmd.category(), CommandCategory::Unknown);
        match cmd {
            ParsedCommand::Unknown { token, args, .. } => {
                assert_eq!(token, "hello");
                assert_eq!(args, vec!["world"]);
            }
            _ => panic!("expected Unknown variant"),
        }
    }

    #[test]
    fn rejects_empty_and_whitespace_input() {
        assert_eq!(
            parse_command("").unwrap_err().kind,
            CommandErrorKind::EmptyInput
        );
        assert_eq!(
            parse_command("   \t\n  ").unwrap_err().kind,
            CommandErrorKind::EmptyInput
        );
    }

    #[test]
    fn rejects_malformed_prefixes_and_unclosed_quotes() {
        for bad in [">", ">   ", ">>chrome", "/", "//downloads", "ask>", "ask>   ", ">!bad", r#">notepad "unclosed"#] {
            let err = parse_command(bad).expect_err(&format!("expected error for: {bad}"));
            assert_eq!(err.kind, CommandErrorKind::InvalidSyntax, "input was: {bad}");
        }
    }

    #[test]
    fn rejects_empty_segments_in_multi_command() {
        for bad in ["chrome +", "+ youtube", "chrome + + youtube", "chrome +   "] {
            let err = parse_command(bad).expect_err(&format!("expected error for: {bad}"));
            assert_eq!(err.kind, CommandErrorKind::InvalidSyntax, "input was: {bad}");
        }
    }

    #[test]
    fn keeps_partial_app_command_distinct_without_fuzzy_matching() {
        let cmd = parse_command(">chrom").expect("syntactically valid identifier");
        match cmd {
            ParsedCommand::Application { name, .. } => assert_eq!(name, "chrom"),
            _ => panic!("expected Application with raw identifier 'chrom'"),
        }
    }

    #[test]
    fn splits_multi_command_while_preserving_plus_inside_quoted_segment_arg() {
        let cmd =
            parse_command(r#">notepad "A + B" + >chrome"#).expect("valid quoted multi command");
        match cmd {
            ParsedCommand::Multi { segments, .. } => {
                assert_eq!(segments.len(), 2);
                assert!(matches!(
                    &segments[0],
                    ParsedCommand::Application { name, args, .. }
                        if name == "notepad" && args == &vec!["A + B".to_string()]
                ));
                assert!(matches!(
                    &segments[1],
                    ParsedCommand::Application { name, args, .. }
                        if name == "chrome" && args.is_empty()
                ));
            }
            _ => panic!("expected Multi variant"),
        }
    }

    #[test]
    fn reports_exact_position_for_malformed_second_multi_segment() {
        let err = parse_command("chrome + >").expect_err("expected invalid syntax");
        assert_eq!(err.kind, CommandErrorKind::InvalidSyntax);
        assert_eq!(err.position, Some(10));
    }
}
