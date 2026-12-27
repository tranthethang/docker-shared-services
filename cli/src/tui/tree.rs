//! Category-grouped and A-Z sorted service tree for the TUI Services table.

use super::app::App;
use super::cursor::RowId;
use super::manage::Change;
use super::theme::Theme;
use super::widgets::{format_bytes, health_style, state_dot};
use crate::catalog::{Catalog, CATEGORIES};
use crate::docker::state::ServiceStatus;
use ratatui::layout::Constraint;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Row, Table};
use std::collections::BTreeSet;

/// One visible row in the grouped Services table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TreeRow {
    Group {
        category: &'static str,
        running: usize,
        total: usize,
        collapsed: bool,
    },
    Service {
        index: usize,
    },
}

/// Category of a service. A service without a known category belongs to `Other`.
pub fn category_of(catalog: &Catalog, name: &str) -> &'static str {
    let own = catalog.get(name).map(|e| e.category.as_str());
    CATEGORIES
        .iter()
        .copied()
        .find(|&c| own == Some(c))
        .unwrap_or("Other")
}

/// Group `rows` by `catalog::CATEGORIES` (plus `"Other"`), sort A-Z within each group,
/// apply `filter` and `active_only`, and respect `collapsed` (auto-expanding when `filter` is non-empty).
pub fn build_tree(
    rows: &[ServiceStatus],
    catalog: &Catalog,
    collapsed: &BTreeSet<String>,
    filter: &str,
    active_only: bool,
) -> Vec<TreeRow> {
    let needle = filter.trim().to_lowercase();
    let filtering = !needle.is_empty();
    let mut out = Vec::new();

    for &category in CATEGORIES.iter().chain(std::iter::once(&"Other")) {
        let mut group_indices: Vec<usize> = rows
            .iter()
            .enumerate()
            .filter(|(_, r)| category_of(catalog, &r.name) == category)
            .map(|(i, _)| i)
            .collect();

        if group_indices.is_empty() {
            continue;
        }

        let total = group_indices.len();
        let running = group_indices
            .iter()
            .filter(|&&i| rows[i].running_count > 0)
            .count();

        group_indices.retain(|&i| {
            let r = &rows[i];
            let matches_text = !filtering || r.name.to_lowercase().contains(&needle);
            let matches_active = !active_only || r.running_count > 0;
            matches_text && matches_active
        });

        if group_indices.is_empty() {
            continue;
        }

        group_indices.sort_by(|&a, &b| {
            rows[a]
                .name
                .to_lowercase()
                .cmp(&rows[b].name.to_lowercase())
        });

        let is_collapsed = !filtering && collapsed.contains(category);
        out.push(TreeRow::Group {
            category,
            running,
            total,
            collapsed: is_collapsed,
        });

        if !is_collapsed {
            for index in group_indices {
                out.push(TreeRow::Service { index });
            }
        }
    }

    out
}

/// Collapse or expand a category group. When that hides the selected service, select its group.
pub fn fold_category(app: &mut App, category: &'static str, collapse: bool) {
    // A filter auto-expands every group, so folding would have no visible effect until cleared.
    if !app.filter.trim().is_empty() {
        return;
    }
    if collapse {
        app.collapsed.insert(category.to_string());
        if app.selected_id.clone().is_some_and(|id| app.select_id(&id)) {
            return;
        }
        app.select_id(&RowId::Group(category));
    } else {
        app.collapsed.remove(category);
        app.follow_selection();
    }
}

/// Collapse or expand the group containing the currently selected row.
pub fn set_group_collapsed(app: &mut App, collapse: bool) {
    let cat = match app.selected_tree_row() {
        Some(TreeRow::Group { category, .. }) => Some(category),
        Some(TreeRow::Service { index }) => app
            .rows
            .get(index)
            .map(|r| category_of(&app.catalog, &r.name)),
        None => None,
    };
    if let Some(c) = cat {
        fold_category(app, c, collapse);
    }
}

fn group_row(
    t: &Theme,
    category: &str,
    (running, total): (usize, usize),
    arrow: &str,
) -> [Line<'static>; 4] {
    let color = if running > 0 {
        t.border_focus
    } else {
        t.text_muted
    };
    let style = Style::new().fg(color).add_modifier(Modifier::BOLD);
    [
        Line::styled(arrow.to_string(), style),
        Line::styled(category.to_string(), style),
        Line::styled(format!("{running}/{total} up"), style),
        Line::raw(""),
    ]
}

