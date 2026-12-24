use super::ast::CommandCategory;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;

/// Canonical built-in utility command IDs shared with `parser.rs`.
pub const DEFAULT_UTILITY_IDS: &[&str] = &["help", "status", "history", "clear", "greet", "settings"];

/// Lifecycle / readiness status of a registered command.
///
/// Registration does not imply execution is implemented: only `Available`
/// commands currently have active handlers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CommandStatus {
    /// Known command identity reserved in the registry; handler not active yet.
    Registered,
    /// Implemented and runnable within the current PIVOT phase.
    Available,
    /// Scheduled for a future milestone or phase.
    Planned,
    /// Explicitly disabled and blocked from execution.
    Disabled,
}

/// Required permission level checked by D4.6 before any handler runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum PermissionLevel {
    /// Read-only or pure UI-shell action with no OS side effects.
    Safe,
    /// Standard user-level desktop action (e.g., launching allowlisted apps).
    Standard,
    /// Requires explicit user confirmation prior to execution.
    ConfirmRequired,
    /// Restricted action requiring elevated trust/policy approval.
    Restricted,
}

/// Metadata definition stored inside the central `CommandRegistry`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommandDefinition {
    pub id: String,
    pub display_name: String,
    pub description: String,
    pub category: CommandCategory,
    pub aliases: Vec<String>,
    pub status: CommandStatus,
    pub handler_id: Option<String>,
    pub permission: PermissionLevel,
}

impl CommandDefinition {
    pub fn new(
        id: impl Into<String>,
        display_name: impl Into<String>,
        description: impl Into<String>,
        category: CommandCategory,
        status: CommandStatus,
        permission: PermissionLevel,
    ) -> Self {
        Self {
            id: id.into().trim().to_ascii_lowercase(),
            display_name: display_name.into(),
            description: description.into(),
            category,
            aliases: Vec::new(),
            status,
            handler_id: None,
            permission,
        }
    }

    pub fn with_aliases<I, S>(mut self, aliases: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.aliases = aliases
            .into_iter()
            .map(|a| a.into().trim().to_ascii_lowercase())
            .collect();
        self
    }

    pub fn with_handler(mut self, handler_id: impl Into<String>) -> Self {
        self.handler_id = Some(handler_id.into());
        self
    }
}

/// Errors produced when mutating the command registry or alias table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RegistryError {
    InvalidCommandId(String),
    DuplicateCommandId(String),
    EmptyAlias(String),
    DuplicateAlias(String),
    AliasConflictsWithId(String),
    CommandNotFound(String),
}

impl fmt::Display for RegistryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RegistryError::InvalidCommandId(id) => write!(f, "Invalid command id \"{id}\"."),
            RegistryError::DuplicateCommandId(id) => {
                write!(f, "Command id \"{id}\" is already registered.")
            }
            RegistryError::EmptyAlias(id) => {
                write!(f, "Empty alias provided for command \"{id}\".")
            }
            RegistryError::DuplicateAlias(alias) => {
                write!(f, "Alias \"{alias}\" is already registered.")
            }
            RegistryError::AliasConflictsWithId(alias) => {
                write!(f, "Alias \"{alias}\" conflicts with an existing command id.")
            }
            RegistryError::CommandNotFound(id) => {
                write!(f, "Command id \"{id}\" was not found in the registry.")
            }
        }
    }
}

impl std::error::Error for RegistryError {}

/// Central command registry and alias manager backed by deterministic maps.
#[derive(Debug, Default, Clone)]
pub struct CommandRegistry {
    commands: BTreeMap<String, CommandDefinition>,
    aliases: BTreeMap<String, String>,
}

