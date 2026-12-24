//! Lines of the Details panel.

use super::app::App;
use super::tree::{category_of, TreeRow};
use super::widgets::{format_bytes, health_style, state_dot};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

/// Name, running count, and running services of a selected group.
fn group_lines(app: &App, category: &str, running: usize, total: usize) -> Vec<Line<'static>> {
    let t = &app.theme;
    let muted = Style::new().fg(t.text_muted);
    let mut names: Vec<&str> = app
        .rows
        .iter()
        .filter(|r| r.running_count > 0 && category_of(&app.catalog, &r.name) == category)
        .map(|r| r.name.as_str())
        .collect();
    names.sort_by_key(|n| n.to_ascii_lowercase());
    let list = if names.is_empty() {
        Span::styled("none", muted)
    } else {
        Span::styled(names.join(", "), Style::new().fg(t.text_primary))
    };
    vec![
        Line::styled(
            category.to_string(),
            Style::new().fg(t.border_focus).add_modifier(Modifier::BOLD),
        ),
        Line::styled(format!("{running} of {total} services running"), muted),
        Line::from(vec![Span::styled("Running: ", muted), list]),
    ]
}

pub fn detail_lines(app: &App) -> Vec<Line<'static>> {
    let t = &app.theme;
    if let Some(TreeRow::Group {
        category,
        running,
        total,
        ..
    }) = app.selected_tree_row()
    {
        return group_lines(app, category, running, total);
    }
    let Some(row) = app.selected_row() else {
        let msg = if app.error.is_empty() {
            "Select a service or group."
        } else {
            app.error.as_str()
        };
        return vec![Line::styled(msg.to_string(), Style::new().fg(t.text_muted))];
    };
    let mut lines = Vec::new();
    if let Some(entry) = app.catalog.get(&row.name) {
        lines.push(Line::from(vec![
            Span::styled(
                format!("[{}] ", entry.category),
                Style::new().fg(t.border_focus).add_modifier(Modifier::BOLD),
            ),
            Span::styled(entry.description.clone(), Style::new().fg(t.text_primary)),
        ]));
        for url in &entry.web_ui {
            lines.push(Line::from(vec![
                Span::styled("Web UI: ", Style::new().fg(t.text_muted)),
                Span::styled(url.clone(), Style::new().fg(t.green)),
            ]));
        }
    }
    if let Some(reason) = app.locked.get(&row.name) {
        lines.push(Line::styled(
            format!("Label only: {reason}"),
            Style::new().fg(t.amber),
        ));
    }
    lines.push(Line::from(vec![
        Span::styled("State: ", Style::new().fg(t.text_muted)),
        Span::styled(row.state, state_dot(row.state, t).1),
        Span::styled("  Health: ", Style::new().fg(t.text_muted)),
        Span::styled(row.health, health_style(row.health, t)),
        Span::styled(
            format!(
                "  Containers: {}/{}",
                row.running_count, row.container_count
            ),
            Style::new().fg(t.text_muted),
        ),
    ]));
    if row.containers.is_empty() {
        lines.push(Line::styled(
            "(no containers — stack absent)",
            Style::new().fg(t.text_muted),
        ));
    } else {
        lines.push(Line::styled(
            "Container                 CPU    MEM     Image",
            Style::new().fg(t.text_muted).add_modifier(Modifier::BOLD),
        ));
        for c in &row.containers {
            let (cpu, mem) = app
                .stats
                .get(&c.name)
                .map(|s| {
                    (
                        format!("{:4.1}%", s.cpu_pct),
                        format_bytes(s.mem_used_bytes),
                    )
                })
                .unwrap_or_else(|| ("  —  ".into(), "—".into()));
            lines.push(Line::raw(format!(
                "{:<24} {:>5}  {:>6}  {}",
                c.name, cpu, mem, c.image
            )));
        }
    }
    lines
}
