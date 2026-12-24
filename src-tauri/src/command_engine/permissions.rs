use super::ast::SourceMeta;
use super::errors::{CommandError, CommandErrorKind};
use super::registry::{CommandDefinition, PermissionLevel};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

pub const CONFIRMATION_TOKEN_BYTES: usize = 32; // 256 bits of OS CSPRNG entropy
pub const DEFAULT_CONFIRMATION_TTL: Duration = Duration::from_secs(120);
pub const DEFAULT_MAX_PENDING_CONFIRMATIONS: usize = 32;

/// Structured confirmation challenge issued when an action needs explicit approval.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConfirmationRequest {
    pub token: String,
    pub command_id: String,
    pub raw_input: String,
    pub reason: String,
}

/// Outcome of evaluating a command against the active `PermissionManager` policy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PermissionDecision {
    Allow,
    Deny(CommandError),
    RequireConfirmation { reason: String },
}

/// Policy evaluator enforcing command permission levels, explicit denylists,
/// and per-command confirmation overrides.
#[derive(Debug, Clone)]
pub struct PermissionManager {
    pub allow_standard: bool,
    pub allow_restricted: bool,
    blocked_commands: BTreeSet<String>,
    force_confirm_commands: BTreeSet<String>,
}

impl Default for PermissionManager {
    fn default() -> Self {
        Self {
            allow_standard: true,
            allow_restricted: false,
            blocked_commands: BTreeSet::new(),
            force_confirm_commands: BTreeSet::new(),
        }
    }
}

impl PermissionManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn from_allow_restricted(allow_restricted: bool) -> Self {
        Self {
            allow_restricted,
            ..Self::default()
        }
    }

    pub fn block_command(&mut self, command_id: impl Into<String>) {
        self.blocked_commands
            .insert(command_id.into().trim().to_ascii_lowercase());
    }

    pub fn unblock_command(&mut self, command_id: &str) -> bool {
        self.blocked_commands
            .remove(&command_id.trim().to_ascii_lowercase())
    }

    pub fn require_confirmation_for(&mut self, command_id: impl Into<String>) {
        self.force_confirm_commands
            .insert(command_id.into().trim().to_ascii_lowercase());
    }

    pub fn evaluate(
        &self,
        definition: &CommandDefinition,
        meta: &SourceMeta,
        already_confirmed: bool,
    ) -> PermissionDecision {
        let id = definition.id.to_ascii_lowercase();

        // 1. Explicit denylist always wins — even over Safe commands or confirmation.
        if self.blocked_commands.contains(&id) {
            return PermissionDecision::Deny(CommandError::new(
                CommandErrorKind::PermissionDenied,
                format!("Command \"{}\" is blocked by security policy.", definition.id),
                &meta.trimmed_input,
                None,
            ));
        }

        // 2. Permission-level access gates.
        match definition.permission {
            PermissionLevel::Restricted if !self.allow_restricted => {
                return PermissionDecision::Deny(CommandError::new(
                    CommandErrorKind::PermissionDenied,
                    format!(
                        "Permission denied for \"{}\" (requires restricted access approval).",
                        definition.id
                    ),
                    &meta.trimmed_input,
                    None,
                ));
            }
            PermissionLevel::Standard if !self.allow_standard => {
                return PermissionDecision::Deny(CommandError::new(
                    CommandErrorKind::PermissionDenied,
                    format!(
                        "Permission denied for \"{}\" (standard desktop actions are disabled).",
                        definition.id
                    ),
                    &meta.trimmed_input,
                    None,
                ));
            }
            _ => {}
        }

        // 3. Explicit confirmation checks for destructive or overridden commands.
        let needs_confirm = definition.permission == PermissionLevel::ConfirmRequired
            || self.force_confirm_commands.contains(&id);
        if needs_confirm && !already_confirmed {
            return PermissionDecision::RequireConfirmation {
                reason: format!(
                    "Explicit confirmation is required before executing \"{}\".",
                    definition.id
                ),
            };
        }

        PermissionDecision::Allow
    }
}

/// Reason why consuming or cancelling a pending confirmation token was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenConsumeError {
    InvalidOrExpired,
    WrongWindow,
}

/// Internal pending confirmation record tracking expiry, insertion order,
/// originating window identity, and optional multi-command resume index.
#[derive(Debug, Clone)]
pub struct PendingConfirmation {
    pub request: ConfirmationRequest,
    pub segment_index: Option<usize>,
    pub origin_window: String,
    created_seq: u64,
    expires_at: Instant,
}