impl CommandRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Builds PIVOT's default truthful registry.
    ///
    /// Local utilities, validated known directories (`downloads`, `desktop`,
    /// `documents`), and allowlisted applications (`chrome`, `notepad`,
    /// `calculator`, `vscode`, `youtube`) are marked `Available` with explicit
    /// handler IDs. `whatsapp` remains `Registered`, and AI/future categories
    /// remain `Planned`.
    pub fn with_defaults() -> Self {
        let mut reg = Self::new();
        let defaults = vec![
            // Utility commands (available in current PIVOT shell)
            CommandDefinition::new(
                "help",
                "Help",
                "List available commands and current execution status.",
                CommandCategory::Utility,
                CommandStatus::Available,
                PermissionLevel::Safe,
            )
            .with_aliases(["?"])
            .with_handler("utility.help"),
            CommandDefinition::new(
                "status",
                "Status",
                "Show PIVOT runtime, shortcut, and command-engine status.",
                CommandCategory::Utility,
                CommandStatus::Available,
                PermissionLevel::Safe,
            )
            .with_handler("utility.status"),
            CommandDefinition::new(
                "history",
                "History",
                "Display commands submitted during the current session.",
                CommandCategory::Utility,
                CommandStatus::Available,
                PermissionLevel::Safe,
            )
            .with_handler("utility.history"),
            CommandDefinition::new(
                "clear",
                "Clear",
                "Clear the main terminal output display.",
                CommandCategory::Utility,
                CommandStatus::Available,
                PermissionLevel::Safe,
            )
            .with_aliases(["cls"])
            .with_handler("utility.clear"),
            CommandDefinition::new(
                "greet",
                "Greet",
                "Show local time-based and alternative greetings.",
                CommandCategory::Utility,
                CommandStatus::Available,
                PermissionLevel::Safe,
            )
            .with_handler("utility.greet"),
            CommandDefinition::new(
                "settings",
                "Settings",
                "Open the PIVOT configuration and personalisation drawer.",
                CommandCategory::Utility,
                CommandStatus::Available,
                PermissionLevel::Safe,
            )
            .with_aliases(["config"])
            .with_handler("utility.settings"),
            // Application commands (D5.2 — allowlisted Windows launchers; whatsapp stays Registered)
            CommandDefinition::new(
                "chrome",
                "Google Chrome",
                "Launch Google Chrome (optional http/https URL).",
                CommandCategory::Application,
                CommandStatus::Available,
                PermissionLevel::Standard,
            )
            .with_aliases(["googlechrome", "browser"])
            .with_handler("app.chrome"),
            CommandDefinition::new(
                "notepad",
                "Notepad",
                "Launch Windows Notepad (optional existing file path).",
                CommandCategory::Application,
                CommandStatus::Available,
                PermissionLevel::Standard,
            )
            .with_aliases(["texteditor"])
            .with_handler("app.notepad"),
            CommandDefinition::new(
                "calculator",
                "Calculator",
                "Launch Windows Calculator.",
                CommandCategory::Application,
                CommandStatus::Available,
                PermissionLevel::Standard,
            )
            .with_aliases(["calc"])
            .with_handler("app.calculator"),
            CommandDefinition::new(
                "vscode",
                "Visual Studio Code",
                "Launch Visual Studio Code (optional file or folder path).",
                CommandCategory::Application,
                CommandStatus::Available,
                PermissionLevel::Standard,
            )
            .with_aliases(["code"])
            .with_handler("app.vscode"),
            CommandDefinition::new(
                "whatsapp",
                "WhatsApp",
                "Launch WhatsApp Desktop (registered; Store/AppX path not yet wired).",
                CommandCategory::Application,
                CommandStatus::Registered,
                PermissionLevel::Standard,
            ),
            CommandDefinition::new(
                "youtube",
                "YouTube",
                "Open YouTube in Google Chrome.",
                CommandCategory::Application,
                CommandStatus::Available,
                PermissionLevel::Standard,
            )
            .with_aliases(["yt"])
            .with_handler("app.youtube"),
            // Directory commands (D5.1 — validated known-folder opening in Explorer)
            CommandDefinition::new(
                "downloads",
                "Downloads",
                "Open the Windows Downloads folder (optional safe subfolder).",
                CommandCategory::Directory,
                CommandStatus::Available,
                PermissionLevel::Standard,
            )
            .with_handler("directory.downloads"),
            CommandDefinition::new(
                "desktop",
                "Desktop",
                "Open the Windows Desktop folder (optional safe subfolder).",
                CommandCategory::Directory,
                CommandStatus::Available,
                PermissionLevel::Standard,
            )
            .with_handler("directory.desktop"),
            CommandDefinition::new(
                "documents",
                "Documents",
                "Open the Windows Documents folder (optional safe subfolder).",
                CommandCategory::Directory,
                CommandStatus::Available,
                PermissionLevel::Standard,
            )
            .with_aliases(["docs"])
            .with_handler("directory.documents"),
            // AI command (planned for Phase 10)
            CommandDefinition::new(
                "ask",
                "AI Assistant",
                "Send a prompt via ask> to a configured AI provider (planned).",
                CommandCategory::Ai,
                CommandStatus::Planned,
                PermissionLevel::Standard,
            ),
            // Future command categories (reserved metadata only)
            CommandDefinition::new(
                "screenshot",
                "Screenshot",
                "Capture screen or window region via screenshot> (planned).",
                CommandCategory::Future,
                CommandStatus::Planned,
                PermissionLevel::Standard,
            ),
            CommandDefinition::new(
                "undo",
                "Undo",
                "Revert the last reversible action via undo> (planned).",
                CommandCategory::Future,
                CommandStatus::Planned,
                PermissionLevel::ConfirmRequired,
            ),
            CommandDefinition::new(
                "redo",
                "Redo",
                "Reapply the last undone action via redo> (planned).",
                CommandCategory::Future,
                CommandStatus::Planned,
                PermissionLevel::ConfirmRequired,
            ),
            CommandDefinition::new(
                "clipboard",
                "Clipboard",
                "Inspect or manage clipboard entries via clipboard> (planned).",
                CommandCategory::Future,
                CommandStatus::Planned,
                PermissionLevel::Standard,
            ),
            CommandDefinition::new(
                "volume",
                "Volume",
                "Adjust system audio volume via volume> (planned).",
                CommandCategory::Future,
                CommandStatus::Planned,
                PermissionLevel::Standard,
            ),
        ];

        for def in defaults {
            reg.register(def)
                .expect("default registry entries must be valid and unique");
        }
        reg
    }

    /// Registers a command and all of its aliases atomically (no partial inserts).
    pub fn register(&mut self, mut def: CommandDefinition) -> Result<(), RegistryError> {
        let id = def.id.trim().to_ascii_lowercase();
        if id.is_empty() || id.chars().any(char::is_whitespace) {
            return Err(RegistryError::InvalidCommandId(def.id));
        }
        if self.commands.contains_key(&id) {
            return Err(RegistryError::DuplicateCommandId(id));
        }
        if self.aliases.contains_key(&id) {
            return Err(RegistryError::AliasConflictsWithId(id));
        }

        // Validate all aliases before mutating state so failures stay atomic.
        let mut normalized_aliases = Vec::with_capacity(def.aliases.len());
        for raw_alias in &def.aliases {
            let alias = raw_alias.trim().to_ascii_lowercase();
            if alias.is_empty() || alias.chars().any(char::is_whitespace) {
                return Err(RegistryError::EmptyAlias(id));
            }
            if alias == id || self.commands.contains_key(&alias) {
                return Err(RegistryError::AliasConflictsWithId(alias));
            }
            if self.aliases.contains_key(&alias) || normalized_aliases.contains(&alias) {
                return Err(RegistryError::DuplicateAlias(alias));
            }
            normalized_aliases.push(alias);
        }

        def.id = id.clone();
        def.aliases = normalized_aliases.clone();
        for alias in normalized_aliases {
            self.aliases.insert(alias, id.clone());
        }
        self.commands.insert(id, def);
        Ok(())
    }

    /// Registers an additional alias for an existing command.
    pub fn add_alias(&mut self, command_id: &str, raw_alias: &str) -> Result<(), RegistryError> {
        let id = command_id.trim().to_ascii_lowercase();
        if !self.commands.contains_key(&id) {
            return Err(RegistryError::CommandNotFound(id));
        }
        let alias = raw_alias.trim().to_ascii_lowercase();
        if alias.is_empty() || alias.chars().any(char::is_whitespace) {
            return Err(RegistryError::EmptyAlias(id));
        }
        if self.commands.contains_key(&alias) {
            return Err(RegistryError::AliasConflictsWithId(alias));
        }
        if self.aliases.contains_key(&alias) {
            return Err(RegistryError::DuplicateAlias(alias));
        }

        self.aliases.insert(alias.clone(), id.clone());
        if let Some(def) = self.commands.get_mut(&id) {
            def.aliases.push(alias);
        }
        Ok(())
    }

    /// Removes an alias from the alias table and its owning command metadata.
    pub fn remove_alias(&mut self, raw_alias: &str) -> bool {
        let alias = raw_alias.trim().to_ascii_lowercase();
        let Some(owner_id) = self.aliases.remove(&alias) else {
            return false;
        };
        if let Some(def) = self.commands.get_mut(&owner_id) {
            def.aliases.retain(|a| a != &alias);
        }
        true
    }

    /// Looks up the canonical command ID for an alias (case-insensitive).
    pub fn resolve_alias(&self, alias: &str) -> Option<&str> {
        let key = alias.trim().to_ascii_lowercase();
        self.aliases.get(&key).map(String::as_str)
    }

    /// Retrieves a command definition by its canonical ID (case-insensitive).
    pub fn get_by_id(&self, id: &str) -> Option<&CommandDefinition> {
        let key = id.trim().to_ascii_lowercase();
        self.commands.get(&key)
    }

    /// Updates a command's availability status (e.g. disabling/enabling).
    pub fn set_status(&mut self, id: &str, status: CommandStatus) -> Result<(), RegistryError> {
        let key = id.trim().to_ascii_lowercase();
        let Some(def) = self.commands.get_mut(&key) else {
            return Err(RegistryError::CommandNotFound(key));
        };
        def.status = status;
        Ok(())
    }

    pub fn list_all(&self) -> Vec<&CommandDefinition> {
        self.commands.values().collect()
    }

    pub fn list_by_category(&self, category: CommandCategory) -> Vec<&CommandDefinition> {
        self.commands
            .values()
            .filter(|def| def.category == category)
            .collect()
    }

    pub fn list_by_status(&self, status: CommandStatus) -> Vec<&CommandDefinition> {
        self.commands
            .values()
            .filter(|def| def.status == status)
            .collect()
    }

    pub fn len(&self) -> usize {
        self.commands.len()
    }

    pub fn is_empty(&self) -> bool {
        self.commands.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn registers_command_and_resolves_alias_case_insensitively() {
        let mut reg = CommandRegistry::new();
        let def = CommandDefinition::new(
            "Chrome",
            "Google Chrome",
            "Browser",
            CommandCategory::Application,
            CommandStatus::Registered,
            PermissionLevel::Standard,
        )
        .with_aliases(["GoogleChrome"]);

        reg.register(def).expect("registration succeeds");
        assert_eq!(reg.len(), 1);
        assert_eq!(reg.resolve_alias("googlechrome"), Some("chrome"));
        assert_eq!(reg.resolve_alias("GOOGLECHROME"), Some("chrome"));
        assert_eq!(reg.get_by_id("CHROME").unwrap().display_name, "Google Chrome");
    }

    #[test]
    fn rejects_duplicate_command_id() {
        let mut reg = CommandRegistry::new();
        let first = CommandDefinition::new(
            "help",
            "Help",
            "First",
            CommandCategory::Utility,
            CommandStatus::Available,
            PermissionLevel::Safe,
        );
        let second = CommandDefinition::new(
            "HELP",
            "Help Duplicate",
            "Second",
            CommandCategory::Utility,
            CommandStatus::Available,
            PermissionLevel::Safe,
        );

        reg.register(first).expect("first ok");
        assert_eq!(
            reg.register(second).unwrap_err(),
            RegistryError::DuplicateCommandId("help".into())
        );
    }

    #[test]
    fn rejects_duplicate_aliases_and_keeps_registration_atomic() {
        let mut reg = CommandRegistry::new();
        reg.register(
            CommandDefinition::new(
                "notepad",
                "Notepad",
                "Editor",
                CommandCategory::Application,
                CommandStatus::Registered,
                PermissionLevel::Standard,
            )
            .with_aliases(["texteditor"]),
        )
        .expect("notepad ok");

        let colliding = CommandDefinition::new(
            "vscode",
            "VS Code",
            "Code editor",
            CommandCategory::Application,
            CommandStatus::Registered,
            PermissionLevel::Standard,
        )
        .with_aliases(["code", "texteditor"]);

        assert_eq!(
            reg.register(colliding).unwrap_err(),
            RegistryError::DuplicateAlias("texteditor".into())
        );
        // Atomic failure: neither `vscode` nor `code` may be partially inserted.
        assert!(reg.get_by_id("vscode").is_none());
        assert!(reg.resolve_alias("code").is_none());
    }

    #[test]
    fn rejects_alias_conflicting_with_existing_command_id() {
        let mut reg = CommandRegistry::new();
        reg.register(CommandDefinition::new(
            "chrome",
            "Chrome",
            "Browser",
            CommandCategory::Application,
            CommandStatus::Registered,
            PermissionLevel::Standard,
        ))
        .expect("chrome ok");

        assert_eq!(
            reg.add_alias("chrome", "chrome").unwrap_err(),
            RegistryError::AliasConflictsWithId("chrome".into())
        );

        let err = reg
            .register(
                CommandDefinition::new(
                    "edge",
                    "Edge",
                    "Browser",
                    CommandCategory::Application,
                    CommandStatus::Registered,
                    PermissionLevel::Standard,
                )
                .with_aliases(["chrome"]),
            )
            .unwrap_err();
        assert_eq!(err, RegistryError::AliasConflictsWithId("chrome".into()));
    }

    #[test]
    fn supports_adding_removing_aliases_and_disabling_commands() {
        let mut reg = CommandRegistry::new();
        reg.register(CommandDefinition::new(
            "calculator",
            "Calculator",
            "Math",
            CommandCategory::Application,
            CommandStatus::Registered,
            PermissionLevel::Standard,
        ))
        .expect("calc ok");

        reg.add_alias("calculator", "calc").expect("alias added");
        assert_eq!(reg.resolve_alias("calc"), Some("calculator"));
        assert!(reg.remove_alias("CALC"));
        assert_eq!(reg.resolve_alias("calc"), None);
        assert!(reg.get_by_id("calculator").unwrap().aliases.is_empty());

        reg.set_status("calculator", CommandStatus::Disabled)
            .expect("status updated");
        assert_eq!(
            reg.get_by_id("calculator").unwrap().status,
            CommandStatus::Disabled
        );
    }

    #[test]
    fn rejects_invalid_ids_and_empty_aliases() {
        let mut reg = CommandRegistry::new();
        assert_eq!(
            reg.register(CommandDefinition::new(
                "   ",
                "Bad",
                "Empty id",
                CommandCategory::Utility,
                CommandStatus::Planned,
                PermissionLevel::Safe,
            ))
            .unwrap_err(),
            RegistryError::InvalidCommandId(String::new())
        );
        assert_eq!(
            reg.register(
                CommandDefinition::new(
                    "notes",
                    "Notes",
                    "Editor",
                    CommandCategory::Application,
                    CommandStatus::Registered,
                    PermissionLevel::Standard,
                )
                .with_aliases(["  "])
            )
            .unwrap_err(),
            RegistryError::EmptyAlias("notes".into())
        );
    }

    #[test]
    fn default_registry_truthfully_distinguishes_statuses_and_aliases() {
        let reg = CommandRegistry::with_defaults();
        assert!(!reg.is_empty());
        assert_eq!(reg.list_all().len(), reg.len());

        // Utilities are Available and carry explicit handler IDs.
        let utilities = reg.list_by_category(CommandCategory::Utility);
        assert_eq!(utilities.len(), 6);
        assert!(utilities
            .iter()
            .all(|d| d.status == CommandStatus::Available && d.handler_id.is_some()));

        // Applications: 5 allowlisted apps are Available in D5.2; whatsapp remains Registered.
        let apps = reg.list_by_category(CommandCategory::Application);
        assert_eq!(apps.len(), 6);
        let available_apps: Vec<&str> = apps
            .iter()
            .filter(|d| d.status == CommandStatus::Available && d.handler_id.is_some())
            .map(|d| d.id.as_str())
            .collect();
        assert_eq!(available_apps.len(), 5);
        assert_eq!(
            reg.get_by_id("whatsapp").unwrap().status,
            CommandStatus::Registered
        );
        assert!(reg.get_by_id("whatsapp").unwrap().handler_id.is_none());

        // Directories are Available in D5.1 with explicit handler IDs.
        let dirs = reg.list_by_category(CommandCategory::Directory);
        assert_eq!(dirs.len(), 3);
        assert!(dirs
            .iter()
            .all(|d| d.status == CommandStatus::Available && d.handler_id.is_some()));

        // AI and future categories remain Planned.
        for cat in [CommandCategory::Ai, CommandCategory::Future] {
            let items = reg.list_by_category(cat);
            assert!(!items.is_empty());
            assert!(items.iter().all(|d| d.status == CommandStatus::Planned));
        }

        // Spot-check alias resolution.
        assert_eq!(reg.resolve_alias("googlechrome"), Some("chrome"));
        assert_eq!(reg.resolve_alias("texteditor"), Some("notepad"));
        assert_eq!(reg.resolve_alias("config"), Some("settings"));
        assert_eq!(reg.resolve_alias("docs"), Some("documents"));
        assert_eq!(reg.list_by_status(CommandStatus::Available).len(), 14);
    }
}
