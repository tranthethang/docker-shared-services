//! Selected row and visible rows of the service list.

use super::app::{App, Effect};
use super::tree::TreeRow;
use crate::docker::state::ServiceStatus;
use std::collections::BTreeMap;

impl App {
    pub fn selected_tree_row(&self) -> Option<TreeRow> {
        self.tree_rows().get(self.selected).cloned()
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

    pub(super) fn clamp(&mut self) {
        self.selected = self.selected.min(self.tree_rows().len().saturating_sub(1));
    }

    pub(super) fn apply_statuses(
        &mut self,
        result: Result<(Vec<ServiceStatus>, BTreeMap<String, String>), String>,
    ) -> Vec<Effect> {
        self.refreshing = false;
        let keep = self.selected_name();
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
        if let Some(name) = keep {
            if let Some(i) = self.tree_rows().iter().position(|t| match t {
                TreeRow::Service { index } => self.rows.get(*index).is_some_and(|r| r.name == name),
                TreeRow::Group { .. } => false,
            }) {
                self.selected = i;
            }
        } else if let Some(i) = self
            .tree_rows()
            .iter()
            .position(|t| matches!(t, TreeRow::Service { .. }))
        {
            self.selected = i;
        }
        self.clamp();
        if std::mem::take(&mut self.refresh_again) {
            self.request_refresh()
        } else {
            vec![]
        }
    }
}
