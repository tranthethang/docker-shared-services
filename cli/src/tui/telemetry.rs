//! Header bar: running count, CPU, RAM, and disk.

use super::app::App;
use super::widgets::{format_bytes, gauge_bar, rounded_block, sparkline, threshold_color};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;

/// Order of the items that never give way.
const ALWAYS: u8 = 7;

/// Render the 3-line top Telemetry Bar. Leaves out whole items when `width` is too small.
pub fn telemetry_bar(app: &App, width: u16) -> Paragraph<'static> {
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
    let unhealthy_text = if unhealthy > 0 {
        format!(" · {unhealthy} unhealthy")
    } else {
        String::new()
    };
    let pending = match app.pending_totals() {
        totals if totals.is_empty() => totals,
        totals => format!(" · {totals}"),
    };
    let muted = Style::new().fg(t.text_muted);
    let bold = |color| Style::new().fg(color).add_modifier(Modifier::BOLD);
    let ram_style = Style::new().fg(threshold_color(ram_pct, t));
    // Items in screen order. The number is the order in which they give way: 1 goes first.
    let items = [
        (
            ALWAYS,
            Span::styled(format!(" {running}/{total} up"), bold(t.green)),
        ),
        (6, Span::styled(format!(" · {healthy} ok"), muted)),
        (ALWAYS, Span::styled(unhealthy_text, bold(t.red))),
        (ALWAYS, Span::styled(pending, bold(t.amber))),
        (5, Span::styled(" │ CPU ", muted)),
        (
            5,
            Span::styled(
                format!("{cpu_pct:4.1}%"),
                Style::new().fg(threshold_color(cpu_norm, t)),
            ),
        ),
        (
            2,
            Span::styled(
                format!(" {}", sparkline(&app.cpu_history, 10)),
                Style::new().fg(t.border_focus),
            ),
        ),
        (4, Span::styled(" │ RAM ", muted)),
        (4, Span::styled(ram_label, ram_style)),
        (
            3,
            Span::styled(format!(" {}", gauge_bar(ram_pct, 8)), ram_style),
        ),
        (1, Span::styled(format!(" │ Disk {disk}"), muted)),
    ];
    let room = usize::from(width.saturating_sub(2));
    let line = (0..ALWAYS)
        .map(|dropped| {
            let kept = items.iter().filter(|(order, _)| *order > dropped);
            Line::from(kept.map(|(_, span)| span.clone()).collect::<Vec<_>>())
        })
        .reduce(|best, next| if best.width() <= room { best } else { next })
        .unwrap_or_default();
    Paragraph::new(line).block(rounded_block(title, true, t))
}

#[cfg(test)]
mod tests {
    use super::telemetry_bar;
    use crate::docker::stats::{ContainerStat, DiskUsage, DockerCapacity};
    use crate::tui::app::tests::{key, loaded};
    use crate::tui::app::Msg;
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;
    use ratatui::widgets::Widget;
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

    #[test]
    fn the_header_shows_whole_items_only() {
        let mut app = loaded();
        app.rows[0].health = "unhealthy";
        app.on_key(key(' '));
        app.on_msg(Msg::DiskUsage(DiskUsage {
            total_bytes: 28 << 30,
            ..DiskUsage::default()
        }));
        let header = |width: u16| {
            let mut buffer = Buffer::empty(Rect::new(0, 0, width, 3));
            telemetry_bar(&app, width).render(buffer.area, &mut buffer);
            let row = (1..width - 1).map(|x| buffer[(x, 1)].symbol().to_string());
            row.collect::<String>().trim_end().to_string()
        };
        let base = " 1/4 up · 0 ok · 1 unhealthy · 1 to remove";
        let cpu = format!("{base} │ CPU  0.0%");
        assert_eq!(header(46), base);
        assert_eq!(header(60), cpu);
        assert_eq!(header(80), format!("{cpu} │ RAM 0B ░░░░░░░░"));
        assert_eq!(header(100), format!("{cpu} ▁▁▁▁▁▁▁▁▁▁ │ RAM 0B ░░░░░░░░"));
        for width in [120, 160] {
            assert!(header(width).ends_with("│ Disk 28.0G (0B reclaimable)"));
        }
    }
}
