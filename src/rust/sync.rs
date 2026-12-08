//! One run: find the new meetings, write their notes, remember them.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use crate::cli::Settings;
use crate::error::{io_message, Error};
use crate::export::Exporter;
use crate::meeting::Meeting;
use crate::output::{log, log_err};
use crate::recordings::unsynced_meetings;
use crate::state::State;

enum Outcome {
    Exported,
    /// Still recording, or Superwhisper is still writing the notes.
    Waiting,
    Failed,
}

#[derive(Default)]
struct Summary {
    exported: u32,
    waiting: u32,
    failed: u32,
}

impl Summary {
    fn add(&mut self, outcome: Outcome) {
        match outcome {
            Outcome::Exported => self.exported += 1,
            Outcome::Waiting => self.waiting += 1,
            Outcome::Failed => self.failed += 1,
        }
    }

    fn line(&self, dry_run: bool) -> String {
        let verb = if dry_run { "would export" } else { "exported" };
        format!("{}{verb} {}, waiting for notes {}, failed {}", dry_prefix(dry_run), self.exported, self.waiting, self.failed)
    }

    fn exit_code(&self) -> i32 {
        i32::from(self.failed > 0)
    }
}

fn dry_prefix(dry_run: bool) -> &'static str {
    if dry_run { "[dry-run] " } else { "" }
}

/// Take the lock that keeps two runs apart; `None` if the previous run is still going.
/// The lock is released when the returned file is dropped (or the process exits).
fn acquire_lock(state_path: &Path) -> io::Result<Option<File>> {
    if let Some(parent) = state_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let lock = File::create(state_path.with_extension("lock"))?;
    match lock.try_lock() {
        Ok(()) => Ok(Some(lock)),
        Err(fs::TryLockError::WouldBlock) => Ok(None),
        Err(fs::TryLockError::Error(e)) => Err(e),
    }
}

fn relative_to<'a>(path: &'a Path, base: &Path) -> &'a Path {
    path.strip_prefix(base).unwrap_or(path)
}

/// Export one meeting. A failed export is reported and counted; only a failure to save the state aborts.
fn process(meeting: &Meeting, exporter: &mut Exporter, state: &mut State, settings: &Settings) -> io::Result<Outcome> {
    if meeting.notes.is_empty() {
        return Ok(Outcome::Waiting);
    }
    let note = match exporter.export(meeting) {
        Ok(note) => note,
        Err(e) => {
            log_err(&format!("ERROR {}: {}", meeting.id, io_message(&e)));
            return Ok(Outcome::Failed);
        }
    };
    let rel: PathBuf = relative_to(&note, &settings.vault).to_path_buf();
    if !settings.dry_run {
        state.record(&meeting.id, &rel);
        state.save(&settings.state_path)?;
    }
    log(&format!("{}{} -> {}", dry_prefix(settings.dry_run), meeting.id, rel.display()));
    Ok(Outcome::Exported)
}

/// Returns the exit code.
pub fn run(settings: &Settings) -> Result<i32, Error> {
    let _lock = if settings.dry_run {
        None
    } else {
        match acquire_lock(&settings.state_path)? {
            Some(lock) => Some(lock),
            None => return Ok(0),
        }
    };
    let mut state = State::load(&settings.state_path)?;
    let meetings = unsynced_meetings(&settings.recordings, |id| state.is_synced(id))?;

    let mut exporter = Exporter::new(&settings.vault, settings.dry_run);
    let mut summary = Summary::default();
    for meeting in &meetings {
        summary.add(process(meeting, &mut exporter, &mut state, settings)?);
    }
    if settings.verbose || settings.dry_run {
        log(&summary.line(settings.dry_run));
    }
    Ok(summary.exit_code())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summary_line_and_exit_code() {
        let mut s = Summary::default();
        s.add(Outcome::Exported);
        s.add(Outcome::Waiting);
        assert_eq!(s.line(false), "exported 1, waiting for notes 1, failed 0");
        assert_eq!(s.line(true), "[dry-run] would export 1, waiting for notes 1, failed 0");
        assert_eq!(s.exit_code(), 0);
        s.add(Outcome::Failed);
        assert_eq!(s.exit_code(), 1);
    }

    #[test]
    fn second_lock_is_refused() {
        let path = std::env::temp_dir().join(format!("sw2obs-lock-{}/state.json", std::process::id()));
        let first = acquire_lock(&path).unwrap();
        assert!(first.is_some());
        assert!(acquire_lock(&path).unwrap().is_none());
        drop(first);
        fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }
}
