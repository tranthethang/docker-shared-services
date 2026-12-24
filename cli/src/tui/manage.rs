//! Manage selection: which services to start and which to remove.

use super::app::{App, Effect, Modal, Plan};
use crate::docker::{shutdown_queue, startup_queue};

impl App {
    pub(super) fn toggle_manage(&mut self) -> Vec<Effect> {
        let Some(name) = self.selected_name() else {
            return vec![];
        };
        if let Some(reason) = self.locked.get(&name) {
            self.status = format!("{name} is label only: {reason}");
            return vec![];
        }
        if !self.manage.remove(&name) {
            self.manage.insert(name);
        }
        self.manage_dirty = true;
        self.status = format!("Manage selection: {} service(s)", self.manage.len());
        vec![]
    }

    pub(super) fn select_all(&mut self) -> Vec<Effect> {
        self.manage = self
            .visible()
            .iter()
            .filter(|r| !self.locked.contains_key(&r.name))
            .map(|r| r.name.clone())
            .collect();
        self.manage_dirty = true;
        vec![]
    }

    pub(super) fn clear_manage(&mut self) -> Vec<Effect> {
        self.manage.clear();
        self.manage_dirty = true;
        vec![]
    }

    /// Start the selected services that are down, and stop the running ones that are not selected.
    pub fn manage_changes(&self) -> (Vec<String>, Vec<String>) {
        let running: Vec<String> = self
            .rows
            .iter()
            .filter(|r| r.running_count > 0 && !self.locked.contains_key(&r.name))
            .map(|r| r.name.clone())
            .collect();
        let up: Vec<String> = self
            .manage
            .iter()
            .filter(|n| !running.contains(n))
            .cloned()
            .collect();
        let down: Vec<String> = running
            .into_iter()
            .filter(|n| !self.manage.contains(n))
            .collect();
        (startup_queue(&up), shutdown_queue(&down))
    }

    pub(super) fn manage_plan(&mut self) -> Vec<Effect> {
        if self.busy {
            self.status = "Busy — wait for the current operation".into();
            return vec![];
        }
        let (up, down) = self.manage_changes();
        if up.is_empty() && down.is_empty() {
            self.status = "No changes needed".into();
            return vec![];
        }
        let mut body = String::new();
        if !up.is_empty() {
            body.push_str(&format!("Will start: {}\n", up.join(", ")));
        }
        if !down.is_empty() {
            body.push_str(&format!("Will stop:  {}\n", down.join(", ")));
        }
        self.open(Modal::Confirm {
            title: "Apply manage plan".into(),
            body,
            plan: Plan::Manage { up, down },
        })
    }
}

#[cfg(test)]
#[path = "manage_tests.rs"]
mod tests;
