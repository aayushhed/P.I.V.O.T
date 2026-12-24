use super::ast::CommandCategory;
use super::registry::{CommandDefinition, CommandRegistry, CommandStatus};
use serde::{Deserialize, Serialize};

/// Registry-backed autocomplete suggestion returned over Tauri IPC.
/// Never triggers automatic execution.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EngineSuggestion {
    pub id: String,
    pub text: String,
    pub label: String,
    pub description: String,
    pub category: String,
    pub status: CommandStatus,
    pub is_sample: bool,
}

fn format_trigger(def: &CommandDefinition) -> String {
    match def.category {
        CommandCategory::Application => format!(">{}", def.id),
        CommandCategory::Directory => format!("/{}", def.id),
        CommandCategory::Ai => "ask> ".to_string(),
        CommandCategory::Future => format!("{}>", def.id),
        _ => def.id.clone(),
    }
}

fn short_category(category: CommandCategory) -> &'static str {
    match category {
        CommandCategory::Application => "APP",
        CommandCategory::Directory => "DIR",
        CommandCategory::Ai => "ASK",
        CommandCategory::Utility => "SYS",
        CommandCategory::Future => "FUT",
        CommandCategory::Multi => "SEQ",
        CommandCategory::Unknown => "CMD",
    }
}

fn status_rank(status: CommandStatus) -> u8 {
    match status {
        CommandStatus::Available => 0,
        CommandStatus::Registered => 1,
        CommandStatus::Planned => 2,
        CommandStatus::Disabled => 3,
    }
}

fn to_suggestion(def: &CommandDefinition) -> EngineSuggestion {
    let trigger = format_trigger(def);
    EngineSuggestion {
        id: def.id.clone(),
        text: trigger.clone(),
        label: trigger.trim_end().to_string(),
        description: def.description.clone(),
        category: short_category(def.category).to_string(),
        status: def.status,
        is_sample: false,
    }
}

/// Returns registry-backed autocomplete suggestions honoring category prefixes
/// (`>`, `/`, `ask>`), prioritizing prefix matches and `Available` commands.
pub fn suggest_commands(
    registry: &CommandRegistry,
    query: &str,
    limit: usize,
) -> Vec<EngineSuggestion> {
    if limit == 0 {
        return Vec::new();
    }

    let trimmed = query.trim();
    let lower = trimmed.to_ascii_lowercase();

    let (category_filter, needle) = if let Some(rest) = lower.strip_prefix("ask>") {
        (Some(CommandCategory::Ai), rest.trim().to_string())
    } else if let Some(rest) = lower.strip_prefix('>') {
        (Some(CommandCategory::Application), rest.trim().to_string())
    } else if let Some(rest) = lower.strip_prefix('/') {
        (Some(CommandCategory::Directory), rest.trim().to_string())
    } else {
        (None, lower)
    };

    let mut ranked: Vec<(u8, u8, EngineSuggestion)> = Vec::new();

    for def in registry.list_all() {
        if let Some(cat) = category_filter {
            if def.category != cat {
                continue;
            }
        }

        let match_rank = if needle.is_empty() {
            0
        } else if def.id == needle || def.aliases.iter().any(|a| a == &needle) {
            0
        } else if def.id.starts_with(&needle)
            || def.aliases.iter().any(|a| a.starts_with(&needle))
        {
            1
        } else if def.id.contains(&needle)
            || def.display_name.to_ascii_lowercase().contains(&needle)
            || def.aliases.iter().any(|a| a.contains(&needle))
            || def.description.to_ascii_lowercase().contains(&needle)
            || format_trigger(def).to_ascii_lowercase().contains(&needle)
        {
            2
        } else {
            continue;
        };

        ranked.push((match_rank, status_rank(def.status), to_suggestion(def)));
    }

    ranked.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.cmp(&b.1)).then(a.2.id.cmp(&b.2.id)));
    ranked.into_iter().take(limit).map(|(_, _, s)| s).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_by_application_prefix_and_prioritizes_prefix_match() {
        let reg = CommandRegistry::with_defaults();
        let items = suggest_commands(&reg, ">chr", 5);
        assert_eq!(items.len(), 2);
        assert_eq!(items[0].id, "chrome");
        assert_eq!(items[0].text, ">chrome");
        assert_eq!(items[0].category, "APP");
        assert_eq!(items[0].status, CommandStatus::Available);
        assert!(!items[0].is_sample);
        // Substring match on description (`"Google Chrome"`) ranks behind prefix match.
        assert_eq!(items[1].id, "youtube");
    }

    #[test]
    fn filters_by_directory_prefix() {
        let reg = CommandRegistry::with_defaults();
        let items = suggest_commands(&reg, "/d", 5);
        assert!(items.iter().all(|s| s.category == "DIR"));
        assert!(items.iter().any(|s| s.text == "/downloads"));
        assert!(items.iter().any(|s| s.text == "/desktop"));
        assert!(items.iter().any(|s| s.text == "/documents"));
    }

    #[test]
    fn ranks_available_utilities_ahead_of_planned_on_empty_query() {
        let reg = CommandRegistry::with_defaults();
        let items = suggest_commands(&reg, "", 5);
        assert_eq!(items.len(), 5);
        assert!(items.iter().all(|s| s.status == CommandStatus::Available));
    }

    #[test]
    fn resolves_alias_query_and_respects_limit() {
        let reg = CommandRegistry::with_defaults();
        let items = suggest_commands(&reg, "googlechrome", 3);
        assert_eq!(items[0].id, "chrome");
        let capped = suggest_commands(&reg, "", 2);
        assert_eq!(capped.len(), 2);
        assert!(suggest_commands(&reg, "", 0).is_empty());
    }
}
