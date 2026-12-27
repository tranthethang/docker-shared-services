//! Pending changes: the services that the user marked to start or to remove.

use super::app::{App, Effect, Modal, Plan};
use crate::docker::state::ServiceStatus;
use crate::docker::{dependency_queue, shutdown_queue, startup_queue};
use std::collections::BTreeSet;

/// One marked change that `m` has not run yet.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Change {
    Start,
    Remove,
}

impl Change {
    /// The service already has the state that this change asks for.
    fn is_done(self, row: &ServiceStatus) -> bool {
        match self {
            Self::Start => row.state == "running",
            Self::Remove => row.containers.is_empty(),
        }
    }
}

/// `2 to start, 1 to remove`. Empty when nothing is pending.
fn totals(start: usize, remove: usize) -> String {
    [(start, "to start"), (remove, "to remove")]
        .iter()
        .filter(|(n, _)| *n > 0)
        .map(|(n, label)| format!("{n} {label}"))
        .collect::<Vec<_>>()
        .join(", ")
}

impl App {
    fn marked(&self, change: Change) -> Vec<String> {
        self.pending
            .iter()
            .filter(|(_, c)| **c == change)
            .map(|(name, _)| name.clone())
            .collect()
    }

    /// Totals of the pending changes for the header. Empty when nothing is pending.
    pub fn pending_totals(&self) -> String {
        totals(
            self.marked(Change::Start).len(),
            self.marked(Change::Remove).len(),
        )
    }

    fn report_pending(&mut self) {
        self.status = if self.pending.is_empty() {
            "No pending changes".into()
        } else {
            format!("{}. Press m to review", self.pending_totals())
        };
    }

    /// Drop the changes that are already true, and those of services that are now locked.
    pub(super) fn drop_done_changes(&mut self) {
        let (rows, locked) = (&self.rows, &self.locked);
        self.pending.retain(|name, change| {
            let done = rows.iter().any(|r| r.name == *name && change.is_done(r));
            !done && !locked.contains_key(name)
        });
    }

    pub(super) fn toggle_mark(&mut self) -> Vec<Effect> {
        let Some(row) = self.selected_row() else {
            return vec![];
        };
        let (name, running) = (row.name.clone(), row.running_count > 0);
        if let Some(reason) = self.locked.get(&name) {
            self.status = format!("{name} is label only: {reason}");
            return vec![];
        }
        if self.pending.remove(&name).is_none() {
            let change = if running {
                Change::Remove
            } else {
                Change::Start
            };
            self.pending.insert(name, change);
        }
        self.report_pending();
        vec![]
    }

    /// Mark every visible service that is not running. Other marks stay.
    pub(super) fn mark_visible(&mut self) -> Vec<Effect> {
        let names: Vec<String> = self
            .visible()
            .iter()
            .filter(|r| r.running_count == 0 && !self.locked.contains_key(&r.name))
            .map(|r| r.name.clone())
            .collect();
        for name in names {
            self.pending.entry(name).or_insert(Change::Start);
        }
        self.report_pending();
        vec![]
    }

    pub(super) fn clear_marks(&mut self) -> Vec<Effect> {
        self.pending.clear();
        self.report_pending();
        vec![]
    }

    /// Mark the changes that lead to `wanted`: start the missing, remove the extra.
    /// A running backend that a wanted service needs is not extra.
    pub(super) fn mark_preset(&mut self, wanted: &BTreeSet<&str>) {
        let needed: BTreeSet<String> = wanted
            .iter()
            .flat_map(|s| dependency_queue(s, None))
            .collect();
        self.pending = self
            .rows
            .iter()
            .filter(|r| !self.locked.contains_key(&r.name))
            .filter_map(|r| {
                let change = match (wanted.contains(r.name.as_str()), r.running_count > 0) {
                    (true, false) => Change::Start,
                    (false, true) if !needed.contains(&r.name) => Change::Remove,
                    _ => return None,
                };
                Some((r.name.clone(), change))
            })
            .collect();
        self.report_pending();
    }

    /// Pending starts in startup order, and pending removals in shutdown order.
    pub fn manage_changes(&self) -> (Vec<String>, Vec<String>) {
        (
            startup_queue(&self.marked(Change::Start)),
            shutdown_queue(&self.marked(Change::Remove)),
        )
    }

    pub(super) fn review_changes(&mut self) -> Vec<Effect> {
        if self.busy {
            self.status = "Busy — wait for the current operation".into();
            return vec![];
        }
        let (up, down) = self.manage_changes();
        let mut title = Vec::new();
        let mut body = String::new();
        if !up.is_empty() {
            title.push(format!("start {}", up.len()));
            body.push_str(&format!("Start:  {}\n", up.join(", ")));
        }
        if !down.is_empty() {
            title.push(format!("remove {}", down.len()));
            body.push_str(&format!("Remove: {}\n\n", down.join(", ")));
            body.push_str("Removal deletes the containers and keeps the volumes.");
        }
        if title.is_empty() {
            self.status = "No changes. Press Space to mark a service".into();
            return vec![];
        }
        let title = title.join(", ");
        self.open(Modal::Confirm {
            title: title[..1].to_uppercase() + &title[1..],
            body,
            plan: Plan::Manage { up, down },
        })
    }
}

#[cfg(test)]
#[path = "manage_tests.rs"]
mod tests;
