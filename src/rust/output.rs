//! Output: every line printed starts with the date and time (panics, fatal errors and usage
//! errors included), so the crontab line only has to append to the log.

use std::io::{self, Write};

use chrono::Local;

fn stamp_lines(message: &str, now: &str) -> String {
    message.split('\n').map(|line| format!("{now} {line}\n")).collect()
}

fn emit(message: &str, mut stream: impl Write) {
    let now = Local::now().format("%Y-%m-%d %H:%M:%S").to_string();
    // A closed pipe or full disk must not turn logging into a panic.
    let _ = stream.write_all(stamp_lines(message, &now).as_bytes());
    let _ = stream.flush();
}

pub fn log(message: &str) {
    emit(message, io::stdout());
}

pub fn log_err(message: &str) {
    emit(message, io::stderr());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_is_stamped() {
        assert_eq!(stamp_lines("a\nb", "T"), "T a\nT b\n");
    }
}
