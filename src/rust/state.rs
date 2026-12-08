//! Which meetings were already copied, so a note you delete or rename does not come back.

use std::fs;
use std::io;
use std::path::Path;

use chrono::Local;
use serde_json::{json, Map, Value};

use crate::error::Error;

pub struct State {
    /// meeting id -> {"note", "exported"}
    synced: Map<String, Value>,
    /// Anything else in the file survives a save.
    other: Map<String, Value>,
}

impl State {
    pub fn empty() -> Self {
        State { synced: Map::new(), other: Map::new() }
    }

    /// A missing file is an empty state; an unreadable or corrupt one is an error,
    /// because starting over would copy every meeting a second time.
    pub fn load(path: &Path) -> Result<Self, Error> {
        match fs::read_to_string(path) {
            Ok(raw) => Self::parse(&raw).map_err(|why| corrupt(path, &why)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Self::empty()),
            Err(e) => Err(e.into()),
        }
    }

    fn parse(raw: &str) -> Result<Self, String> {
        let Value::Object(mut other) = serde_json::from_str(raw).map_err(|e| e.to_string())? else {
            return Err("expected a JSON object".into());
        };
        let synced = match other.remove("synced") {
            None => Map::new(),
            Some(Value::Object(synced)) => synced,
            Some(_) => return Err("\"synced\" is not an object".into()),
        };
        Ok(State { synced, other })
    }

    pub fn is_synced(&self, id: &str) -> bool {
        self.synced.contains_key(id)
    }

    /// Remember that the meeting was written to `note` (path relative to the vault).
    pub fn record(&mut self, id: &str, note: &Path) {
        let exported = Local::now().format("%Y-%m-%dT%H:%M:%S").to_string();
        self.synced.insert(id.to_string(), json!({ "note": note.to_string_lossy(), "exported": exported }));
    }

    fn to_json(&self) -> Result<String, serde_json::Error> {
        let mut root = self.other.clone();
        root.insert("synced".into(), Value::Object(self.synced.clone()));
        // serde_json maps are sorted by key; 2-space indent, non-ASCII kept as is.
        Ok(serde_json::to_string_pretty(&root)? + "\n")
    }

    /// Write via a temp file so a crash cannot leave a half-written state.
    pub fn save(&self, path: &Path) -> io::Result<()> {
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, self.to_json().map_err(io::Error::other)?)?;
        fs::rename(&tmp, path)
    }
}

fn corrupt(path: &Path, why: &str) -> Error {
    Error::fatal(format!(
        "Corrupt state file {}: {why}\nFix or delete it (deleting copies every meeting again).",
        path.display()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_and_keeps_unknown_keys() {
        let mut state = State::parse(r#"{"version": 2, "synced": {"1": {"note": "a.md"}}}"#).unwrap();
        assert!(state.is_synced("1") && !state.is_synced("2"));
        state.record("2", Path::new("2026/b.md"));
        let again = State::parse(&state.to_json().unwrap()).unwrap();
        assert!(again.is_synced("2"));
        assert_eq!(again.other["version"], 2);
    }

    #[test]
    fn rejects_bad_shapes() {
        assert!(State::parse("{bad").is_err());
        assert!(State::parse("[]").is_err());
        assert!(State::parse(r#"{"synced": 1}"#).is_err());
        assert!(State::parse("{}").is_ok());
    }

    #[test]
    fn keys_are_sorted_with_two_space_indent() {
        let mut state = State::empty();
        state.record("b", Path::new("x"));
        state.record("a", Path::new("y"));
        let json = state.to_json().unwrap();
        assert!(json.starts_with("{\n  \"synced\": {\n    \"a\""));
        assert!(json.ends_with("}\n"));
    }
}