/// In-memory manager issuing OS CSPRNG-backed (256-bit via `getrandom`),
/// single-use, expiring, window-bound confirmation tokens scoped to a command ID
/// with a bounded pending queue.
#[derive(Debug)]
pub struct ConfirmationManager {
    pending: BTreeMap<String, PendingConfirmation>,
    next_seq: u64,
    ttl: Duration,
    max_pending: usize,
}

fn encode_hex_lower(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for &b in bytes {
        out.push(HEX[(b >> 4) as usize] as char);
        out.push(HEX[(b & 0x0f) as usize] as char);
    }
    out
}

impl Default for ConfirmationManager {
    fn default() -> Self {
        Self {
            pending: BTreeMap::new(),
            next_seq: 0,
            ttl: DEFAULT_CONFIRMATION_TTL,
            max_pending: DEFAULT_MAX_PENDING_CONFIRMATIONS,
        }
    }
}

impl ConfirmationManager {
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a manager with explicit TTL and pending-entry capacity limits.
    pub fn with_limits(ttl: Duration, max_pending: usize) -> Self {
        Self {
            pending: BTreeMap::new(),
            next_seq: 0,
            ttl,
            max_pending: max_pending.max(1),
        }
    }

    fn prune_expired(&mut self) {
        let now = Instant::now();
        self.pending.retain(|_, entry| now < entry.expires_at);
    }

    fn evict_oldest_if_full(&mut self) {
        while self.pending.len() >= self.max_pending {
            let oldest_key = self
                .pending
                .iter()
                .min_by_key(|(_, entry)| entry.created_seq)
                .map(|(key, _)| key.clone());
            if let Some(key) = oldest_key {
                self.pending.remove(&key);
            } else {
                break;
            }
        }
    }

    fn generate_token(&mut self) -> Result<String, CommandError> {
        let mut bytes = [0u8; CONFIRMATION_TOKEN_BYTES];
        loop {
            getrandom::fill(&mut bytes).map_err(|err| {
                CommandError::new(
                    CommandErrorKind::ExecutionFailed,
                    format!("Failed to generate cryptographically secure confirmation token: {err}"),
                    "",
                    None,
                )
            })?;
            let token = format!("cfm-{}", encode_hex_lower(&bytes));
            if !self.pending.contains_key(&token) {
                self.next_seq = self.next_seq.wrapping_add(1);
                return Ok(token);
            }
        }
    }

    pub fn create_request(
        &mut self,
        command_id: impl Into<String>,
        raw_input: impl Into<String>,
        reason: impl Into<String>,
    ) -> Result<ConfirmationRequest, CommandError> {
        self.create_request_for_context(command_id, raw_input, reason, None, "main")
    }

    /// Creates a pending confirmation tied optionally to a multi-command segment index.
    pub fn create_request_for_segment(
        &mut self,
        command_id: impl Into<String>,
        raw_input: impl Into<String>,
        reason: impl Into<String>,
        segment_index: Option<usize>,
    ) -> Result<ConfirmationRequest, CommandError> {
        self.create_request_for_context(command_id, raw_input, reason, segment_index, "main")
    }

    /// Creates a pending confirmation bound to both an optional multi-command segment
    /// index and the originating Tauri window label.
    pub fn create_request_for_context(
        &mut self,
        command_id: impl Into<String>,
        raw_input: impl Into<String>,
        reason: impl Into<String>,
        segment_index: Option<usize>,
        origin_window: impl Into<String>,
    ) -> Result<ConfirmationRequest, CommandError> {
        self.prune_expired();
        self.evict_oldest_if_full();

        let token = self.generate_token()?;
        let req = ConfirmationRequest {
            token: token.clone(),
            command_id: command_id.into().trim().to_ascii_lowercase(),
            raw_input: raw_input.into(),
            reason: reason.into(),
        };
        let entry = PendingConfirmation {
            request: req.clone(),
            segment_index,
            origin_window: origin_window.into(),
            created_seq: self.next_seq,
            expires_at: Instant::now() + self.ttl,
        };
        self.pending.insert(token, entry);
        Ok(req)
    }

    /// Looks up a non-expired pending request without consuming it.
    pub fn get_request(&self, token: &str) -> Option<ConfirmationRequest> {
        let entry = self.pending.get(token)?;
        if Instant::now() >= entry.expires_at {
            return None;
        }
        Some(entry.request.clone())
    }

