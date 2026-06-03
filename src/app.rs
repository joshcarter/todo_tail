//! Application state. Holds the current snapshot and bookkeeping for the
//! footer. Scroll offsets are reserved here for the planned (but not yet wired)
//! per-panel scrolling feature.

use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::model::Snapshot;
use crate::parse;

pub struct App {
    /// Canonical project root being watched.
    pub root: PathBuf,
    /// Most recently parsed state.
    pub snapshot: Snapshot,
    /// Set when the user asks to quit (`q` or Ctrl-C).
    pub should_quit: bool,
    /// When the snapshot was last rebuilt, for the footer's freshness readout.
    last_update: Instant,
}

impl App {
    pub fn new(root: PathBuf) -> Self {
        let snapshot = parse::snapshot(&root);
        App {
            root,
            snapshot,
            should_quit: false,
            last_update: Instant::now(),
        }
    }

    /// Re-read all watched files and replace the snapshot.
    pub fn reload(&mut self) {
        self.snapshot = parse::snapshot(&self.root);
        self.last_update = Instant::now();
    }

    pub fn quit(&mut self) {
        self.should_quit = true;
    }

    /// Short, home-relative-ish path for the footer.
    pub fn root_display(&self) -> String {
        display_path(&self.root)
    }

    /// Freshness indicator: how long ago the snapshot was last rebuilt.
    /// Timezone-free, which is what a tail-style tool actually wants.
    pub fn last_update_display(&self) -> String {
        let secs = self.last_update.elapsed().as_secs();
        match secs {
            0 => "just now".to_string(),
            1 => "1s ago".to_string(),
            s if s < 60 => format!("{s}s ago"),
            s if s < 3600 => format!("{}m ago", s / 60),
            s => format!("{}h ago", s / 3600),
        }
    }
}

fn display_path(root: &Path) -> String {
    if let Ok(home) = std::env::var("HOME") {
        if let Ok(rel) = root.strip_prefix(&home) {
            return format!("~/{}", rel.display());
        }
    }
    root.display().to_string()
}
