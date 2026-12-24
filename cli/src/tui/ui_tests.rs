//! Render tests for the dashboard.

use super::*;
use crate::tui::app::Modal;
use ratatui::backend::TestBackend;
use ratatui::Terminal;

fn render(app: &App, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|f| draw(f, app)).unwrap();
    terminal
        .backend()
        .buffer()
        .content()
        .iter()
        .map(|c| c.symbol())
        .collect()
}

#[test]
fn draws_the_empty_dashboard_without_a_terminal() {
    for (w, h) in [(120, 36), (100, 24)] {
        let text = render(&App::new(), w, h);
        assert!(
            text.contains("Docker Shared Services")
                && text.contains("Services")
                && text.contains("Operations")
        );
    }
}

#[test]
fn draws_telemetry_presets_and_zoom() {
    let mut app = App::new();
    app.on_msg(crate::tui::app::Msg::Capacity(
        crate::docker::stats::DockerCapacity {
            ncpu: 4,
            mem_total_bytes: 8 * 1024 * 1024 * 1024,
        },
    ));
    app.zoom_details = true;
    let zoomed = render(&app, 120, 36);
    assert!(zoomed.contains("8.0G") && !zoomed.contains("MEM / CPU"));
    app.modal = Some(Modal::Presets { selected: 0 });
    let modal_text = render(&app, 120, 36);
    assert!(modal_text.contains("Stack Presets") && modal_text.contains("Core Infra"));
}

#[test]
fn help_modal_lists_the_keys() {
    let mut app = App::new();
    app.modal = Some(Modal::Help);
    let text = render(&app, 100, 24);
    assert!(text.contains("Keyboard controls") && text.contains("Apply the manage plan"));
}

#[test]
fn tail_keeps_the_newest_lines() {
    let lines: Vec<Line> = (0..10).map(|i| Line::raw(i.to_string())).collect();
    let kept = tail(lines, 5);
    assert_eq!(kept.len(), 3);
    assert_eq!(kept[2].to_string(), "9");
}
