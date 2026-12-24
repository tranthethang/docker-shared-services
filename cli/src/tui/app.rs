//! Dashboard state and key handling. No terminal or Docker calls live here.

use crate::catalog::{self, Catalog};
use crate::docker::state::{ContainerInfo, ServiceStatus};
use crate::docker::stats::{ContainerStat, DiskUsage, DockerCapacity};
use crate::stack::ROOT_ENV_FILE;
use crate::tui::cursor::RowId;
use crate::tui::manage::Change;
use crate::tui::theme::Theme;
use crate::tui::tree::{build_tree, TreeRow};
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::path::Path;
use std::time::{Duration, Instant};

pub const LOG_MAX_LINES: usize = 2000;
const OPS_MAX_LINES: usize = 200;
const CPU_HISTORY_MAX: usize = 16;
/// From this width on, Details is beside the list.
const WIDE_COLUMNS: u16 = 100;
const EVENT_DEBOUNCE: Duration = Duration::from_millis(300);

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum OpKind {
    Up,
    Down,
    Stop,
    Restart,
}

/// Work for the worker thread.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Plan {
    Single(String, OpKind),
    Manage { up: Vec<String>, down: Vec<String> },
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Modal {
    Help,
    Presets {
        selected: usize,
    },
    Confirm {
        title: String,
        body: String,
        plan: Plan,
    },
}

/// What the event loop must do after a key or message.
#[derive(Clone, PartialEq, Debug)]
pub enum Effect {
    Refresh,
    Run(Plan),
    FollowLogs(Vec<ContainerInfo>),
    StopLogs,
    OpenUrl(String),
    Quit,
}

/// Results that worker threads send back.
pub enum Msg {
    Statuses(Result<(Vec<ServiceStatus>, BTreeMap<String, String>), String>),
    Stats(BTreeMap<String, ContainerStat>),
    Capacity(DockerCapacity),
    DiskUsage(DiskUsage),
    Ops(String),
    OpsDone { ok: bool, message: String },
    Log(String),
    DockerEvent,
}

/// Whether the list and Details fit side by side.
pub fn is_wide(width: u16) -> bool {
    width >= WIDE_COLUMNS
}

#[derive(Default)]
pub struct App {
    pub rows: Vec<ServiceStatus>,
    pub locked: BTreeMap<String, String>,
    pub filter: String,
    pub filter_mode: bool,
    /// Index of the selected row. `cursor.rs` derives it from `selected_id`.
    pub selected: usize,
    pub(super) selected_id: Option<RowId>,
    /// The app moved the selection, so `s` and `r` wait for a movement key.
    pub(super) must_move: bool,
    /// Marked changes by service name. `m` runs them.
    pub pending: BTreeMap<String, Change>,
    pub busy: bool,
    pub(super) refreshing: bool,
    pub(super) refresh_again: bool,
    pub(super) event_at: Option<Instant>,
    pub status: String,
    pub ops: VecDeque<String>,
    pub logs: VecDeque<String>,
    pub log_target: Option<String>,
    pub modal: Option<Modal>,
    pub error: String,
    pub catalog: Catalog,
    pub domain: String,
    pub theme: Theme,
    pub stats: BTreeMap<String, ContainerStat>,
    pub capacity: Option<DockerCapacity>,
    pub disk_usage: Option<DiskUsage>,
    pub cpu_history: VecDeque<f64>,
    pub collapsed: BTreeSet<String>,
    pub active_only: bool,
    /// Details or Logs uses the full width. Below 100 columns, this replaces the list.
    pub zoom_details: bool,
    /// Whether the last operation worked, and its message.
    pub last_op: Option<(bool, String)>,
    /// Terminal width and height. The event loop sets it.
    pub size: (u16, u16),
    /// First visible line of a modal that is higher than the screen.
    pub modal_scroll: usize,
}

impl App {
    pub fn new() -> Self {
        Self {
            status: "Ready".into(),
            catalog: catalog::load_catalog(),
            domain: catalog::root_domain(Path::new(ROOT_ENV_FILE)),
            theme: Theme::from_env(),
            size: (80, 24),
            ..Self::default()
        }
    }

    pub fn resize(&mut self, width: u16, height: u16) {
        // Followed logs stay on the screen when the second column disappears.
        if is_wide(self.size.0) && !is_wide(width) && self.log_target.is_some() {
            self.zoom_details = true;
        }
        self.size = (width, height);
        self.scroll_modal(0);
    }

    pub fn tree_rows(&self) -> Vec<TreeRow> {
        build_tree(
            &self.rows,
            &self.catalog,
            &self.collapsed,
            &self.filter,
            self.active_only,
        )
    }

    pub fn service_stats(&self, row: &ServiceStatus) -> (f64, u64) {
        row.containers.iter().fold((0.0, 0), |(cpu, mem), c| {
            self.stats
                .get(&c.name)
                .map_or((cpu, mem), |s| (cpu + s.cpu_pct, mem + s.mem_used_bytes))
        })
    }

    pub fn total_usage(&self) -> (f64, u64) {
        self.stats
            .values()
            .fold((0.0, 0), |(c, m), s| (c + s.cpu_pct, m + s.mem_used_bytes))
    }

    pub(super) fn push_ops(&mut self, line: String) {
        self.ops.push_back(line);
        while self.ops.len() > OPS_MAX_LINES {
            self.ops.pop_front();
        }
    }

    pub(super) fn request_refresh(&mut self) -> Vec<Effect> {
        if self.refreshing {
            self.refresh_again = true;
            return vec![];
        }
        self.refreshing = true;
        self.status = "Refreshing service status…".into();
        vec![Effect::Refresh]
    }

    pub fn on_start(&mut self) -> Vec<Effect> {
        self.request_refresh()
    }

    pub fn on_event(&mut self, now: Instant) {
        self.event_at.get_or_insert(now);
    }

    pub fn tick(&mut self, now: Instant) -> Vec<Effect> {
        match self.event_at {
            Some(at) if now.duration_since(at) >= EVENT_DEBOUNCE => {
                self.event_at = None;
                self.request_refresh()
            }
            _ => vec![],
        }
    }

    pub fn on_msg(&mut self, msg: Msg) -> Vec<Effect> {
        match msg {
            Msg::Statuses(result) => self.apply_statuses(result),
            Msg::Stats(stats) => {
                self.cpu_history
                    .push_back(stats.values().map(|s| s.cpu_pct).sum());
                while self.cpu_history.len() > CPU_HISTORY_MAX {
                    self.cpu_history.pop_front();
                }
                self.stats = stats;
                vec![]
            }
            Msg::Capacity(cap) => {
                self.capacity = Some(cap);
                vec![]
            }
            Msg::DiskUsage(df) => {
                self.disk_usage = Some(df);
                vec![]
            }
            Msg::Ops(line) => {
                self.push_ops(line);
                vec![]
            }
            Msg::OpsDone { ok, message } => {
                self.busy = false;
                self.status = message.clone();
                let result = format!("{} {message}", if ok { "✅" } else { "❌" });
                self.push_ops(result.clone());
                self.last_op = Some((ok, result));
                self.request_refresh()
            }
            Msg::Log(line) => {
                self.logs.push_back(line);
                while self.logs.len() > LOG_MAX_LINES {
                    self.logs.pop_front();
                }
                vec![]
            }
            Msg::DockerEvent => {
                self.on_event(Instant::now());
                vec![]
            }
        }
    }
}

#[cfg(test)]
#[path = "app_tests.rs"]
pub(super) mod tests;
