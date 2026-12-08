//! Reading loosely typed JSON values.

use serde_json::Value;

/// The trimmed string, or "" when the value is missing or not a string.
pub fn trimmed(value: Option<&Value>) -> String {
    value.and_then(Value::as_str).map(|s| s.trim().to_string()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn trims_strings_and_ignores_the_rest() {
        assert_eq!(trimmed(Some(&json!("  a "))), "a");
        assert_eq!(trimmed(Some(&json!(5))), "");
        assert_eq!(trimmed(None), "");
    }
}
