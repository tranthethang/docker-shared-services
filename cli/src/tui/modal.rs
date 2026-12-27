//! Modal boxes: Help, Confirm, and Presets.

use super::app::{App, Modal};
use super::footer::HELP;
use super::presets::{available_services, PRESETS};
use super::text::wrap_all;
use super::widgets::rounded_block;
use ratatui::layout::Rect;
use ratatui::text::Line;
use ratatui::widgets::{Clear, Paragraph};
use ratatui::Frame;

const MIN_WIDTH: usize = 40;
const BORDERS: usize = 2;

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

fn content(modal: &Modal) -> (String, String, &'static str) {
    match modal {
        Modal::Help => ("Help".into(), HELP.into(), "Esc closes"),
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
                "↑/↓ move · Enter marks changes · Esc closes",
            )
        }
    }
}

/// Wrapped body, box width, and the number of body lines that fit on the screen.
fn fit(body: &str, hint: &str, size: (u16, u16)) -> (Vec<Line<'static>>, usize, usize) {
    let lines: Vec<Line> = body.lines().map(|l| Line::raw(l.to_string())).collect();
    let widest = lines.iter().map(Line::width).max().unwrap_or(0);
    let hint_width = Line::raw(hint).width();
    let width = (widest.max(hint_width).max(MIN_WIDTH) + BORDERS + 2).min(usize::from(size.0));
    let wrapped = wrap_all(&lines, width.saturating_sub(BORDERS));
    let room = usize::from(size.1).saturating_sub(BORDERS);
    let page = wrapped.len().min(room);
    (wrapped, width, page)
}

/// First line of the last page. Zero when the whole modal fits.
pub fn max_scroll(modal: &Modal, size: (u16, u16)) -> usize {
    let (_, body, hint) = content(modal);
    let (lines, _, page) = fit(&body, hint, size);
    lines.len() - page
}

/// Render the active modal, scrolled to `app.modal_scroll`.
pub fn render_modal(frame: &mut Frame, app: &App, modal: &Modal) {
    let (title, body, hint) = content(modal);
    let screen = frame.area();
    let (lines, width, page) = fit(&body, hint, (screen.width, screen.height));
    let first = app.modal_scroll.min(lines.len() - page);
    let hint = if page < lines.len() {
        let last = first + page;
        format!(
            "lines {}-{last} of {} · ↑/↓ · {hint}",
            first + 1,
            lines.len()
        )
    } else {
        hint.to_string()
    };
    let area = centered(screen, width as u16, (page + BORDERS) as u16);
    let shown: Vec<Line> = lines.into_iter().skip(first).take(page).collect();
    let block =
        rounded_block(format!(" {title} "), true, &app.theme).title_bottom(format!(" {hint} "));
    frame.render_widget(Clear, area);
    frame.render_widget(Paragraph::new(shown).block(block), area);
}
