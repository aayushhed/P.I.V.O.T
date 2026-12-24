use super::ast::CommandCategory;
use super::errors::{CommandError, CommandErrorKind};
use super::permissions::ConfirmationRequest;
use super::resolver::{ResolutionFailure, SuggestionHint};
use serde::{Deserialize, Serialize};

/// Overall outcome status returned by the PIVOT command engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ResultStatus {
    Success,
    Error,
    NeedsConfirmation,
    Cancelled,
}

/// UI-layer action hint returned by pure backend handlers so frontend views
/// remain decoupled from command resolution and execution logic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum UiAction {
    ClearTerminal,
    OpenSettings,
    ShowGreeting,
    ShowHistory { limit: Option<usize> },
    ShowStatus,
}

/// Per-segment outcome for sequential multi-command execution (used in D4.5).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SegmentResult {
    pub index: usize,
    pub raw: String,
    pub command_id: Option<String>,
    pub status: ResultStatus,
    pub message: String,
    pub ui_action: Option<UiAction>,
    pub error: Option<CommandError>,
    pub suggestions: Vec<SuggestionHint>,
}

/// Structured command-engine response returned over Tauri IPC.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandResult {
    pub status: ResultStatus,
    pub raw_input: String,
    pub command_id: Option<String>,
    pub category: Option<CommandCategory>,
    pub message: String,
    pub ui_action: Option<UiAction>,
    pub error: Option<CommandError>,
    pub suggestions: Vec<SuggestionHint>,
    pub segments: Vec<SegmentResult>,
    #[serde(default)]
    pub confirmation: Option<ConfirmationRequest>,
}

impl CommandResult {
    pub fn success(
        raw_input: impl Into<String>,
        command_id: impl Into<String>,
        category: CommandCategory,
        message: impl Into<String>,
        ui_action: Option<UiAction>,
    ) -> Self {
        Self {
            status: ResultStatus::Success,
            raw_input: raw_input.into(),
            command_id: Some(command_id.into()),
            category: Some(category),
            message: message.into(),
            ui_action,
            error: None,
            suggestions: Vec::new(),
            segments: Vec::new(),
            confirmation: None,
        }
    }

    pub fn error(
        raw_input: impl Into<String>,
        command_id: Option<String>,
        category: Option<CommandCategory>,
        error: CommandError,
        suggestions: Vec<SuggestionHint>,
    ) -> Self {
        let message = error.message.clone();
        Self {
            status: ResultStatus::Error,
            raw_input: raw_input.into(),
            command_id,
            category,
            message,
            ui_action: None,
            error: Some(error),
            suggestions,
            segments: Vec::new(),
            confirmation: None,
        }
    }

    pub fn confirmation_required(
        raw_input: impl Into<String>,
        command_id: impl Into<String>,
        category: CommandCategory,
        message: impl Into<String>,
    ) -> Self {
        let msg = message.into();
        let raw = raw_input.into();
        let err = CommandError::new(CommandErrorKind::ConfirmationRequired, msg.clone(), &raw, None);
        Self {
            status: ResultStatus::NeedsConfirmation,
            raw_input: raw,
            command_id: Some(command_id.into()),
            category: Some(category),
            message: msg,
            ui_action: None,
            error: Some(err),
            suggestions: Vec::new(),
            segments: Vec::new(),
            confirmation: None,
        }
    }

    pub fn cancelled(
        raw_input: impl Into<String>,
        command_id: Option<String>,
        category: Option<CommandCategory>,
        message: impl Into<String>,
    ) -> Self {
        let msg = message.into();
        let raw = raw_input.into();
        let err = CommandError::new(CommandErrorKind::Cancelled, msg.clone(), &raw, None);
        Self {
            status: ResultStatus::Cancelled,
            raw_input: raw,
            command_id,
            category,
            message: msg,
            ui_action: None,
            error: Some(err),
            suggestions: Vec::new(),
            segments: Vec::new(),
            confirmation: None,
        }
    }

    pub fn from_resolution_failure(raw_input: impl Into<String>, failure: ResolutionFailure) -> Self {
        Self::error(raw_input, None, None, failure.error, failure.suggestions)
    }
}
