//! Render tests for the dashboard.

use super::*;
use crate::tui::app::tests::{code, key, loaded, row, select_service};
use crate::tui::app::{Effect, Modal, Msg, Plan};
use crossterm::event::KeyCode;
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
    app.on_msg(Msg::Capacity(crate::docker::stats::DockerCapacity {
        ncpu: 4,
        mem_total_bytes: 8 * 1024 * 1024 * 1024,
    }));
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
fn logs_and_operations_show_the_end_of_the_newest_line() {
    let mut app = App::new();
    app.log_target = Some("redis".into());
    for i in 0..30 {
        app.on_msg(Msg::Log(format!(
            "log {i} {} logend{i}",
            "word ".repeat(20)
        )));
        app.on_msg(Msg::Ops(format!("op {i} {} opend{i}", "word ".repeat(20))));
    }
    let text = render(&app, 80, 24);
    assert!(text.contains("logend29") && text.contains("opend29"));
}

#[test]
fn a_long_confirm_scrolls_to_the_last_service() {
    let mut app = App::new();
    app.resize(80, 24);
    let names: Vec<String> = (0..40)
        .map(|i| format!("long-service-name-that-wraps-a-lot-{i:02}-of-many"))
        .collect();
    let plan = Plan::Manage {
        up: names.clone(),
        down: vec![],
    };
    let confirm = Modal::Confirm {
        title: "Apply".into(),
        body: names.join(", "),
        plan: plan.clone(),
    };
    app.open(confirm.clone());
    let text = render(&app, 80, 24);
    assert!(text.contains("lines 1-22 of 40") && !text.contains("lot-39-of"));
    (0..99).for_each(|_| drop(app.on_key(key('j'))));
    assert_eq!(app.modal_scroll, 18);
    assert!(render(&app, 80, 24).contains("lot-39-of"));
    app.on_key(key('k'));
    assert_eq!(app.modal_scroll, 17);
    assert_eq!(app.on_key(key('y')), [Effect::Run(plan)]);
    for close in [key('n'), code(KeyCode::Esc)] {
        app.open(confirm.clone());
        assert_eq!(app.modal_scroll, 0);
        app.on_key(key('j'));
        assert!(app.on_key(close).is_empty() && app.modal.is_none());
    }
}

#[test]
fn the_header_counts_only_running_unhealthy_services() {
    let mut app = loaded();
    let mut stopped = row("redis", 0, 1);
    (stopped.state, stopped.health) = ("stopped", "-");
    let mut running = row("postgres", 1, 1);
    running.health = "healthy";
    app.rows = vec![stopped, running];
    assert!(!render(&app, 120, 36).contains("unhealthy"));
    app.rows[1].health = "unhealthy";
    assert!(render(&app, 120, 36).contains("· 1 unhealthy"));
}

#[test]
fn the_list_header_and_modal_show_the_pending_changes() {
    let mut app = loaded();
    assert!(!render(&app, 120, 36).contains("will "));
    for name in ["postgres", "redis"] {
        select_service(&mut app, name);
        app.on_key(key(' '));
    }
    let text = render(&app, 120, 36);
    assert!(text.contains("-●") && text.contains("will remove"));
    assert!(text.contains("+○") && text.contains("will start"));
    assert!(text.contains("—○") && !text.contains('✓'));
    assert!(text.contains("· 1 to start, 1 to remove"));
    app.on_key(key('m'));
    assert!(render(&app, 120, 36).contains("Start 1, remove 1"));
}
