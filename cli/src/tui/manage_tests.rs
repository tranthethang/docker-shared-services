//! Tests for the manage selection.

use crate::tui::app::tests::{key, loaded, select_service};
use crate::tui::app::{Effect, Modal, Msg, Plan};

#[test]
fn space_then_m_builds_a_plan_in_startup_order() {
    let mut app = loaded();
    select_service(&mut app, "redis");
    app.on_key(key(' '));
    select_service(&mut app, "hindsight");
    app.on_key(key(' '));
    assert_eq!(app.manage.len(), 3);
    app.on_key(key('m'));
    let Some(Modal::Confirm { plan, .. }) = app.modal.clone() else {
        panic!("expected confirm")
    };
    assert_eq!(
        plan,
        Plan::Manage {
            up: vec!["redis".into(), "hindsight".into()],
            down: vec![]
        }
    );
    assert_eq!(app.on_key(key('y')), [Effect::Run(plan)]);
}

#[test]
fn deselecting_a_running_service_plans_a_stop() {
    let mut app = loaded();
    assert_eq!(app.manage.iter().collect::<Vec<_>>(), ["postgres"]);
    app.on_key(key(' '));
    app.on_key(key('m'));
    let Some(Modal::Confirm { plan, .. }) = app.modal.clone() else {
        panic!("expected confirm")
    };
    assert_eq!(
        plan,
        Plan::Manage {
            up: vec![],
            down: vec!["postgres".into()]
        }
    );
}

#[test]
fn manage_selection_no_changes_select_all_clear_and_refresh() {
    let mut app = loaded();
    assert!(app.on_key(key('m')).is_empty() && app.status == "No changes needed");
    app.on_key(key('a'));
    assert_eq!(app.manage.len(), 3);
    assert!(!app.manage.contains("oauth2-proxy"));
    app.on_key(key('c'));
    assert!(app.manage.is_empty());
    select_service(&mut app, "redis");
    app.on_key(key(' '));
    app.on_start();
    app.on_msg(Msg::Statuses(Ok((app.rows.clone(), app.locked.clone()))));
    assert!(app.manage.contains("redis"));
}
