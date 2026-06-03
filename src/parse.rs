//! Reading and parsing of the /refine TODO/DONE files into a [`Snapshot`].
//!
//! Parsing is deliberately tolerant: missing files are treated as empty (they
//! simply haven't been created yet), and lines that don't match the checkbox
//! grammar are skipped rather than erroring. The only hard requirement is that
//! the project root exists.

use std::collections::HashSet;
use std::fs;
use std::path::Path;

use crate::model::{DoneGroup, Item, Snapshot};

const CRITICAL_FILE: &str = "TODO_CRITICAL.md";
const BACKLOG_FILE: &str = "TODO_BACKLOG.md";
const SCRAPS_FILE: &str = "TODO_SCRAPS.md";
const DONE_FILE: &str = "DONE.md";

/// Header for the synthetic group of items that are closed (`[x]`) but still
/// living in a TODO file — refine hasn't swept them to DONE.md yet.
const UNSWEPT_LABEL: &str = "closed — not yet swept to DONE.md";

/// Re-read project TODO/DONE files and reconstruct the current task state,
/// separating open items (their own panes) from recently completed ones (done pane).
pub fn snapshot(root: &Path) -> Snapshot {
    let mut snap = Snapshot::default();
    let help = help_needed_ids(root, &mut snap.notes);

    // Split each TODO file's items into still-open (their own pane) and already
    // closed-but-unswept (which would otherwise vanish — they're not open, and
    // not in DONE.md yet). The closed ones are the *most* recently finished, so
    // they go at the top of the done pane.
    let mut unswept: Vec<Item> = Vec::new();
    for item in read_items(&root.join(CRITICAL_FILE), &help, &mut snap.notes) {
        if item.done {
            unswept.push(item);
        } else {
            snap.critical.push(item);
        }
    }
    for item in read_items(&root.join(BACKLOG_FILE), &HashSet::new(), &mut snap.notes) {
        if item.done {
            unswept.push(item);
        } else {
            snap.backlog.push(item);
        }
    }
    // SCRAPS contributes only its finished items to the done pane; open scraps
    // (orphaned leaf nodes) aren't shown in any pane.
    for item in read_items(&root.join(SCRAPS_FILE), &HashSet::new(), &mut snap.notes) {
        if item.done {
            unswept.push(item);
        }
    }

    snap.done = read_done_groups(&root.join(DONE_FILE), &mut snap.notes);
    if !unswept.is_empty() {
        snap.done.insert(0, DoneGroup { date: UNSWEPT_LABEL.to_string(), items: unswept, is_synthetic: true });
    }
    snap
}

/// Names of files in `root` are watched for change detection. Returned so the
/// watcher and parser agree on what matters.
pub fn watched_file_names() -> [&'static str; 4] {
    [CRITICAL_FILE, BACKLOG_FILE, SCRAPS_FILE, DONE_FILE]
}

/// True when a changed path's file name is one we render (a TODO/DONE file or a
/// HELP_NEEDED marker). Used to debounce-filter watcher events.
pub fn is_relevant(name: &str) -> bool {
    watched_file_names().contains(&name) || name.starts_with("HELP_NEEDED-")
}

/// Collect the TD ids that currently have a `HELP_NEEDED-<id>.md` at the root.
fn help_needed_ids(root: &Path, notes: &mut Vec<String>) -> HashSet<String> {
    let mut ids = HashSet::new();
    let entries = match fs::read_dir(root) {
        Ok(e) => e,
        Err(e) => {
            notes.push(format!("cannot read project dir: {e}"));
            return ids;
        }
    };
    for entry in entries.flatten() {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if let Some(rest) = name.strip_prefix("HELP_NEEDED-") {
            if let Some(id) = rest.strip_suffix(".md") {
                if !id.is_empty() {
                    ids.insert(id.to_string());
                }
            }
        }
    }
    ids
}

/// Read a TODO file and return all its checkbox items (open and closed),
/// hierarchy intact. The caller partitions by `done`.
fn read_items(path: &Path, help: &HashSet<String>, notes: &mut Vec<String>) -> Vec<Item> {
    let text = match read_optional(path, notes) {
        Some(t) => t,
        None => return Vec::new(),
    };
    text.lines()
        .filter_map(parse_checkbox)
        .map(|mut item| {
            item.help_needed = help.contains(&item.id);
            item
        })
        .collect()
}

/// Parse DONE.md into chronological groups of finished tasks, newest first.
/// Dates sort lexicographically which matches chronological order (YYYY-MM-DD).
fn read_done_groups(path: &Path, notes: &mut Vec<String>) -> Vec<DoneGroup> {
    let text = match read_optional(path, notes) {
        Some(t) => t,
        None => return Vec::new(),
    };

    let mut groups: Vec<DoneGroup> = Vec::new();
    for line in text.lines() {
        if let Some(date) = parse_heading_date(line) {
            groups.push(DoneGroup { date, items: Vec::new(), is_synthetic: false });
        } else if let Some(item) = parse_checkbox(line) {
            if !item.done {
                continue;
            }
            match groups.last_mut() {
                Some(g) => g.items.push(item),
                None => {
                    // Items before any dated heading: bucket them under "".
                    groups.push(DoneGroup { date: String::new(), items: vec![item], is_synthetic: false });
                }
            }
        }
    }

    groups.retain(|g| !g.items.is_empty());
    // Newest first. Empty-date groups (un-headed) sort last.
    groups.sort_by(|a, b| b.date.cmp(&a.date));
    groups
}

