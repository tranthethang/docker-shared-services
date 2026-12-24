//! Drawing. Reads `App` and never changes it.

use super::app::App;
use super::details::detail_lines;
use super::modal::render_modal;
use super::telemetry::telemetry_bar;
use super::text::{wrap_all, wrap_line, wrap_tail};
use super::theme::Theme;
use super::tree::{services_table, TreeRow};
use super::widgets::{keycap_line, rounded_block};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::{Paragraph, TableState};
use ratatui::Frame;

pub const HELP: &str = "\
Keyboard controls

  ↑/↓ or j/k   Move selection
  ←/→ or Enter Fold / unfold category group
  /            Filter (Enter or Esc returns to the list)
  f            Toggle active services only
  z            Zoom Details / Logs panel
  o            Open Web UI URL in browser
  p            Stack Presets picker
  Enter        Show details and stop following logs
  l            Follow live logs, or stop following
  u / d / s / r Up / Down / Stop / Restart selected service
  R            Refresh status (also automatic on Docker events)
  Space        Toggle the row in the manage selection
  a / c        Select all / clear the manage selection
  m            Apply the manage plan (asks first)
  ? / q        This help / Quit";

/// Render lines that already fit the inner width of `area`.
fn panel(frame: &mut Frame, title: String, lines: Vec<Line<'static>>, area: Rect, theme: &Theme) {
    let block = rounded_block(title, false, theme);
    frame.render_widget(Paragraph::new(lines).block(block), area);
}

/// Width and height inside the borders of `area`.
fn inner(area: Rect) -> (usize, usize) {
    (
        usize::from(area.width.saturating_sub(2)),
        usize::from(area.height.saturating_sub(2)),
    )
}

/// Why the list is empty and what to press. `None` when it has rows.
fn empty_message(app: &App) -> Option<String> {
    let needle = app.filter.trim();
    if !app.tree_rows().is_empty() {
        None
    } else if !app.error.is_empty() {
        Some(format!("{} Press R to retry.", app.error))
    } else if app.rows.is_empty() {
        Some("Loading services…".into())
    } else if needle.is_empty() {
        Some("No service is running. Press f to show all services.".into())
    } else if app.active_only {
        Some(format!(
            "No running service matches \"{needle}\". Press / to edit the filter, or f to show all services."
        ))
    } else {
        Some(format!(
            "No service matches \"{needle}\". Press / to edit the filter."
        ))
    }
}

/// Draw the service list, or the reason why it is empty.
fn render_services(frame: &mut Frame, app: &App, area: Rect) {
    let t = &app.theme;
    let block = rounded_block(" Services ", !app.filter_mode, t);
    if let Some(message) = empty_message(app) {
        let color = if app.error.is_empty() {
            t.text_muted
        } else {
            t.red
        };
        let line = Line::styled(message, Style::new().fg(color));
        let lines = wrap_line(&line, usize::from(block.inner(area).width));
        frame.render_widget(Paragraph::new(lines).block(block), area);
        return;
    }
    let selected = app.selected_tree_row().map(|_| app.selected);
    let mut state = TableState::default().with_selected(selected);
    frame.render_stateful_widget(services_table(app, selected).block(block), area, &mut state);
}

pub fn draw(frame: &mut Frame, app: &App) {
    let t = &app.theme;
    let outer = Layout::vertical([
        Constraint::Length(3),
        Constraint::Length(1),
        Constraint::Min(5),
        Constraint::Length(1),
        Constraint::Length(1),
    ])
    .split(frame.area());
    frame.render_widget(telemetry_bar(app), outer[0]);
    let active_tag = if app.active_only {
        " [active only]"
    } else {
        ""
    };
    let filter = if app.filter_mode {
        format!(" /{}█{active_tag}", app.filter)
    } else if app.filter.is_empty() {
        format!(" / to filter{active_tag}")
    } else {
        format!(" /{}{active_tag}", app.filter)
    };
    frame.render_widget(
        Paragraph::new(filter).style(Style::new().fg(t.text_muted)),
        outer[1],
    );
    let ops_constraint = if app.busy {
        Constraint::Percentage(38)
    } else {
        Constraint::Length(5)
    };
    let side_area = if app.zoom_details {
        outer[2]
    } else {
        let main = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(44), Constraint::Percentage(56)])
            .split(outer[2]);
        render_services(frame, app, main[0]);
        main[1]
    };
    let side = Layout::vertical([Constraint::Min(5), ops_constraint]).split(side_area);
    let title = match (&app.log_target, app.selected_tree_row()) {
        (Some(target), _) => format!(" Logs · {target} "),
        (None, Some(TreeRow::Service { index })) => format!(" Details · {} ", app.rows[index].name),
        (None, Some(TreeRow::Group { category, .. })) => format!(" Details · {category} "),
        (None, None) => " Details ".into(),
    };
    let (width, height) = inner(side[0]);
    let lines = if app.log_target.is_some() {
        wrap_tail(app.logs.iter(), width, height)
    } else {
        wrap_all(&detail_lines(app), width)
    };
    panel(frame, title, lines, side[0], t);
    let (width, height) = inner(side[1]);
    let ops = wrap_tail(app.ops.iter(), width, height);
    panel(frame, " Operations ".into(), ops, side[1], t);
    let busy = if app.busy { " ⏳" } else { "" };
    frame.render_widget(
        Paragraph::new(format!(" {}{busy}", app.status)).style(Style::new().fg(t.text_muted)),
        outer[3],
    );
    let footer = keycap_line(
        &[
            ("q", "Quit"),
            ("?", "Help"),
            ("/", "Filter"),
            ("f", "Active"),
            ("z", "Zoom"),
            ("o", "Open"),
            ("p", "Presets"),
            ("u", "Up"),
            ("d", "Down"),
            ("s", "Stop"),
            ("l", "Logs"),
            ("m", "Manage"),
        ],
        t,
    );
    frame.render_widget(
        Paragraph::new(footer).style(Style::new().bg(t.surface_elevated)),
        outer[4],
    );
    if let Some(m) = &app.modal {
        render_modal(frame, app, m);
    }
}

#[cfg(test)]
#[path = "ui_tests.rs"]
mod tests;
