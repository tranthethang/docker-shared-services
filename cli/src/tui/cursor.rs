//! Selected row and visible rows of the service list.

use super::app::{App, Effect};
use super::tree::{build_tree, TreeRow};
use crate::docker::state::ServiceStatus;
use std::collections::{BTreeMap, BTreeSet};

/// Identity of a row. It stays the same when the visible rows change.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum RowId {
    Group(&'static str),
    Service(String),
}

impl App {
    /// The selected row, or `None` when it is not visible.
    pub fn selected_tree_row(&self) -> Option<TreeRow> {
        let row = self.tree_rows().get(self.selected).cloned()?;
        (self.selected_id == Some(self.row_id(&row))).then_some(row)
    }

    fn row_id(&self, row: &TreeRow) -> RowId {
        match row {
            TreeRow::Group { category, .. } => RowId::Group(category),
            TreeRow::Service { index } => RowId::Service(self.rows[*index].name.clone()),
        }
    }

    pub fn visible(&self) -> Vec<&ServiceStatus> {
        self.tree_rows()
            .into_iter()
            .filter_map(|row| match row {
                TreeRow::Service { index } => self.rows.get(index),
                TreeRow::Group { .. } => None,
            })
            .collect()
    }

    pub fn selected_row(&self) -> Option<&ServiceStatus> {
        match self.selected_tree_row() {
            Some(TreeRow::Service { index }) => self.rows.get(index),
            _ => None,
        }
    }

    pub(super) fn selected_name(&self) -> Option<String> {
        self.selected_row().map(|r| r.name.clone())
    }

    /// Select the visible row at `index`. An index past the end selects the last row.
    pub(super) fn select_index(&mut self, index: usize) {
        let rows = self.tree_rows();
        let index = index.min(rows.len().saturating_sub(1));
        if let Some(row) = rows.get(index) {
            self.selected = index;
            self.selected_id = Some(self.row_id(row));
        }
    }

    /// Select `id` when it is visible. Returns whether it is.
    pub(super) fn select_id(&mut self, id: &RowId) -> bool {
        let found = self.tree_rows().iter().position(|r| self.row_id(r) == *id);
        if let Some(index) = found {
            self.select_index(index);
        }
        found.is_some()
    }

    /// Move the cursor by one row. This also allows `s` and `r` again.
    pub(super) fn step(&mut self, down: bool) -> Vec<Effect> {
        self.must_move = false;
        let index = match (self.selected_tree_row(), down) {
            (None, _) => 0,
            (Some(_), true) => self.selected + 1,
            (Some(_), false) => self.selected.saturating_sub(1),
        };
        self.select_index(index);
        vec![]
    }

    /// Find the selected row again after the visible rows changed.
    ///
    /// When it is hidden, select the nearest visible service and block `s` and `r`.
    /// When no service is visible, keep the identity, so the row can come back.
    pub(super) fn follow_selection(&mut self) {
        let Some(id) = self.selected_id.clone() else {
            if let Some(index) = self.nearest_service(0) {
                self.select_index(index);
            }
            return;
        };
        if self.select_id(&id) {
            return;
        }
        let all = self.all_rows();
        let from = all.iter().position(|r| self.row_id(r) == id);
        if let Some(index) = self.nearest_service(from.unwrap_or(self.selected)) {
            self.select_index(index);
            self.must_move = true;
            self.status = self.moved_message();
        }
    }

    pub(super) fn moved_message(&self) -> String {
        let name = self.selected_name().unwrap_or_default();
        format!("Selection moved to {name}. Press an arrow key first")
    }

    /// Every row, with no filter and no folded group.
    fn all_rows(&self) -> Vec<TreeRow> {
        build_tree(&self.rows, &self.catalog, &BTreeSet::new(), "", false)
    }

    /// Visible index of the service that is closest to position `from` in the full list.
    fn nearest_service(&self, from: usize) -> Option<usize> {
        let all = self.all_rows();
        let distance = |row: &TreeRow| {
            let at = all.iter().position(|r| r == row).unwrap_or(0);
            at.abs_diff(from)
        };
        self.tree_rows()
            .iter()
            .enumerate()
            .filter(|(_, r)| matches!(r, TreeRow::Service { .. }))
            .min_by_key(|(_, r)| distance(r))
            .map(|(i, _)| i)
    }

    pub(super) fn apply_statuses(
        &mut self,
        result: Result<(Vec<ServiceStatus>, BTreeMap<String, String>), String>,
    ) -> Vec<Effect> {
        self.refreshing = false;
        match result {
            Ok((rows, locked)) => {
                self.error.clear();
                self.rows = rows;
                self.locked = locked;
                if !self.manage_ready || !self.manage_dirty {
                    self.manage = self
                        .rows
                        .iter()
                        .filter(|r| r.running_count > 0 && !self.locked.contains_key(&r.name))
                        .map(|r| r.name.clone())
                        .collect();
                    self.manage_ready = true;
                }
                if !self.busy && self.log_target.is_none() {
                    self.status = format!("Loaded {} services", self.rows.len());
                }
            }
            Err(message) => {
                self.rows.clear();
                self.status = message.clone();
                self.push_ops(message.clone());
                self.error = message;
            }
        }
        self.follow_selection();
        if std::mem::take(&mut self.refresh_again) {
            self.request_refresh()
        } else {
            vec![]
        }
    }
}

#[cfg(test)]
#[path = "cursor_tests.rs"]
mod tests;
