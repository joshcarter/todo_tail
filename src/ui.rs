//! Rendering. The UI is a pure function of the current [`App`] state: three
//! stacked panels (critical / backlog / done) plus a one-line status footer.

use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use ratatui::Frame;

use crate::app::App;
use crate::model::{Item, Snapshot};

/// Cap on how many spaces of nesting we reproduce, so deep TDs don't push text
/// off-screen.
const MAX_INDENT: usize = 12;

pub fn draw(frame: &mut Frame, app: &App) {
    let snap = &app.snapshot;

    // Body gets everything but the last line, which is the status footer.
    let [body, footer] =
        Layout::vertical([Constraint::Min(0), Constraint::Length(1)]).areas(frame.area());

    // The critical pane disappears entirely when nothing is critical, handing
    // its space to backlog and done.
    if snap.critical.is_empty() {
        let [back, done] =
            Layout::vertical([Constraint::Percentage(60), Constraint::Percentage(40)]).areas(body);
        draw_backlog(frame, back, snap);
        draw_done(frame, done, snap);
    } else {
        let [crit, back, done] = Layout::vertical([
            Constraint::Percentage(40),
            Constraint::Percentage(35),
            Constraint::Percentage(25),
        ])
        .areas(body);
        draw_critical(frame, crit, snap);
        draw_backlog(frame, back, snap);
        draw_done(frame, done, snap);
    }
    draw_footer(frame, footer, app);
}

fn draw_critical(frame: &mut Frame, area: Rect, snap: &Snapshot) {
    let title = if snap.help_needed_count() > 0 {
        format!(
            " CRITICAL — {} open, {} ⚠ blocked ",
            snap.critical_count(),
            snap.help_needed_count()
        )
    } else {
        format!(" CRITICAL — {} open ", snap.critical_count())
    };
    let block = panel_block(&title, Color::Red);
    let lines = open_item_lines(&snap.critical, "(nothing critical)");
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn draw_backlog(frame: &mut Frame, area: Rect, snap: &Snapshot) {
    let title = format!(" BACKLOG — {} open ", snap.backlog_count());
    let block = panel_block(&title, Color::Yellow);
    let lines = open_item_lines(&snap.backlog, "(backlog empty)");
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn draw_done(frame: &mut Frame, area: Rect, snap: &Snapshot) {
    let title = format!(" RECENTLY FINISHED — {} ", snap.done_count());
    let block = panel_block(&title, Color::Green);

    let mut lines: Vec<Line> = Vec::new();
    for group in &snap.done {
        if !group.date.is_empty() {
            // Dated DONE.md sections are dim gray; the synthetic "not yet swept"
            // group (a non-date label) is highlighted as pending action.
            let is_date = group.date.as_bytes().first().is_some_and(u8::is_ascii_digit);
            let style = if is_date {
                Style::new().fg(Color::DarkGray).add_modifier(Modifier::BOLD)
            } else {
                Style::new().fg(Color::Yellow).add_modifier(Modifier::BOLD)
            };
            lines.push(Line::from(Span::styled(group.date.clone(), style)));
        }
        for item in &group.items {
            lines.push(done_line(item));
        }
    }
    if lines.is_empty() {
        lines.push(empty_line("(nothing finished yet)"));
    }
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

fn draw_footer(frame: &mut Frame, area: Rect, app: &App) {
    let mut spans = vec![
        Span::styled(" q", Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
        Span::raw("/"),
        Span::styled("^C", Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD)),
        Span::raw(" quit  │  "),
        Span::styled(app.root_display(), Style::new().fg(Color::Blue)),
        Span::raw("  │  updated "),
        Span::styled(app.last_update_display(), Style::new().fg(Color::DarkGray)),
    ];
    if let Some(note) = app.snapshot.notes.first() {
        spans.push(Span::raw("  │  "));
        spans.push(Span::styled(note.clone(), Style::new().fg(Color::Red)));
    }
    frame.render_widget(Paragraph::new(Line::from(spans)), area);
}

/// A bordered block with a colored, bold title.
fn panel_block(title: &str, color: Color) -> Block<'_> {
    Block::bordered()
        .title(Span::styled(
            title.to_string(),
            Style::new().fg(color).add_modifier(Modifier::BOLD),
        ))
        .border_style(Style::new().fg(color))
}

/// Render a list of open items, or a dim placeholder if empty.
fn open_item_lines<'a>(items: &'a [Item], empty: &'a str) -> Vec<Line<'a>> {
    if items.is_empty() {
        return vec![empty_line(empty)];
    }
    items.iter().map(open_line).collect()
}

fn open_line(item: &Item) -> Line<'static> {
    let pad = " ".repeat(item.indent.min(MAX_INDENT));
    let mut spans = vec![Span::raw(pad)];

    if item.help_needed {
        spans.push(Span::styled(
            "⚠ ",
            Style::new().fg(Color::Red).add_modifier(Modifier::BOLD),
        ));
    } else {
        spans.push(Span::styled("• ", Style::new().fg(Color::DarkGray)));
    }

    let id_style = if item.help_needed {
        Style::new().fg(Color::Red).add_modifier(Modifier::BOLD)
    } else {
        Style::new().fg(Color::Cyan).add_modifier(Modifier::BOLD)
    };
    spans.push(Span::styled(format!("{} ", item.id), id_style));
    spans.push(Span::raw(item.text.clone()));
    Line::from(spans)
}

fn done_line(item: &Item) -> Line<'static> {
    Line::from(vec![
        Span::styled("✓ ", Style::new().fg(Color::Green)),
        Span::styled(
            format!("{} ", item.id),
            Style::new().fg(Color::Green).add_modifier(Modifier::DIM),
        ),
        Span::styled(item.text.clone(), Style::new().add_modifier(Modifier::DIM)),
    ])
}

fn empty_line(text: &str) -> Line<'static> {
    Line::from(Span::styled(
        text.to_string(),
        Style::new().fg(Color::DarkGray).add_modifier(Modifier::ITALIC),
    ))
}
