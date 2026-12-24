//! Tests for the selected row through refresh, filter, and fold.

use super::RowId;
use crate::tui::app::tests::{code, key, loaded, select_service};
use crate::tui::app::{App, Effect, Msg, OpKind, Plan};
use crate::tui::footer::footer_line;
use crossterm::event::KeyCode;

fn refresh(app: &mut App) {
    let (rows, locked) = (app.rows.clone(), app.locked.clone());
    app.on_msg(Msg::Statuses(Ok((rows, locked))));
}

fn filter(app: &mut App, text: &str) {
    app.on_key(key('/'));
    text.chars().for_each(|c| drop(app.on_key(key(c))));
    app.on_key(code(KeyCode::Enter));
}

fn name(app: &App) -> &str {
    &app.selected_row().unwrap().name
}

#[test]
fn a_group_stays_selected_after_a_refresh() {
    let mut app = loaded();
    assert_eq!(name(&app), "postgres");
    app.on_key(key('k'));
    let group = Some(RowId::Group("Database"));
    assert_eq!(app.selected_id, group);
    refresh(&mut app);
    assert_eq!(app.selected_id, group);
    assert!(app.selected_tree_row().is_some() && !app.must_move);
}

#[test]
fn a_matching_filter_keeps_the_service() {
    let mut app = loaded();
    select_service(&mut app, "redis");
    filter(&mut app, "redis");
    assert_eq!(name(&app), "redis");
    app.on_key(key('/'));
    (0..5).for_each(|_| drop(app.on_key(code(KeyCode::Backspace))));
    assert_eq!((name(&app), app.must_move), ("redis", false));
}

#[test]
fn a_moved_selection_blocks_stop_and_restart_until_a_movement_key() {
    let moves = [
        key('j'),
        key('k'),
        code(KeyCode::Down),
        code(KeyCode::Up),
        code(KeyCode::Right),
    ];
    for movement in moves {
        let mut app = loaded();
        app.on_key(key('k'));
        filter(&mut app, "redis");
        assert_eq!(name(&app), "redis");
        for blocked in ['s', 'r'] {
            assert!(app.on_key(key(blocked)).is_empty() && !app.busy);
            assert!(app.status.contains("moved to redis"));
        }
        // The list is Cache & Queue, redis. Down is already at the end.
        app.on_key(movement);
        select_service(&mut app, "redis");
        assert_eq!(
            app.on_key(key('s')),
            [Effect::Run(Plan::Single("redis".into(), OpKind::Stop))]
        );
    }
}

#[test]
fn full_width_logs_of_another_service_block_the_operations() {
    let mut app = loaded();
    app.resize(80, 24);
    app.on_key(key('l'));
    select_service(&mut app, "redis");
    for blocked in ['u', 's', 'r'] {
        assert!(app.on_key(key(blocked)).is_empty() && !app.busy);
        assert!(app.status.contains("hide the selected redis"));
    }
    assert!(!footer_line(&app, 200).to_string().contains("[u]"));
    app.on_key(code(KeyCode::Esc));
    assert_eq!(
        app.on_key(key('s')),
        [Effect::Run(Plan::Single("redis".into(), OpKind::Stop))]
    );
    // The logs of the selected service do not block.
    let mut app = loaded();
    app.resize(80, 24);
    app.on_key(key('l'));
    assert!(!app.on_key(key('s')).is_empty());
}

#[test]
fn the_nearest_service_in_the_full_list_is_selected() {
    let mut app = loaded();
    select_service(&mut app, "oauth2-proxy");
    app.on_key(key('f'));
    assert_eq!((name(&app), app.must_move), ("postgres", true));
    let mut app = loaded();
    select_service(&mut app, "postgres");
    filter(&mut app, "h"); // oauth2-proxy and hindsight match
    let first = name(&app).to_string();
    assert_eq!(app.visible()[0].name, first);
}

#[test]
fn active_only_keeps_a_running_service() {
    let mut app = loaded();
    app.on_key(key('f'));
    assert_eq!((name(&app), app.must_move), ("postgres", false));
}

#[test]
fn the_selection_returns_after_a_failed_refresh() {
    let mut app = loaded();
    select_service(&mut app, "redis");
    let (rows, locked) = (app.rows.clone(), app.locked.clone());
    app.on_msg(Msg::Statuses(Err("Cannot reach Docker".into())));
    app.on_key(key('j'));
    assert!(app.selected_row().is_none() && app.on_key(key('s')).is_empty());
    app.on_msg(Msg::Statuses(Ok((rows, locked))));
    assert_eq!((name(&app), app.must_move), ("redis", false));
}

#[test]
fn a_filter_without_a_match_selects_nothing_and_gives_the_row_back() {
    let mut app = loaded();
    select_service(&mut app, "redis");
    filter(&mut app, "zzz");
    assert!(app.selected_tree_row().is_none());
    app.on_key(key('/'));
    (0..3).for_each(|_| drop(app.on_key(code(KeyCode::Backspace))));
    assert_eq!((name(&app), app.must_move), ("redis", false));
}

#[test]
fn a_fold_selects_the_group_without_a_block() {
    let mut app = loaded();
    select_service(&mut app, "redis");
    app.on_key(code(KeyCode::Left));
    assert_eq!(app.selected_id, Some(RowId::Group("Cache & Queue")));
    assert!(!app.must_move && app.selected_tree_row().is_some());
}

#[test]
fn a_refresh_keeps_the_moved_status_while_blocked() {
    let mut app = loaded();
    app.on_key(key('k'));
    filter(&mut app, "redis");
    assert!(app.must_move && app.status.contains("moved to redis"));
    refresh(&mut app);
    assert!(app.must_move && app.status.contains("moved to redis"));
}

#[test]
fn folding_during_a_filter_does_not_collapse_the_group() {
    let mut app = loaded();
    select_service(&mut app, "redis");
    filter(&mut app, "redis");
    app.on_key(code(KeyCode::Left));
    assert!(app.collapsed.is_empty());
    app.on_key(key('/'));
    (0..5).for_each(|_| drop(app.on_key(code(KeyCode::Backspace))));
    app.on_key(code(KeyCode::Enter));
    assert_eq!((name(&app), app.must_move), ("redis", false));
}
