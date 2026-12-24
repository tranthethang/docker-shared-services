//! Help text, and the footer with the keys that work for the selected row.

use super::app::{is_wide, App};
use super::tree::TreeRow;
use super::widgets::keycap_line;
use crate::docker::state::ServiceStatus;
use ratatui::text::Line;

pub const HELP: &str = "\
Keyboard controls

  ↑/↓ or j/k   Move the selection
  ←/→          Fold / Unfold the group
  Enter        Fold or Unfold a group, or show Details
  Esc          Back to the list from the full-width view
  l            Logs: follow, or stop following
  u            Start the service
  s / r        Stop / Restart the service
  d            Remove the containers, keep the volumes (asks first)
  o            Open the web UI in the browser
  Space        Mark the service to start or to remove
  a / c        Mark all visible stopped services / Clear all marks
  m            Review and run the marked changes (asks first)
  p            Presets: mark the changes for a stack
  /            Filter by name (Enter or Esc returns to the list)
  Backspace    Delete a character in the filter
  f            Active services only, or all services
  z            Zoom Details or Logs
  R            Refresh (also automatic on Docker events)
  ? / q        Help / Quit";

type Item = (&'static str, String);

fn item(key: &'static str, label: &str) -> Item {
    (key, label.to_string())
}

/// Keys for a service, most important first.
fn service_items(app: &App, row: &ServiceStatus, wide: bool) -> Vec<Item> {
    let mut out = Vec::new();
    let locked = app.locked.contains_key(&row.name);
    let running = row.running_count > 0;
    let following = app.log_target.is_some();
    if !app.busy && !app.logs_hide_selection() {
        if row.state != "running" && !locked {
            out.push(item("u", "Start"));
        }
        // After the app moved the selection, `s` and `r` wait for a movement key.
        if running && !app.must_move {
            out.push(item("s", "Stop"));
            if !locked {
                out.push(item("r", "Restart"));
            }
        }
    }
    if following {
        out.push(item("l", "Stop logs"));
    } else if !row.containers.is_empty() {
        out.push(item("l", "Logs"));
    }
    if following || (!wide && !app.zoom_details) {
        out.push(item("Enter", "Details"));
    }
    if !locked {
        out.push(item("Space", "Mark"));
    }
    let entry = app.catalog.get(&row.name);
    if entry.is_some_and(|e| !e.web_ui.is_empty()) {
        out.push(item("o", "Open"));
    }
    if !app.busy && !row.containers.is_empty() {
        out.push(item("d", "Remove"));
    }
    out
}

/// Keys that work now, most important first. `? Help` and `q Quit` are not in it.
fn context_items(app: &App, wide: bool) -> Vec<Item> {
    let mut out = Vec::new();
    if app.zoom_details {
        out.push(item("Esc", "Back"));
    }
    if app.rows.is_empty() {
        if !app.busy {
            out.push(item("R", "Refresh"));
        }
        return out;
    }
    if app.must_move {
        out.push(item("↑/↓", "Move"));
    }
    let pending = app.pending.len();
    if pending > 0 && !app.busy {
        let noun = if pending == 1 { "change" } else { "changes" };
        out.push(("m", format!("Review {pending} {noun}")));
    }
    match app.selected_tree_row() {
        Some(TreeRow::Service { index }) => {
            out.extend(service_items(app, &app.rows[index], wide));
        }
        // A filter shows every group unfolded, so a fold has no effect.
        Some(TreeRow::Group { collapsed, .. }) if app.filter.trim().is_empty() => {
            out.push(item("Enter", if collapsed { "Unfold" } else { "Fold" }));
        }
        _ => {}
    }
    out.push(item("/", "Filter"));
    out.push(item("f", if app.active_only { "All" } else { "Active" }));
    out.push(item("p", "Presets"));
    out.push(item("a", "Mark all"));
    if pending > 0 {
        out.push(item("c", "Clear"));
    }
    if wide && !app.zoom_details {
        out.push(item("z", "Zoom"));
    }
    if !app.busy {
        out.push(item("R", "Refresh"));
    }
    out
}

/// The footer line. Drops whole items from the least important end until it fits.
pub fn footer_line(app: &App, width: u16) -> Line<'static> {
    if app.filter_mode {
        let items = [
            item("Enter", "Back to the list"),
            item("Backspace", "Delete"),
        ];
        return keycap_line(&items, &app.theme);
    }
    let mut context = context_items(app, is_wide(width));
    loop {
        let mut items = context.clone();
        items.extend([item("?", "Help"), item("q", "Quit")]);
        let line = keycap_line(&items, &app.theme);
        if line.width() <= usize::from(width) || context.pop().is_none() {
            return line;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::app::tests::{key, loaded, select_service};
    use std::collections::BTreeSet;

    fn footer(app: &App, width: u16) -> String {
        footer_line(app, width).to_string()
    }

    fn has(app: &App, items: &[&str]) -> bool {
        items.iter().all(|i| footer(app, 200).contains(i))
    }

    fn lacks(app: &App, items: &[&str]) -> bool {
        items.iter().all(|i| !footer(app, 200).contains(i))
    }

    #[test]
    fn follows_the_selected_row() {
        let mut app = loaded();
        assert!(has(
            &app,
            &["[s] Stop", "[r] Restart", "[l] Logs", "[Space] Mark"]
        ));
        assert!(lacks(&app, &["[u]", "[o]", "[m]", "[c]"]));
        select_service(&mut app, "hindsight");
        assert!(has(&app, &["[u] Start", "[o] Open"]));
        assert!(lacks(&app, &["[s]", "[r]", "[l]", "[d]"]));
        app.on_key(key(' '));
        assert!(has(&app, &["[m] Review 1 change ", "[c] Clear"]));
        select_service(&mut app, "oauth2-proxy");
        assert!(lacks(&app, &["[u]", "[r]", "[Space]"]));
        select_service(&mut app, "postgres");
        app.on_key(key('k'));
        assert!(has(&app, &["[Enter] Fold"]) && lacks(&app, &["[s]", "[Space]"]));
        app.on_key(key('c'));
        assert!(lacks(&app, &["[m]"]));
    }

    #[test]
    fn hides_keys_that_are_blocked_now() {
        let mut app = loaded();
        app.must_move = true;
        assert!(has(&app, &["[↑/↓] Move"]) && lacks(&app, &["[s]", "[r]"]));
        app.must_move = false;
        app.busy = true;
        assert!(lacks(&app, &["[s]", "[r]", "[d]", "[R]"]) && has(&app, &["[l] Logs"]));
        app.on_key(key('/'));
        assert_eq!(
            footer(&app, 80).trim(),
            "[Enter] Back to the list  [Backspace] Delete"
        );
    }

    #[test]
    fn an_empty_list_keeps_back_and_hides_refresh_while_busy() {
        let mut app = loaded();
        app.rows.clear();
        app.zoom_details = true;
        assert!(has(&app, &["[Esc] Back", "[R] Refresh"]));
        app.busy = true;
        assert!(has(&app, &["[Esc] Back"]) && lacks(&app, &["[R]"]));
    }

    #[test]
    fn keeps_whole_items_with_help_and_quit_at_every_width() {
        let mut app = loaded();
        app.on_key(key(' '));
        let full: BTreeSet<String> = items(&footer(&app, 400));
        for width in [40, 80, 100, 120, 160] {
            let text = footer(&app, width);
            assert!(Line::raw(text.clone()).width() <= usize::from(width));
            assert!(text.ends_with("[?] Help  [q] Quit"));
            let extra: Vec<_> = items(&text).difference(&full).cloned().collect();
            // Only `Enter Details` depends on the width.
            assert!(extra.iter().all(|i| i == "[Enter] Details"), "{extra:?}");
        }
    }

    fn items(text: &str) -> BTreeSet<String> {
        text.trim().split("  ").map(String::from).collect()
    }

    #[test]
    fn help_and_footer_name_the_same_keys() {
        let help: BTreeSet<&str> = HELP
            .lines()
            .filter_map(|l| l.strip_prefix("  ")?.split("  ").next())
            .flat_map(|keys| keys.split(" / "))
            .flat_map(|keys| keys.split(" or "))
            .map(|k| if k.trim().is_empty() { "/" } else { k.trim() })
            .collect();
        let mut seen: BTreeSet<&str> = ["?", "q", "Backspace"].into();
        for name in ["postgres", "redis", "hindsight"] {
            for moved in [false, true] {
                let mut app = loaded();
                select_service(&mut app, name);
                app.on_key(key(' '));
                app.must_move = moved;
                seen.extend(context_items(&app, true).iter().map(|i| i.0));
                app.on_key(key('l'));
                seen.extend(context_items(&app, false).iter().map(|i| i.0));
            }
        }
        let missing: Vec<_> = seen.difference(&help).collect();
        assert!(missing.is_empty(), "not in HELP: {missing:?}");
        // These movement keys are in HELP only.
        let extra: Vec<_> = help.difference(&seen).copied().collect();
        assert_eq!(extra, ["j/k", "←/→"]);
    }
}
