//! A meeting as described by a recording's meta.json.

use chrono::{DateTime, Local, NaiveDateTime, TimeZone};
use serde_json::Value;

use crate::text::trimmed;

#[derive(Debug)]
pub struct Meeting {
    /// Recording folder name (Unix time of the start); the key in the state file.
    pub id: String,
    /// Local time.
    pub start: DateTime<Local>,
    pub title: String,
    pub attendees: Vec<String>,
    /// Superwhisper's summary; empty until it has finished writing it.
    pub notes: String,
    /// What was typed into the meeting window.
    pub private_notes: String,
}

impl Meeting {
    /// `None` unless `meta` is a meeting. `mtime` (Unix seconds) is the last resort for the start time.
    pub fn from_meta(id: String, meta: &Value, mtime: f64) -> Option<Self> {
        if meta.get("kind").and_then(Value::as_str) != Some("meeting") {
            return None;
        }
        Some(Meeting {
            start: start_time(&id, meta, mtime),
            title: title(meta),
            attendees: attendees(meta),
            notes: trimmed(meta.get("llmResult")),
            private_notes: trimmed(meta.get("privateNotes")),
            id,
        })
    }
}

fn title(meta: &Value) -> String {
    ["title", "calendarEventTitle"]
        .iter()
        .map(|key| trimmed(meta.get(key)))
        .find(|title| !title.is_empty())
        .unwrap_or_else(|| "Meeting".to_string())
}

fn attendees(meta: &Value) -> Vec<String> {
    match meta.get("attendees") {
        Some(Value::Array(items)) => {
            items.iter().map(|a| trimmed(Some(a))).filter(|a| !a.is_empty()).collect()
        }
        _ => Vec::new(),
    }
}

fn from_unix(secs: i64) -> Option<DateTime<Local>> {
    // `earliest()` resolves a local time that happens twice (DST change) like a plain timestamp would.
    Local.timestamp_opt(secs, 0).earliest()
}

fn from_folder(folder: &str) -> Option<DateTime<Local>> {
    folder.trim().parse::<i64>().ok().and_then(from_unix)
}

fn from_utc_field(meta: &Value) -> Option<DateTime<Local>> {
    let datetime = trimmed(meta.get("datetime"));
    let head: String = datetime.chars().take(19).collect();
    let naive = NaiveDateTime::parse_from_str(&head, "%Y-%m-%dT%H:%M:%S").ok()?;
    Some(naive.and_utc().with_timezone(&Local))
}

/// Local start time. The folder name is the Unix time; meta.json 'datetime' is the same moment in UTC.
fn start_time(folder: &str, meta: &Value, mtime: f64) -> DateTime<Local> {
    from_folder(folder)
        .or_else(|| from_utc_field(meta))
        .or_else(|| from_unix(mtime as i64))
        .unwrap_or_else(Local::now)
}

#[cfg(test)]
impl Meeting {
    pub fn sample(title: &str) -> Self {
        Meeting {
            id: "1".into(),
            start: Local.with_ymd_and_hms(2026, 12, 8, 10, 0, 0).unwrap(),
            title: title.into(),
            attendees: Vec::new(),
            notes: "notes".into(),
            private_notes: String::new(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ignores_other_kinds() {
        assert!(Meeting::from_meta("1".into(), &json!({"kind": "dictation"}), 0.0).is_none());
        assert!(Meeting::from_meta("1".into(), &json!([1]), 0.0).is_none());
    }

    #[test]
    fn reads_fields_with_fallbacks() {
        let meta = json!({
            "kind": "meeting", "title": " ", "calendarEventTitle": "Cal",
            "llmResult": " n ", "attendees": ["Ann", " ", 3, "Bob"]
        });
        let m = Meeting::from_meta("1796000000".into(), &meta, 0.0).unwrap();
        assert_eq!((m.title.as_str(), m.notes.as_str()), ("Cal", "n"));
        assert_eq!(m.attendees, ["Ann", "Bob"]);
        assert_eq!(m.start.timestamp(), 1796000000);
    }

    #[test]
    fn start_time_falls_back_to_utc_field_then_mtime() {
        let meta = json!({"kind": "meeting", "datetime": "2026-12-08T10:00:00.000Z"});
        assert_eq!(start_time("x", &meta, 0.0).timestamp(), 1796724000);
        assert_eq!(start_time("x", &json!({}), 42.0).timestamp(), 42);
    }

    #[test]
    fn untitled_meeting_is_called_meeting() {
        assert_eq!(title(&json!({})), "Meeting");
    }
}
