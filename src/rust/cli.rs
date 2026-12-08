//! Command line: parsing, and turning the arguments into validated settings.

use std::path::PathBuf;

use clap::Parser;

use crate::error::Error;
use crate::paths::{default_recordings, default_state, resolve};
use crate::vaults::missing_vault_message;

#[derive(Parser)]
#[command(about = "Copy Superwhisper meeting notes into an Obsidian vault.")]
pub struct Args {
    /// vault directory (required; if omitted, the known Obsidian vaults are listed)
    vault: Option<PathBuf>,
    /// Superwhisper recordings folder
    #[arg(long, default_value_os_t = default_recordings())]
    recordings: PathBuf,
    /// file remembering which meetings were copied
    #[arg(long, default_value_os_t = default_state())]
    state: PathBuf,
    /// print the actions without writing anything
    #[arg(short = 'n', long)]
    dry_run: bool,
    /// also print a summary when nothing was copied
    #[arg(short, long)]
    verbose: bool,
}

/// Arguments after resolving paths and checking that the folders exist.
pub struct Settings {
    pub vault: PathBuf,
    pub recordings: PathBuf,
    pub state_path: PathBuf,
    pub dry_run: bool,
    pub verbose: bool,
}

impl Args {
    pub fn into_settings(self) -> Result<Settings, Error> {
        let vault = self.vault.ok_or_else(|| Error::Fatal(missing_vault_message()))?;
        let vault = resolve(&vault);
        let recordings = resolve(&self.recordings);
        if !vault.is_dir() {
            return Err(Error::fatal(format!("Vault not found: {}", vault.display())));
        }
        if !recordings.is_dir() {
            return Err(Error::fatal(format!("Recordings folder not found: {}", recordings.display())));
        }
        Ok(Settings {
            vault,
            recordings,
            state_path: resolve(&self.state),
            dry_run: self.dry_run,
            verbose: self.verbose,
        })
    }
}
