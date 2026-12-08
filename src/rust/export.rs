//! Writing notes into the vault, never overwriting anything.

use std::collections::HashSet;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use crate::meeting::Meeting;
use crate::note::{file_stem, render};

const MAX_SUFFIX: u32 = 1000;

/// Create `path` with `content`; fails with `AlreadyExists` instead of overwriting.
fn write_new(path: &Path, content: &str) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).mode(0o644).open(path)?;
    file.write_all(content.as_bytes()).inspect_err(|_| {
        let _ = fs::remove_file(path); // don't leave a half-written note behind
    })
}

fn create_dir_if_missing(dir: &Path) -> io::Result<()> {
    match fs::create_dir(dir) {
        Err(e) if e.kind() != io::ErrorKind::AlreadyExists => Err(e),
        _ => Ok(()),
    }
}

/// 'stem.md', 'stem-2.md', 'stem-3.md', ...
fn candidate_names(stem: &str) -> impl Iterator<Item = String> + '_ {
    (1..MAX_SUFFIX).map(move |n| if n == 1 { format!("{stem}.md") } else { format!("{stem}-{n}.md") })
}

/// Names are compared case-insensitively: the vault may live on a case-insensitive file system.
fn claim_key(path: &Path) -> String {
    path.to_string_lossy().to_lowercase()
}

pub struct Exporter<'a> {
    vault: &'a Path,
    dry_run: bool,
    /// Paths handed out during this run; a dry run writes nothing, so it has to remember them.
    taken: HashSet<String>,
}

impl<'a> Exporter<'a> {
    pub fn new(vault: &'a Path, dry_run: bool) -> Self {
        Exporter { vault, dry_run, taken: HashSet::new() }
    }

    /// Put the meeting under the first free name in `<vault>/<year>/` and return its path.
    pub fn export(&mut self, meeting: &Meeting) -> io::Result<PathBuf> {
        let folder = self.vault.join(meeting.start.format("%Y").to_string());
        let stem = file_stem(meeting);
        let content = render(meeting);
        for name in candidate_names(&stem) {
            let path = folder.join(name);
            let key = claim_key(&path);
            if !self.taken.contains(&key) && self.place(&folder, &path, &content)? {
                self.taken.insert(key);
                return Ok(path);
            }
        }
        Err(io::Error::other(format!("no free file name for {stem}.md")))
    }

    /// `true` if the name was free (and, outside a dry run, is now written).
    fn place(&self, folder: &Path, path: &Path, content: &str) -> io::Result<bool> {
        if self.dry_run {
            return Ok(!path.exists());
        }
        create_dir_if_missing(folder)?;
        match write_new(path, content) {
            Ok(()) => Ok(true),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(false),
            Err(e) => Err(e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_vault(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("sw2obs-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn never_overwrites() {
        let dir = temp_vault("export");
        let meeting = Meeting::sample("Sync");
        let mut exporter = Exporter::new(&dir, false);
        let a = exporter.export(&meeting).unwrap();
        let b = exporter.export(&meeting).unwrap();
        assert_eq!(a.file_name().unwrap(), "2026-12-08 Sync.md");
        assert_eq!(b.file_name().unwrap(), "2026-12-08 Sync-2.md");
        // A fresh run skips what is already on disk.
        let c = Exporter::new(&dir, false).export(&meeting).unwrap();
        assert_eq!(c.file_name().unwrap(), "2026-12-08 Sync-3.md");
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn dry_run_writes_nothing_but_remembers_names() {
        let dir = temp_vault("dry");
        let meeting = Meeting::sample("Sync");
        let mut exporter = Exporter::new(&dir, true);
        assert_eq!(exporter.export(&meeting).unwrap().file_name().unwrap(), "2026-12-08 Sync.md");
        assert_eq!(exporter.export(&meeting).unwrap().file_name().unwrap(), "2026-12-08 Sync-2.md");
        assert!(!dir.join("2026").exists());
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn candidates_count_up() {
        let names: Vec<String> = candidate_names("s").take(3).collect();
        assert_eq!(names, ["s.md", "s-2.md", "s-3.md"]);
    }
}
