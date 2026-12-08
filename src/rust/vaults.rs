//! The vaults Obsidian knows about, used for the hint when no vault is given.

use std::fs;

use serde_json::Value;

use crate::paths;
use crate::text::trimmed;

/// Vault paths from Obsidian's config JSON, most recently opened first.
fn parse(raw: &str) -> Vec<String> {
    let Ok(root) = serde_json::from_str::<Value>(raw) else { return Vec::new() };
    let Some(Value::Object(vaults)) = root.get("vaults") else { return Vec::new() };
    let mut entries: Vec<(f64, String)> = vaults
        .values()
        .map(|v| (v.get("ts").and_then(Value::as_f64).unwrap_or(0.0), trimmed(v.get("path"))))
        .filter(|(_, path)| !path.is_empty())
        .collect();
    entries.sort_by(|a, b| b.0.total_cmp(&a.0));
    entries.into_iter().map(|(_, path)| path).collect()
}

fn known() -> Vec<String> {
    fs::read_to_string(paths::obsidian_config()).map(|raw| parse(&raw)).unwrap_or_default()
}

fn format_hint(found: &[String]) -> String {
    match found.first() {
        Some(first) => {
            let list: Vec<String> = found.iter().map(|v| format!("  {v}")).collect();
            format!("Available Obsidian vaults:\n{}\nExample: sw2obsidian '{first}'", list.join("\n"))
        }
        None => "No vaults found in ~/Library/Application Support/obsidian/obsidian.json; \
                 pass the path of a vault directory."
            .to_string(),
    }
}

pub fn missing_vault_message() -> String {
    format!("Vault argument is required.\n{}", format_hint(&known()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn newest_vault_first() {
        let raw = r#"{"vaults":{"a":{"path":"/old","ts":1},"b":{"path":"/new","ts":2},"c":{"ts":3}}}"#;
        assert_eq!(parse(raw), ["/new", "/old"]);
        assert!(parse("nope").is_empty());
    }

    #[test]
    fn hint_lists_vaults_or_explains() {
        assert!(format_hint(&["/v".into()]).contains("Example: sw2obsidian '/v'"));
        assert!(format_hint(&[]).contains("No vaults found"));
    }
}
