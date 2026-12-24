//! Drawing. Reads `App` and never changes it.

use super::app::App;
use super::details::detail_lines;
use super::modal::render_modal;
use super::telemetry::telemetry_bar;
use super::theme::Theme;
use super::tree::services_table;
use super::widgets::{keycap_line, rounded_block};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::{Paragraph, TableState, Wrap};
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

/// Show the last lines that fit, so the newest output stays visible.
fn tail(lines: Vec<Line<'static>>, height: u16) -> Vec<Line<'static>> {
    let keep = usize::from(height.saturating_sub(2));
    let skip = lines.len().saturating_sub(keep);
    lines.into_iter().skip(skip).collect()
}

fn panel(
    title: String,
    lines: Vec<Line<'static>>,
    area: Rect,
    theme: &Theme,
) -> Paragraph<'static> {
    Paragraph::new(tail(lines, area.height))
        .wrap(Wrap { trim: false })
        .block(rounded_block(title, false, theme))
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
        let mut state = TableState::default().with_selected(Some(app.selected));
        frame.render_stateful_widget(services_table(app), main[0], &mut state);
        main[1]
    };
    let side = Layout::vertical([Constraint::Min(5), ops_constraint]).split(side_area);
    let title = match (&app.log_target, app.selected_row()) {
        (Some(target), _) => format!(" Logs · {target} "),
        (None, Some(r)) => format!(" Details · {} ", r.name),
        (None, None) => " Details ".into(),
    };
    frame.render_widget(panel(title, detail_lines(app), side[0], t), side[0]);
    let ops = app.ops.iter().map(|l| Line::raw(l.clone())).collect();
    frame.render_widget(panel(" Operations ".into(), ops, side[1], t), side[1]);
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
        render_modal(frame, m, HELP, t);
    }
}

#[cfg(test)]
#[path = "ui_tests.rs"]
mod tests;
