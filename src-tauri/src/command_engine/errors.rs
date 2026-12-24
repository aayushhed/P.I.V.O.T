use serde::{Deserialize, Serialize};
use std::fmt;

/// Error categories defined for the PIVOT command engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CommandErrorKind {
    EmptyInput,
    UnknownCommand,
    InvalidSyntax,
    InvalidArguments,
    CommandUnavailable,
    PermissionDenied,
    ConfirmationRequired,
    ExecutionFailed,
    Cancelled,
}

/// Structured command-engine error preserving input context for clear reporting.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandError {
    pub kind: CommandErrorKind,
    pub message: String,
    pub input: String,
    pub position: Option<usize>,
}

impl CommandError {
    pub fn new(
        kind: CommandErrorKind,
        message: impl Into<String>,
        input: impl Into<String>,
        position: Option<usize>,
    ) -> Self {
        Self {
            kind,
            message: message.into(),
            input: input.into(),
            position,
        }
    }

    pub fn empty_input(input: impl Into<String>) -> Self {
        Self::new(
            CommandErrorKind::EmptyInput,
            "Command input is empty.",
            input,
            Some(0),
        )
    }

    pub fn invalid_syntax(
        input: impl Into<String>,
        message: impl Into<String>,
        position: Option<usize>,
    ) -> Self {
        Self::new(CommandErrorKind::InvalidSyntax, message, input, position)
    }
}

impl fmt::Display for CommandError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.position {
            Some(pos) => write!(f, "[{:?} @ {}] {}", self.kind, pos, self.message),
            None => write!(f, "[{:?}] {}", self.kind, self.message),
        }
    }
}

impl std::error::Error for CommandError {}