    /// Consumes a non-expired token strictly once and only if it matches `command_id`.
    pub fn consume_approval(&mut self, token: &str, command_id: &str) -> bool {
        self.prune_expired();
        let target = command_id.trim().to_ascii_lowercase();
        let Some(entry) = self.pending.get(token) else {
            return false;
        };
        if entry.request.command_id != target {
            return false;
        }
        self.pending.remove(token).is_some()
    }

    /// Atomically verifies the originating window and removes a non-expired pending
    /// confirmation (single-use). Cross-window attempts do NOT consume the token.
    pub fn consume_pending_for_window(
        &mut self,
        token: &str,
        caller_window: &str,
    ) -> Result<PendingConfirmation, TokenConsumeError> {
        self.prune_expired();
        let Some(entry) = self.pending.get(token) else {
            return Err(TokenConsumeError::InvalidOrExpired);
        };
        if entry.origin_window != caller_window {
            return Err(TokenConsumeError::WrongWindow);
        }
        self.pending
            .remove(token)
            .ok_or(TokenConsumeError::InvalidOrExpired)
    }

    /// Atomically removes and returns a non-expired pending confirmation (default `main`).
    pub fn consume_pending(&mut self, token: &str) -> Option<PendingConfirmation> {
        self.consume_pending_for_window(token, "main").ok()
    }

    /// Cancels a pending token strictly when called from the originating window.
    pub fn cancel_for_window(
        &mut self,
        token: &str,
        caller_window: &str,
    ) -> Result<(), TokenConsumeError> {
        self.prune_expired();
        let Some(entry) = self.pending.get(token) else {
            return Err(TokenConsumeError::InvalidOrExpired);
        };
        if entry.origin_window != caller_window {
            return Err(TokenConsumeError::WrongWindow);
        }
        self.pending.remove(token);
        Ok(())
    }

    pub fn cancel(&mut self, token: &str) -> bool {
        self.prune_expired();
        self.pending.remove(token).is_some()
    }

    pub fn pending_count(&self) -> usize {
        let now = Instant::now();
        self.pending.values().filter(|e| now < e.expires_at).count()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::command_engine::ast::CommandCategory;
    use crate::command_engine::registry::CommandStatus;

    fn sample_def(id: &str, permission: PermissionLevel) -> CommandDefinition {
        CommandDefinition::new(
            id,
            id,
            "test",
            CommandCategory::Utility,
            CommandStatus::Available,
            permission,
        )
    }

    #[test]
    fn allows_safe_and_standard_by_default() {
        let pm = PermissionManager::new();
        let meta = SourceMeta::from_raw("help");
        assert_eq!(
            pm.evaluate(&sample_def("help", PermissionLevel::Safe), &meta, false),
            PermissionDecision::Allow
        );
        assert_eq!(
            pm.evaluate(&sample_def("chrome", PermissionLevel::Standard), &meta, false),
            PermissionDecision::Allow
        );
    }

    #[test]
    fn denies_standard_when_disabled_and_restricted_by_default() {
        let mut pm = PermissionManager::new();
        let meta = SourceMeta::from_raw("cmd");

        pm.allow_standard = false;
        match pm.evaluate(&sample_def("chrome", PermissionLevel::Standard), &meta, false) {
            PermissionDecision::Deny(err) => {
                assert_eq!(err.kind, CommandErrorKind::PermissionDenied)
            }
            _ => panic!("expected Deny"),
        }

        match pm.evaluate(&sample_def("admin", PermissionLevel::Restricted), &meta, false) {
            PermissionDecision::Deny(err) => {
                assert_eq!(err.kind, CommandErrorKind::PermissionDenied)
            }
            _ => panic!("expected Deny"),
        }

        pm.allow_restricted = true;
        assert_eq!(
            pm.evaluate(&sample_def("admin", PermissionLevel::Restricted), &meta, false),
            PermissionDecision::Allow
        );
    }

    #[test]
    fn denylist_overrides_safe_commands_and_can_be_unblocked() {
        let mut pm = PermissionManager::new();
        let meta = SourceMeta::from_raw("help");
        pm.block_command("HELP");

        match pm.evaluate(&sample_def("help", PermissionLevel::Safe), &meta, true) {
            PermissionDecision::Deny(err) => {
                assert_eq!(err.kind, CommandErrorKind::PermissionDenied)
            }
            _ => panic!("expected Deny"),
        }

        assert!(pm.unblock_command("help"));
        assert_eq!(
            pm.evaluate(&sample_def("help", PermissionLevel::Safe), &meta, false),
            PermissionDecision::Allow
        );
    }

    #[test]
    fn enforces_confirmation_on_confirm_required_and_overridden_commands() {
        let mut pm = PermissionManager::new();
        pm.require_confirmation_for("clear");
        let meta = SourceMeta::from_raw("clear");

        assert!(matches!(
            pm.evaluate(&sample_def("clear", PermissionLevel::Safe), &meta, false),
            PermissionDecision::RequireConfirmation { .. }
        ));
        assert_eq!(
            pm.evaluate(&sample_def("clear", PermissionLevel::Safe), &meta, true),
            PermissionDecision::Allow
        );
        assert!(matches!(
            pm.evaluate(&sample_def("undo", PermissionLevel::ConfirmRequired), &meta, false),
            PermissionDecision::RequireConfirmation { .. }
        ));
    }

    #[test]
    fn confirmation_tokens_are_single_use_and_command_scoped() {
        let mut cm = ConfirmationManager::new();
        let req1 = cm.create_request("undo", "undo>", "Confirm undo").unwrap();
        let req2 = cm.create_request("redo", "redo>", "Confirm redo").unwrap();
        assert_ne!(req1.token, req2.token);
        assert_eq!(cm.pending_count(), 2);

        // Wrong command ID must not consume token.
        assert!(!cm.consume_approval(&req1.token, "redo"));
        assert_eq!(cm.pending_count(), 2);

        // Matching command ID succeeds once and prevents replay.
        assert!(cm.consume_approval(&req1.token, "UNDO"));
        assert!(!cm.consume_approval(&req1.token, "undo"));
        assert_eq!(cm.pending_count(), 1);

        // Cancel removes remaining token cleanly.
        assert!(cm.cancel(&req2.token));
        assert!(!cm.cancel(&req2.token));
        assert_eq!(cm.pending_count(), 0);
    }

    #[test]
    fn confirmation_tokens_match_256bit_hex_format_and_are_unique() {
        let mut cm = ConfirmationManager::new();
        let mut seen = BTreeSet::new();
        for _ in 0..16 {
            let req = cm.create_request("help", "help", "Confirm").unwrap();
            assert!(req.token.starts_with("cfm-"));
            let hex_part = &req.token[4..];
            assert_eq!(hex_part.len(), CONFIRMATION_TOKEN_BYTES * 2);
            assert!(hex_part.chars().all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase()));
            assert!(seen.insert(req.token));
        }
    }