fn service_row(app: &App, r: &ServiceStatus) -> [Line<'static>; 4] {
    let t = &app.theme;
    let locked = app.locked.contains_key(&r.name);
    let (dot, dot_style) = state_dot(r.state, t);
    let green = Style::new().fg(t.green).add_modifier(Modifier::BOLD);
    let red = Style::new().fg(t.red).add_modifier(Modifier::BOLD);
    let (mark, mark_style, health, health_look) = match app.pending.get(&r.name) {
        Some(Change::Start) => ("+", green, "will start", green),
        Some(Change::Remove) => ("-", red, "will remove", red),
        None => {
            let mark = if locked { "—" } else { " " };
            (mark, dot_style, r.health, health_style(r.health, t))
        }
    };
    let name_color = if locked { t.text_muted } else { t.text_primary };
    let (cpu, mem) = app.service_stats(r);
    let usage = if mem > 0 || cpu > 0.0 {
        // One decimal does not fit from 1000% on.
        let decimals = usize::from(cpu < 999.95);
        format!("{:>5} {cpu:>5.decimals$}%", format_bytes(mem))
    } else {
        "—".into()
    };
    let vm_quarter = app.capacity.map_or(0, |c| c.mem_total_bytes / 4);
    let usage_style = if vm_quarter > 0 && mem > vm_quarter {
        Style::new().fg(t.amber).add_modifier(Modifier::BOLD)
    } else {
        Style::new().fg(t.text_muted)
    };
    [
        Line::from(vec![
            Span::styled(mark, mark_style),
            Span::styled(dot, dot_style),
        ]),
        Line::styled(format!("  {}", r.name), Style::new().fg(name_color)),
        Line::styled(health, health_look),
        Line::styled(usage, usage_style).right_aligned(),
    ]
}

/// Build the grouped `Services` table. The first column holds the bar of the selected row.
pub fn services_table(app: &App, selected: Option<usize>) -> Table<'static> {
    let t = &app.theme;
    let rows = app.tree_rows().into_iter().enumerate().map(|(i, entry)| {
        let (cells, base) = match entry {
            TreeRow::Group {
                category,
                running,
                total,
                collapsed,
            } => {
                let arrow = if collapsed { "▸" } else { "▾" };
                let cells = group_row(t, category, (running, total), arrow);
                (cells, Style::new().bg(t.surface_elevated))
            }
            TreeRow::Service { index } => (service_row(app, &app.rows[index]), Style::new()),
        };
        if selected != Some(i) {
            let bar = std::iter::once(Line::raw(" "));
            return Row::new(bar.chain(cells)).style(base);
        }
        let text = Style::new().fg(t.text_primary).add_modifier(Modifier::BOLD);
        let bar = Line::styled("▌", Style::new().fg(t.border_focus));
        let cells = cells.map(|mut line| {
            line.spans.iter_mut().for_each(|s| s.style = text);
            line.style(text)
        });
        Row::new(std::iter::once(bar).chain(cells)).style(Style::new().bg(t.surface_selected))
    });
    let widths = [
        Constraint::Length(1),
        Constraint::Length(2),
        Constraint::Min(21),
        Constraint::Length(11),
        Constraint::Length(12),
    ];
    let header = ["", "", "Service", "Health"].map(Line::raw).into_iter();
    let header = header.chain(std::iter::once(Line::raw("MEM / CPU").right_aligned()));
    Table::new(rows, widths)
        .header(Row::new(header).style(Style::new().fg(t.text_muted).add_modifier(Modifier::BOLD)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::docker::state::ServiceStatus;

    fn svc(name: &str, running: usize) -> ServiceStatus {
        ServiceStatus {
            name: name.into(),
            state: if running > 0 { "running" } else { "absent" },
            health: "none",
            container_count: running,
            running_count: running,
            containers: vec![],
        }
    }

    #[test]
    fn groups_sorts_az_and_auto_expands_on_filter() {
        let cat = crate::catalog::load_catalog();
        let rows = vec![svc("redis", 0), svc("postgres", 1), svc("mariadb", 0)];
        let collapsed = BTreeSet::from(["Database".to_string()]);
        let tree = build_tree(&rows, &cat, &collapsed, "", false);
        assert_eq!(tree.len(), 3); // Database(collapsed), Cache & Queue, redis
        let filtered = build_tree(&rows, &cat, &collapsed, "maria", false);
        assert_eq!(filtered.len(), 2); // Database auto-expanded + mariadb
        let active = build_tree(&rows, &cat, &BTreeSet::new(), "", true);
        assert_eq!(active.len(), 2); // Database + postgres
    }
}
