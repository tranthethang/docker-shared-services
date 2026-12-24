//! Header bar: running count, CPU, RAM, and disk.

use super::app::App;
use super::widgets::{format_bytes, gauge_bar, rounded_block, sparkline, threshold_color};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

/// Render the 3-line top Telemetry Bar.
pub fn telemetry_bar(app: &App) -> Paragraph<'static> {
    let t = &app.theme;
    let running = app.rows.iter().filter(|r| r.running_count > 0).count();
    let total = app.rows.len();
    let healthy = app.rows.iter().filter(|r| r.health == "healthy").count();
    let unhealthy = app.rows.iter().filter(|r| r.health == "unhealthy").count();
    let (cpu_pct, mem_used) = app.total_usage();
    let cpu_norm = app
        .capacity
        .filter(|c| c.ncpu > 0)
        .map(|c| cpu_pct / f64::from(c.ncpu))
        .unwrap_or(cpu_pct);
    let (ram_label, ram_pct) = match app.capacity.filter(|c| c.mem_total_bytes > 0) {
        Some(cap) => (
            format!(
                "{}/{}",
                format_bytes(mem_used),
                format_bytes(cap.mem_total_bytes)
            ),
            (mem_used as f64 / cap.mem_total_bytes as f64) * 100.0,
        ),
        None => (format_bytes(mem_used), 0.0),
    };
    let disk = app
        .disk_usage
        .map(|d| {
            format!(
                "{} ({} reclaimable)",
                format_bytes(d.total_bytes),
                format_bytes(d.reclaimable_bytes)
            )
        })
        .unwrap_or_else(|| "—".into());
    let domain = if app.domain.is_empty() {
        "sandbox.localhost"
    } else {
        &app.domain
    };
    let title = Line::from(vec![
        Span::styled(
            " Docker Shared Services ",
            Style::new().fg(t.border_focus).add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!("· {domain} "), Style::new().fg(t.text_muted)),
    ]);
    let unhealthy_span = if unhealthy > 0 {
        format!(" · {unhealthy} unhealthy")
    } else {
        String::new()
    };
    let pending = match app.pending_totals() {
        totals if totals.is_empty() => totals,
        totals => format!(" · {totals}"),
    };
    let line = Line::from(vec![
        Span::styled(
            format!(" {running}/{total} up"),
            Style::new().fg(t.green).add_modifier(Modifier::BOLD),
        ),
        Span::styled(format!(" · {healthy} ok"), Style::new().fg(t.text_muted)),
        Span::styled(
            unhealthy_span,
            Style::new().fg(t.red).add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            pending,
            Style::new().fg(t.amber).add_modifier(Modifier::BOLD),
        ),
        Span::styled(" │ CPU ", Style::new().fg(t.text_muted)),
        Span::styled(
            format!("{cpu_pct:4.1}% "),
            Style::new().fg(threshold_color(cpu_norm, t)),
        ),
        Span::styled(
            sparkline(&app.cpu_history, 10),
            Style::new().fg(t.border_focus),
        ),
        Span::styled(" │ RAM ", Style::new().fg(t.text_muted)),
        Span::styled(
            format!("{ram_label} "),
            Style::new().fg(threshold_color(ram_pct, t)),
        ),
        Span::styled(
            gauge_bar(ram_pct, 8),
            Style::new().fg(threshold_color(ram_pct, t)),
        ),
        Span::styled(format!(" │ Disk {disk}"), Style::new().fg(t.text_muted)),
    ]);
    Paragraph::new(line).block(rounded_block(title, true, t))
}

#[cfg(test)]
mod tests {
    use crate::docker::stats::{ContainerStat, DiskUsage, DockerCapacity};
    use crate::tui::app::tests::loaded;
    use crate::tui::app::Msg;
    use std::collections::BTreeMap;

    #[test]
    fn telemetry_messages_update_app_state() {
        let mut app = loaded();
        app.on_msg(Msg::Capacity(DockerCapacity {
            ncpu: 4,
            mem_total_bytes: 8_000_000_000,
        }));
        app.on_msg(Msg::DiskUsage(DiskUsage {
            total_bytes: 5_000_000_000,
            ..DiskUsage::default()
        }));
        let stats = BTreeMap::from([(
            "postgres-0".to_string(),
            ContainerStat {
                name: "postgres-0".into(),
                cpu_pct: 12.5,
                mem_used_bytes: 100_000,
                ..ContainerStat::default()
            },
        )]);
        app.on_msg(Msg::Stats(stats));
        assert_eq!(app.capacity.unwrap().ncpu, 4);
        assert_eq!(app.disk_usage.unwrap().total_bytes, 5_000_000_000);
        assert_eq!(app.cpu_history.back().copied(), Some(12.5));
        assert_eq!(app.service_stats(&app.rows[0]), (12.5, 100_000));
    }
}
