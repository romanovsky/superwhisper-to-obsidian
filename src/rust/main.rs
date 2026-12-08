//! Copy finished Superwhisper meeting notes into the Obsidian vault.
//!
//! ```text
//! ~/Documents/superwhisper/recordings/<id>/meta.json   (kind "meeting")
//!     ->  <vault>/2026/2026-12-08 Meeting-name.md
//! ```
//!
//! A meeting is copied once, after Superwhisper has finished writing its notes: the notes
//! as Superwhisper wrote them (already Markdown, action items are Obsidian tasks), then
//! private notes and attendees if there are any, then a block of #tags. Copied meetings
//! are remembered in a state file, so a note you delete or rename in the vault does not
//! come back, and an existing note is never overwritten.
//!
//! ```text
//! sw2obsidian --dry-run VAULT   print the actions, change nothing
//! sw2obsidian VAULT             copy new meetings
//! ```
//!
//! VAULT is required; without it the program lists the vaults Obsidian knows about.
//!
//! Cron, every 5 minutes (prints only when something was copied or went wrong, every line
//! starting with the date and time). Paths come from $HOME, which cron sets:
//!
//! ```text
//! */5 * * * * $HOME/.local/bin/sw2obsidian ~/Documents/obsidian/my-vault >> $HOME/Library/Logs/sw2obsidian.log 2>&1
//! ```
//!
//! Install with `cargo install --path .` (or copy target/release/sw2obsidian).
//!
//! The recordings and the vault are both under ~/Documents, which macOS protects: add
//! the binary (or /usr/sbin/cron) to System Settings > Privacy & Security > Full Disk Access.
//!
//! Reads the recordings folder directly instead of calling the `superwhisper` CLI; only
//! the `recordings` module knows where the data comes from.

mod cli;
mod error;
mod export;
mod meeting;
mod note;
mod output;
mod paths;
mod recordings;
mod state;
mod sync;
mod text;
mod vaults;

use std::process;

use clap::{error::ErrorKind, Parser};

use crate::cli::Args;
use crate::output::log_err;

/// Parse the command line; usage errors exit with 2 and, like everything else, are time-stamped.
fn parse_args() -> Args {
    Args::try_parse().unwrap_or_else(|e| match e.kind() {
        // --help / --version go to stdout, untimestamped.
        ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => e.exit(),
        _ => {
            log_err(e.render().to_string().trim_end());
            process::exit(2);
        }
    })
}

fn main() {
    std::panic::set_hook(Box::new(|info| log_err(&format!("panic: {info}"))));
    let result = parse_args().into_settings().and_then(|settings| sync::run(&settings));
    match result {
        Ok(code) => process::exit(code),
        Err(e) => {
            log_err(&e.to_string());
            process::exit(1);
        }
    }
}