/// Read a file, returning `None` if it simply doesn't exist (not an error for a
/// project that hasn't created every file yet). Other IO errors are noted.
fn read_optional(path: &Path, notes: &mut Vec<String>) -> Option<String> {
    match fs::read_to_string(path) {
        Ok(t) => Some(t),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        Err(e) => {
            let name = path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            notes.push(format!("{name}: {e}"));
            None
        }
    }
}

/// Parse a `## YYYY-MM-DD ...` heading, returning the date portion. Falls back
/// to the trimmed heading text if no leading date is present.
fn parse_heading_date(line: &str) -> Option<String> {
    let rest = line.strip_prefix("## ")?;
    let token = rest.split_whitespace().next().unwrap_or("");
    if looks_like_date(token) {
        Some(token.to_string())
    } else {
        Some(rest.trim().to_string())
    }
}

fn looks_like_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter().enumerate().all(|(i, c)| {
            if i == 4 || i == 7 {
                *c == b'-'
            } else {
                c.is_ascii_digit()
            }
        })
}

/// Parse one checkbox line. Returns `None` for non-checkbox lines.
///
/// Accepts `- [ ]`, `- [x]`, `- [X]` and the `*` bullet variant, with any
/// leading indentation. The first whitespace-delimited token after the box is
/// taken as the id; everything after it is the text.
fn parse_checkbox(line: &str) -> Option<Item> {
    let trimmed = line.trim_start();
    let indent = line.len() - trimmed.len();

    let body = trimmed
        .strip_prefix("- ")
        .or_else(|| trimmed.strip_prefix("* "))?;

    let (done, rest) = if let Some(r) = body.strip_prefix("[ ]") {
        (false, r)
    } else if let Some(r) = body.strip_prefix("[x]").or_else(|| body.strip_prefix("[X]")) {
        (true, r)
    } else {
        return None;
    };

    let rest = rest.trim_start();
    let mut parts = rest.splitn(2, char::is_whitespace);
    let id = parts.next().unwrap_or("").to_string();
    let text = parts.next().unwrap_or("").trim().to_string();

    Some(Item { id, text, done, indent, help_needed: false })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_open_and_done() {
        let open = parse_checkbox("- [ ] TD-1 do a thing").unwrap();
        assert_eq!(open.id, "TD-1");
        assert_eq!(open.text, "do a thing");
        assert!(!open.done);

        let done = parse_checkbox("  - [x] TD-2.a finished it").unwrap();
        assert!(done.done);
        assert_eq!(done.indent, 2);
        assert_eq!(done.id, "TD-2.a");
        assert_eq!(done.text, "finished it");

        // Uppercase [X] must also be recognised as done.
        assert!(parse_checkbox("- [X] TD-3 upcase").unwrap().done);
    }

    #[test]
    fn rejects_non_checkbox() {
        assert!(parse_checkbox("### TD-80.B: a heading").is_none());
        assert!(parse_checkbox("just a note line").is_none());
        assert!(parse_checkbox("").is_none());
    }

    #[test]
    fn star_bullet_and_no_text() {
        let star = parse_checkbox("* [ ] TD-9").unwrap();
        assert_eq!(star.id, "TD-9");
        assert_eq!(star.text, "");
        assert!(!star.done);
        assert_eq!(star.indent, 0);
    }

    #[test]
    fn closed_unswept_items_surface_in_done() {
        // A closed item still sitting in a TODO file must appear in the done
        // pane (top group), not vanish, while open items stay in their pane.
        let dir = std::env::temp_dir().join(format!("todo_tail_test_{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join(CRITICAL_FILE),
            "- [ ] TD-1 still open\n- [x] TD-2 just closed\n",
        )
        .unwrap();
        // A finished scrap surfaces in the done pane; an open scrap stays hidden.
        fs::write(
            dir.join(SCRAPS_FILE),
            "- [x] TD-3 scrap done\n- [ ] TD-4 scrap open\n",
        )
        .unwrap();
        fs::write(dir.join(DONE_FILE), "## 2026-06-01 refinement\n- [x] TD-0 old\n").unwrap();

        let snap = snapshot(&dir);

        assert_eq!(snap.critical.len(), 1);
        assert_eq!(snap.critical[0].id, "TD-1");

        // First done group is the unswept one: the closed TODO item plus the
        // finished scrap, in file order (critical, then scraps).
        assert_eq!(snap.done[0].date, UNSWEPT_LABEL);
        let unswept_ids: Vec<&str> = snap.done[0].items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(unswept_ids, ["TD-2", "TD-3"]);
        // The open scrap appears nowhere — not in done, not in critical, not in backlog.
        assert!(!unswept_ids.contains(&"TD-4"));
        assert!(!snap.critical.iter().any(|i| i.id == "TD-4"));
        assert_eq!(snap.backlog.len(), 0);
        // The dated DONE.md group still follows.
        assert_eq!(snap.done[1].date, "2026-06-01");
        assert_eq!(snap.done_count(), 3);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn heading_date_detection() {
        assert_eq!(parse_heading_date("## 2026-06-03 refinement").as_deref(), Some("2026-06-03"));
        assert_eq!(parse_heading_date("## Some notes").as_deref(), Some("Some notes"));
        assert!(parse_heading_date("# top level").is_none());
        assert!(looks_like_date("2026-06-03"));
        assert!(!looks_like_date("2026/06/03"));
        assert!(!looks_like_date("2026-6-03"));   // wrong length
        assert!(!looks_like_date("abcd-ef-gh"));  // non-digits
        assert!(!looks_like_date(""));

        // Fallback heading text is trimmed.
        assert_eq!(parse_heading_date("##  padded  ").as_deref(), Some("padded"));
    }
}
