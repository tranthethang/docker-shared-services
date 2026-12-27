//! Tests for the pending changes.

use super::Change;
use crate::docker::state::ServiceStatus;
use crate::tui::app::tests::{code, key, loaded, row, select_service};
use crate::tui::app::{App, Effect, Modal, Msg, Plan};
use crate::tui::presets::{available_services, PRESETS};
use crossterm::event::KeyCode;
use std::collections::BTreeMap;

fn refresh(app: &mut App, rows: Vec<ServiceStatus>) {
    let locked = app.locked.clone();
    app.on_msg(Msg::Statuses(Ok((rows, locked))));
}

fn mark(app: &mut App, name: &str) {
    select_service(app, name);
    app.on_key(key(' '));
}

fn confirm(app: &mut App) -> (String, String, Plan) {
    app.on_key(key('m'));
    match app.modal.clone() {
        Some(Modal::Confirm { title, body, plan }) => (title, body, plan),
        other => panic!("expected confirm, got {other:?}"),
    }
}

fn plan(up: &[&str], down: &[&str]) -> Plan {
    let names = |v: &[&str]| v.iter().map(|s| s.to_string()).collect();
    Plan::Manage {
        up: names(up),
        down: names(down),
    }
}

#[test]
fn an_outside_start_is_not_a_pending_change() {
    let mut app = loaded();
    refresh(&mut app, vec![row("postgres", 1, 1), row("redis", 1, 1)]);
    assert!(app.pending.is_empty());
    assert!(app.on_key(key('m')).is_empty() && app.modal.is_none());
    assert!(app.status.contains("No changes"));
}

#[test]
fn marks_build_a_plan_in_order_with_matching_totals() {
    let mut app = loaded();
    for name in ["hindsight", "redis", "postgres"] {
        mark(&mut app, name);
    }
    assert_eq!(app.pending_totals(), "2 to start, 1 to remove");
    let (title, body, got) = confirm(&mut app);
    assert_eq!(title, "Start 2, remove 1");
    assert!(body.contains("Start:  redis, hindsight\nRemove: postgres"));
    assert!(body.contains("keeps the volumes"));
    assert_eq!(got, plan(&["redis", "hindsight"], &["postgres"]));
    assert_eq!(app.on_key(key('y')), [Effect::Run(got)]);
}

#[test]
fn space_toggles_a_start_or_a_removal() {
    let mut app = loaded();
    mark(&mut app, "redis");
    assert_eq!(app.pending["redis"], Change::Start);
    mark(&mut app, "redis");
    assert!(app.pending.is_empty());
    app.rows[0] = row("postgres", 1, 2);
    app.rows[0].state = "partial";
    mark(&mut app, "postgres");
    assert_eq!(app.pending["postgres"], Change::Remove);
    assert_eq!(confirm(&mut app).0, "Remove 1");
}

#[test]
fn a_marks_visible_rows_only_and_c_clears() {
    let mut app = loaded();
    mark(&mut app, "postgres");
    app.on_key(key('/'));
    "redis".chars().for_each(|c| drop(app.on_key(key(c))));
    app.on_key(code(KeyCode::Enter));
    app.on_key(key('a'));
    assert_eq!(app.pending.len(), 2);
    assert_eq!(app.pending["postgres"], Change::Remove);
    app.on_key(key('c'));
    assert!(app.on_key(key('m')).is_empty() && app.status.contains("No changes"));
    app.on_key(key('a'));
    assert_eq!(confirm(&mut app).2, plan(&["redis"], &[]));
}

#[test]
fn a_preset_marks_its_exact_set() {
    let mut app = loaded();
    let core = available_services(&PRESETS[0]);
    let mut rows: Vec<_> = core.iter().map(|s| row(s, 0, 0)).collect();
    rows[0] = row(core[0], 1, 1);
    rows.push(row("minio", 1, 1));
    rows.push(row("kafka", 0, 0));
    rows.push(row("oauth2-proxy", 1, 1));
    refresh(&mut app, rows);
    mark(&mut app, "kafka");
    app.on_key(key('p'));
    app.on_key(code(KeyCode::Enter));
    assert!(app.modal.is_none() && app.status.contains("Press m to review"));
    let mut want: BTreeMap<String, Change> = core[1..]
        .iter()
        .map(|s| (s.to_string(), Change::Start))
        .collect();
    want.insert("minio".into(), Change::Remove);
    assert_eq!(app.pending, want);
}

#[test]
fn a_preset_keeps_a_running_backend_that_it_needs() {
    let mut app = loaded();
    // AI Dev holds litellm, which needs postgres. Nothing in it needs redis.
    let rows = ["traefik", "postgres", "litellm", "redis"];
    refresh(&mut app, rows.map(|s| row(s, 1, 1)).to_vec());
    app.on_key(key('p'));
    app.on_key(key('j'));
    app.on_key(code(KeyCode::Enter));
    let want = BTreeMap::from([("redis".to_string(), Change::Remove)]);
    assert_eq!(app.pending, want);
}

#[test]
fn a_refresh_drops_done_changes_and_keeps_failed_ones() {
    let mut app = loaded();
    for name in ["redis", "hindsight", "postgres"] {
        mark(&mut app, name);
    }
    app.on_msg(Msg::OpsDone {
        ok: false,
        message: "Completed with errors: hindsight".into(),
    });
    let rows = vec![
        row("postgres", 0, 0),
        row("redis", 1, 1),
        row("hindsight", 0, 1),
    ];
    refresh(&mut app, rows);
    assert_eq!(app.pending.keys().collect::<Vec<_>>(), ["hindsight"]);
    // One operation on another service leaves the mark alone.
    select_service(&mut app, "redis");
    app.on_key(key('s'));
    assert_eq!(app.pending.len(), 1);
}

#[test]
fn a_locked_service_never_gets_a_mark() {
    let mut app = loaded();
    mark(&mut app, "oauth2-proxy");
    app.on_key(key('a'));
    assert!(!app.pending.contains_key("oauth2-proxy") && app.pending.len() == 2);
    app.locked.insert("redis".into(), "reason".into());
    let rows = app.rows.clone();
    refresh(&mut app, rows);
    assert!(!app.pending.contains_key("redis"));
}
