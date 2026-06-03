//! todo_tail — a `tail -f` for /refine TODO files.
//!
//! Splits the terminal into three stacked panels: critical items on top,
//! backlog candidates in the middle, and recently-finished work on the bottom.
//! Watches the project's TODO/DONE files and redraws on change. Quit with `q`
//! or Ctrl-C.

mod app;
mod model;
mod parse;
mod ui;

use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::Duration;

use notify::{RecommendedWatcher, RecursiveMode, Watcher};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind, KeyModifiers};

use app::App;

/// How long the event loop blocks waiting for input before looping. Keeps the
/// footer's "updated Ns ago" readout fresh and bounds file-change latency.
const TICK: Duration = Duration::from_millis(500);

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let root = match parse_args() {
        Args::Run(path) => path,
        Args::Help => {
            print_help();
            return Ok(());
        }
        Args::Version => {
            println!("todo_tail {}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        Args::Error(msg) => {
            eprintln!("todo_tail: {msg}");
            eprintln!("try 'todo_tail --help'");
            std::process::exit(2);
        }
    };

    let mut terminal = ratatui::init();
    let result = run(&mut terminal, root);
    ratatui::restore();
    result
}

fn run(terminal: &mut ratatui::DefaultTerminal, root: PathBuf) -> Result<(), Box<dyn std::error::Error>> {
    let mut app = App::new(root);

    // Watch the project directory (non-recursive: every file we care about
    // lives directly under the root). The watcher is held for the loop's
    // lifetime; dropping it stops notifications.
    let (tx, rx) = mpsc::channel();
    let mut watcher: RecommendedWatcher = notify::recommended_watcher(move |res| {
        // A send failure just means the UI has exited; ignore it.
        let _ = tx.send(res);
    })?;
    watcher.watch(&app.root, RecursiveMode::NonRecursive)?;

    while !app.should_quit {
        terminal.draw(|frame| ui::draw(frame, &app))?;

        if event::poll(TICK)? {
            handle_event(&mut app, event::read()?);
        }
        let mut watcher_errors: Vec<String> = Vec::new();
        if drain_file_events(&rx, &mut watcher_errors) {
            app.reload();
        }
        app.snapshot.notes.extend(watcher_errors);
    }
    Ok(())
}

/// Translate an input event into an app action.
fn handle_event(app: &mut App, ev: Event) {
    if let Event::Key(key) = ev {
        if key.kind != KeyEventKind::Press {
            return;
        }
        let ctrl_c = key.modifiers.contains(KeyModifiers::CONTROL)
            && matches!(key.code, KeyCode::Char('c') | KeyCode::Char('C'));
        if ctrl_c || matches!(key.code, KeyCode::Char('q') | KeyCode::Char('Q')) {
            app.quit();
        }
    }
}

/// Drain all pending watcher messages without blocking. Returns true if any of
/// them touched a file we render, meaning a reload is warranted. Watcher errors
/// are collected into `notes` so they surface in the footer.
fn drain_file_events(rx: &Receiver<notify::Result<notify::Event>>, notes: &mut Vec<String>) -> bool {
    let mut relevant = false;
    while let Ok(res) = rx.try_recv() {
        match res {
            Ok(ev) => {
                for path in &ev.paths {
                    if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                        if parse::is_relevant(name) {
                            relevant = true;
                        }
                    }
                }
            }
            Err(e) => notes.push(format!("watcher error: {e}")),
        }
    }
    relevant
}

enum Args {
    Run(PathBuf),
    Help,
    Version,
    Error(String),
}

/// Parse `[PATH]` plus `-h/--help` and `-V/--version`. Defaults to the current
/// working directory.
fn parse_args() -> Args {
    let mut path: Option<PathBuf> = None;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "-h" | "--help" => return Args::Help,
            "-V" | "--version" => return Args::Version,
            s if s.starts_with('-') => return Args::Error(format!("unknown option '{s}'")),
            s => {
                if path.is_some() {
                    return Args::Error("expected at most one PATH argument".into());
                }
                path = Some(PathBuf::from(s));
            }
        }
    }

    let root = path.unwrap_or_else(|| PathBuf::from("."));
    match resolve_root(&root) {
        Ok(p) => Args::Run(p),
        Err(msg) => Args::Error(msg),
    }
}

/// Canonicalize the root and confirm it's a directory.
fn resolve_root(root: &Path) -> Result<PathBuf, String> {
    let canon = root
        .canonicalize()
        .map_err(|e| format!("{}: {e}", root.display()))?;
    if !canon.is_dir() {
        return Err(format!("{} is not a directory", canon.display()));
    }
    Ok(canon)
}

fn print_help() {
    println!(
        "todo_tail {ver} — tail -f for /refine TODO files

USAGE:
    todo_tail [PATH]

ARGS:
    PATH    Project root containing TODO_CRITICAL.md, TODO_BACKLOG.md, and
            DONE.md. Defaults to the current directory.

KEYS:
    q, Ctrl-C    quit

The view auto-refreshes when the watched files change.",
        ver = env!("CARGO_PKG_VERSION")
    );
}
