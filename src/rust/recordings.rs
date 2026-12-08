//! Where the meetings come from: Superwhisper's recordings folder. Nothing else knows its layout.

use std::fs;
use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::meeting::Meeting;

/// A meta.json touched more recently than this may still be being written (a meeting that is
/// still recording keeps updating it); it is picked up by a later run.
const SETTLE_SECONDS: f64 = 60.0;

fn unix_seconds(time: SystemTime) -> f64 {
    time.duration_since(UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0)
}

/// Errors that just mean "this folder is not a readable recording".
fn is_skippable(e: &io::Error) -> bool {
    matches!(e.kind(), io::ErrorKind::NotFound | io::ErrorKind::NotADirectory | io::ErrorKind::InvalidData)
}

/// Names of the entries of `dir`, sorted (oldest recording first).
fn folder_names(dir: &Path) -> io::Result<Vec<String>> {
    let mut names: Vec<String> = fs::read_dir(dir)?
        .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
        .collect();
    names.sort();
    Ok(names)
}

fn read_settled(path: &Path, now: f64) -> io::Result<Option<(Value, f64)>> {
    let mtime = unix_seconds(fs::metadata(path)?.modified()?);
    if now - mtime < SETTLE_SECONDS {
        return Ok(None);
    }
    // Unparseable means half-written; a later run retries.
    Ok(serde_json::from_slice(&fs::read(path)?).ok().map(|meta| (meta, mtime)))
}

/// The parsed meta.json and its mtime, or `None` when it is missing, unfinished or unreadable as JSON.
fn read_meta(path: &Path, now: f64) -> io::Result<Option<(Value, f64)>> {
    match read_settled(path, now) {
        Err(e) if is_skippable(&e) => Ok(None),
        other => other,
    }
}

/// Every meeting in `dir` that `is_synced` does not claim, oldest first.
pub fn unsynced_meetings(dir: &Path, is_synced: impl Fn(&str) -> bool) -> io::Result<Vec<Meeting>> {
    let now = unix_seconds(SystemTime::now());
    let mut meetings = Vec::new();
    for folder in folder_names(dir)? {
        if is_synced(&folder) {
            continue;
        }
        if let Some((meta, mtime)) = read_meta(&dir.join(&folder).join("meta.json"), now)? {
            meetings.extend(Meeting::from_meta(folder, &meta, mtime));
        }
    }
    Ok(meetings)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn skips_unfinished_synced_and_foreign_folders() {
        let dir = std::env::temp_dir().join(format!("sw2obs-rec-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for (name, meta) in [("1", r#"{"kind":"meeting"}"#), ("2", r#"{"kind":"meeting"}"#), ("3", "{bad")] {
            fs::create_dir_all(dir.join(name)).unwrap();
            fs::write(dir.join(name).join("meta.json"), meta).unwrap();
        }
        fs::write(dir.join("stray-file"), "").unwrap();
        // Just written: still settling.
        assert!(unsynced_meetings(&dir, |_| false).unwrap().is_empty());
        let old = SystemTime::now() - std::time::Duration::from_secs(3600);
        for name in ["1", "2", "3"] {
            fs::File::options().write(true).open(dir.join(name).join("meta.json")).unwrap().set_modified(old).unwrap();
        }
        let ids: Vec<String> = unsynced_meetings(&dir, |id| id == "2").unwrap().into_iter().map(|m| m.id).collect();
        assert_eq!(ids, ["1"]);
        fs::remove_dir_all(&dir).unwrap();
    }
}
