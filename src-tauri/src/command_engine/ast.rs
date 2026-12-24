use serde::{Deserialize, Serialize};

/// High-level command category used across parser, registry, resolver, and UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CommandCategory {
    Application,
    Directory,
    Ai,
    Utility,
    Future,
    Multi,
    Unknown,
}

/// Reserved command categories planned for post-Phase 4 milestones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FutureCategoryKind {
    Screenshot,
    Undo,
    Redo,
    Clipboard,
    Volume,
}

/// Original and trimmed user input attached to every parsed AST node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SourceMeta {
    pub raw_input: String,
    pub trimmed_input: String,
}

impl SourceMeta {
    pub fn from_raw(raw: &str) -> Self {
        Self {
            raw_input: raw.to_string(),
            trimmed_input: raw.trim().to_string(),
        }
    }
}

/// Structured AST produced by the D4.1 command parser.
///
/// The parser only classifies and validates syntax — it never resolves aliases
/// or executes operating-system actions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum ParsedCommand {
    Application {
        name: String,
        args: Vec<String>,
        meta: SourceMeta,
    },
    Directory {
        target: String,
        args: Vec<String>,
        meta: SourceMeta,
    },
    Ai {
        prompt: String,
        meta: SourceMeta,
    },
    Utility {
        name: String,
        args: Vec<String>,
        meta: SourceMeta,
    },
    FutureCategory {
        kind: FutureCategoryKind,
        payload: String,
        args: Vec<String>,
        meta: SourceMeta,
    },
    Multi {
        segments: Vec<ParsedCommand>,
        meta: SourceMeta,
    },
    Unknown {
        token: String,
        args: Vec<String>,
        meta: SourceMeta,
    },
}

impl ParsedCommand {
    pub fn category(&self) -> CommandCategory {
        match self {
            ParsedCommand::Application { .. } => CommandCategory::Application,
            ParsedCommand::Directory { .. } => CommandCategory::Directory,
            ParsedCommand::Ai { .. } => CommandCategory::Ai,
            ParsedCommand::Utility { .. } => CommandCategory::Utility,
            ParsedCommand::FutureCategory { .. } => CommandCategory::Future,
            ParsedCommand::Multi { .. } => CommandCategory::Multi,
            ParsedCommand::Unknown { .. } => CommandCategory::Unknown,
        }
    }

    pub fn meta(&self) -> &SourceMeta {
        match self {
            ParsedCommand::Application { meta, .. }
            | ParsedCommand::Directory { meta, .. }
            | ParsedCommand::Ai { meta, .. }
            | ParsedCommand::Utility { meta, .. }
            | ParsedCommand::FutureCategory { meta, .. }
            | ParsedCommand::Multi { meta, .. }
            | ParsedCommand::Unknown { meta, .. } => meta,
        }
    }
}
