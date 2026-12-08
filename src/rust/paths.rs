//! Default locations and path normalisation.

use std::fs;
use std::path::{Path, PathBuf};

pub fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).or_else(std::env::home_dir).unwrap_or_default()
}

pub fn default_recordings() -> PathBuf {
    home().join("Documents/superwhisper/recordings")
}

pub fn default_state() -> PathBuf {
    home().join(".local/state/sw2obsidian/state.json")
}

pub fn obsidian_config() -> PathBuf {
    home().join("Library/Application Support/obsidian/obsidian.json")
}

fn expand_tilde(path: &Path) -> PathBuf {
    match path.strip_prefix("~") {
        Ok(rest) => home().join(rest),
        Err(_) => path.to_path_buf(),
    }
}

/// Expand a leading `~` and make the path absolute; unlike `canonicalize` this works for a missing path.
pub fn resolve(path: &Path) -> PathBuf {
    let expanded = expand_tilde(path);
    fs::canonicalize(&expanded)
        .or_else(|_| std::path::absolute(&expanded))
        .unwrap_or(expanded)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_makes_missing_paths_absolute() {
        assert!(resolve(Path::new("no/such/dir")).is_absolute());
        assert_eq!(resolve(Path::new("~/x/../y")).file_name().unwrap(), "y");
    }
}
