//! Data model for parsed TODO/DONE state.
//!
//! A [`Snapshot`] is the complete set of data the three panels render. It is
//! rebuilt from scratch every time a watched file changes, so parsing is the
//! single source of truth and the UI is a pure function of the snapshot.

/// A single checkbox line from a TODO/DONE file.
#[derive(Debug, Clone)]
pub struct Item {
    /// The TD- prefixed id, e.g. `TD-80.B.9`. Empty if the line had no id.
    pub id: String,
    /// The text following the id.
    pub text: String,
    /// Whether the checkbox was `[x]`.
    pub done: bool,
    /// Leading-space count of the bullet, used to reproduce nesting.
    pub indent: usize,
    /// True when a `HELP_NEEDED-<id>.md` exists for this item (CRITICAL only).
    pub help_needed: bool,
}

/// Completed items grouped under one `## YYYY-MM-DD` heading in DONE.md, or
/// the synthetic group of items that are closed but not yet swept there.
#[derive(Debug, Clone)]
pub struct DoneGroup {
    /// The date string parsed from the heading (`YYYY-MM-DD`), or the raw
    /// heading text if no date was found.
    pub date: String,
    pub items: Vec<Item>,
    /// True only for the synthetic "not yet swept" group built by `snapshot`;
    /// false for every real group parsed from DONE.md.
    pub is_synthetic: bool,
}

/// Everything the three panels need for one render.
#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    /// Open items from `TODO_CRITICAL.md`, hierarchy preserved.
    pub critical: Vec<Item>,
    /// Open items from `TODO_BACKLOG.md`, hierarchy preserved.
    pub backlog: Vec<Item>,
    /// Completed items from `DONE.md`, newest group first.
    pub done: Vec<DoneGroup>,
    /// Non-fatal parse/read problems to surface in the footer.
    pub notes: Vec<String>,
}

impl Snapshot {
    /// Total open critical items, counting every nesting level.
    pub fn critical_count(&self) -> usize {
        self.critical.len()
    }

    pub fn backlog_count(&self) -> usize {
        self.backlog.len()
    }

    pub fn done_count(&self) -> usize {
        self.done.iter().map(|g| g.items.len()).sum()
    }

    /// Number of critical items currently flagged HELP_NEEDED.
    pub fn help_needed_count(&self) -> usize {
        self.critical.iter().filter(|i| i.help_needed).count()
    }
}