    #[test]
    fn confirmation_tokens_are_bound_to_origin_window() {
        let mut cm = ConfirmationManager::new();
        let req = cm
            .create_request_for_context("status", "status", "Confirm", None, "floating")
            .unwrap();

        // Cross-window confirm and cancel must fail without destroying the token.
        assert_eq!(
            cm.consume_pending_for_window(&req.token, "main").unwrap_err(),
            TokenConsumeError::WrongWindow
        );
        assert_eq!(
            cm.cancel_for_window(&req.token, "main").unwrap_err(),
            TokenConsumeError::WrongWindow
        );
        assert_eq!(cm.pending_count(), 1);

        // Matching window consumes once.
        let consumed = cm
            .consume_pending_for_window(&req.token, "floating")
            .expect("matching window succeeds");
        assert_eq!(consumed.request.command_id, "status");
        assert_eq!(
            cm.consume_pending_for_window(&req.token, "floating").unwrap_err(),
            TokenConsumeError::InvalidOrExpired
        );
    }

    #[test]
    fn confirmation_tokens_expire_after_ttl() {
        let mut cm = ConfirmationManager::with_limits(Duration::from_millis(25), 8);
        let req = cm
            .create_request_for_segment("status", "help + status", "Confirm", Some(1))
            .unwrap();
        assert_eq!(cm.pending_count(), 1);
        assert!(cm.get_request(&req.token).is_some());

        std::thread::sleep(Duration::from_millis(45));

        assert_eq!(cm.pending_count(), 0);
        assert!(cm.get_request(&req.token).is_none());
        assert!(!cm.consume_approval(&req.token, "status"));
        assert!(cm.consume_pending(&req.token).is_none());
    }

    #[test]
    fn confirmation_manager_caps_pending_count_and_evicts_oldest() {
        let mut cm = ConfirmationManager::with_limits(Duration::from_secs(60), 2);
        let r1 = cm.create_request("help", "help", "First").unwrap();
        let r2 = cm.create_request("status", "status", "Second").unwrap();
        let r3 = cm.create_request("greet", "greet", "Third").unwrap();

        assert_eq!(cm.pending_count(), 2);
        assert!(cm.get_request(&r1.token).is_none());
        assert!(cm.get_request(&r2.token).is_some());
        assert!(cm.get_request(&r3.token).is_some());
    }
}
