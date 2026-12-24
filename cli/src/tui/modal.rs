//! Modal boxes: Help, Confirm, and Presets.

use super::app::Modal;
use super::presets::{available_services, PRESETS};
use super::theme::Theme;
use super::widgets::rounded_block;
use ratatui::layout::Rect;
use ratatui::widgets::{Clear, Paragraph, Wrap};
use ratatui::Frame;

/// Center a modal rectangle inside `area`.
pub fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let (w, h) = (width.min(area.width), height.min(area.height));
    Rect::new(
        area.x + (area.width - w) / 2,
        area.y + (area.height - h) / 2,
        w,
        h,
    )
}

/// Render an active modal (`Help`, `Confirm`, or `Presets`).
pub fn render_modal(frame: &mut Frame, modal: &Modal, help: &str, theme: &Theme) {
    let (title, body, hint) = match modal {
        Modal::Help => ("Help".to_string(), help.to_string(), "Esc closes"),
        Modal::Confirm { title, body, .. } => {
            (title.clone(), body.clone(), "y confirms · n or Esc cancels")
        }
        Modal::Presets { selected } => {
            let body = PRESETS
                .iter()
                .enumerate()
                .map(|(i, p)| {
                    let mark = if i == *selected { "▸" } else { " " };
                    let count = available_services(p).len();
                    format!("{mark} {:<14} ({count} svcs)  {}", p.name, p.summary)
                })
                .collect::<Vec<_>>()
                .join("\n");
            (
                "Stack Presets".into(),
                body,
                "↑/↓ move · Enter applies · Esc closes",
            )
        }
    };
    let lines = body.lines().count() as u16 + 4;
    let width = body
        .lines()
        .map(|l| l.chars().count() as u16)
        .max()
        .unwrap_or(0)
        .max(40)
        + 4;
    let area = centered(frame.area(), width, lines);
    frame.render_widget(Clear, area);
    let block = rounded_block(format!(" {title} "), true, theme).title_bottom(format!(" {hint} "));
    frame.render_widget(
        Paragraph::new(body).wrap(Wrap { trim: false }).block(block),
        area,
    );
}
