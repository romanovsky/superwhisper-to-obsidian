//! What a note looks like: its file name and its Markdown.

use crate::meeting::Meeting;

/// macOS limits a file name to 255 bytes; the date prefix, "-NN" and ".md" need about 20 of them.
const MAX_NAME_BYTES: usize = 180;

/// Characters that are illegal in file names or break [[wikilinks]] in Obsidian.
fn is_unsafe_name_char(c: char) -> bool {
    matches!(c, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '#' | '^' | '[' | ']')
        || c <= '\u{1f}'
        || c == '\u{7f}'
}

fn is_separator(c: char) -> bool {
    is_unsafe_name_char(c) || c.is_whitespace() || c == '-'
}

/// Replace every run of separators with a single '-'.
fn collapse_separators(title: &str) -> String {
    let mut out = String::with_capacity(title.len());
    let mut in_run = false;
    for c in title.chars() {
        if is_separator(c) {
            if !in_run {
                out.push('-');
            }
            in_run = true;
        } else {
            out.push(c);
            in_run = false;
        }
    }
    out
}

/// The longest prefix of `s` of at most `max` bytes that does not cut a character in half.
fn truncate_bytes(s: &str, max: usize) -> &str {
    let mut end = s.len().min(max);
    while !s.is_char_boundary(end) {
        end -= 1;
    }
    &s[..end]
}

fn trim_edges(s: &str) -> &str {
    s.trim_matches(['-', '.'])
}

/// 'Q&A: Roadmap / Q1' -> 'Q&A-Roadmap-Q1'
pub fn slug(title: &str) -> String {
    let collapsed = collapse_separators(title);
    let name = trim_edges(truncate_bytes(trim_edges(&collapsed), MAX_NAME_BYTES));
    if name.is_empty() { "Meeting".to_string() } else { name.to_string() }
}

/// '2026-12-08 Q&A-Roadmap-Q1'
pub fn file_stem(meeting: &Meeting) -> String {
    format!("{} {}", meeting.start.format("%Y-%m-%d"), slug(&meeting.title))
}

fn tag_block(meeting: &Meeting) -> String {
    // At the end of the note the '#' is what makes them tags (Obsidian reads YAML properties only from
    // the top of a file); the blank line before '---' keeps the last paragraph from turning into a heading.
    format!(
        "---\ntags:\n  - #y{}\n  - #y{}\n  - #meeting\n  - #superwhisper\n---",
        meeting.start.format("%Y"),
        meeting.start.format("%Y-%m"),
    )
}

fn attendee_list(attendees: &[String]) -> String {
    let items: Vec<String> = attendees.iter().map(|a| format!("- {a}")).collect();
    format!("## Attendees\n{}", items.join("\n"))
}

pub fn render(meeting: &Meeting) -> String {
    let mut parts = vec![meeting.notes.clone()];
    if !meeting.private_notes.is_empty() {
        parts.push(format!("## Private notes\n\n{}", meeting.private_notes));
    }
    if !meeting.attendees.is_empty() {
        parts.push(attendee_list(&meeting.attendees));
    }
    parts.push(tag_block(meeting));
    parts.join("\n\n") + "\n"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slug_cleans_title() {
        assert_eq!(slug("Q&A: Roadmap / Q1"), "Q&A-Roadmap-Q1");
        assert_eq!(slug("  --..weekly [sync]#1.. "), "weekly-sync-1");
        assert_eq!(slug("///"), "Meeting");
    }

    #[test]
    fn slug_truncates_on_char_boundary() {
        let s = slug(&"é".repeat(200));
        assert!(s.len() <= MAX_NAME_BYTES);
        assert!(s.chars().all(|c| c == 'é'));
    }

    #[test]
    fn stem_starts_with_the_date() {
        assert_eq!(file_stem(&Meeting::sample("Sync / 1")), "2026-12-08 Sync-1");
    }

    #[test]
    fn render_layout() {
        let meeting = Meeting {
            attendees: vec!["Ann".into(), "Bob".into()],
            notes: "- [ ] do it".into(),
            private_notes: "secret".into(),
            ..Meeting::sample("T")
        };
        assert_eq!(
            render(&meeting),
            "- [ ] do it\n\n## Private notes\n\nsecret\n\n## Attendees\n- Ann\n- Bob\n\n\
             ---\ntags:\n  - #y2026\n  - #y2026-12\n  - #meeting\n  - #superwhisper\n---\n"
        );
    }

    #[test]
    fn render_without_optional_sections() {
        let out = render(&Meeting::sample("T"));
        assert!(out.starts_with("notes\n\n---\ntags:"));
        assert!(!out.contains("## "));
    }
}
