//! The one error type; `main` is the only place that turns it into an exit code.

use std::fmt;
use std::io;

const FULL_DISK_ACCESS_HINT: &str =
    "under cron, add /usr/sbin/cron to System Settings > Privacy & Security > Full Disk Access";

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    /// A problem the user has to fix, with the full message to show.
    Fatal(String),
}

impl Error {
    pub fn fatal(message: impl Into<String>) -> Self {
        Error::Fatal(message.into())
    }
}

/// An I/O error as shown to the user; a permission problem gets the macOS hint.
pub fn io_message(e: &io::Error) -> String {
    if e.kind() == io::ErrorKind::PermissionDenied {
        format!("{e} ({FULL_DISK_ACCESS_HINT})")
    } else {
        e.to_string()
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(e) => f.write_str(&io_message(e)),
            Error::Fatal(message) => f.write_str(message),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn permission_errors_get_the_hint() {
        let e = Error::from(io::Error::from(io::ErrorKind::PermissionDenied));
        assert!(e.to_string().contains("Full Disk Access"));
        let e = Error::from(io::Error::from(io::ErrorKind::NotFound));
        assert!(!e.to_string().contains("Full Disk Access"));
    }
}
