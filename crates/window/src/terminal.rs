use crate::prw::Prw;
use crate::sessions::ScreenSize;
use crate::terminaldata::{TermPos, TermRange, TerminalFolder, TerminalSnapshot};
use eframe::egui;
use prw_ui::tabs::TabMark;
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const DEFAULT_SIZE: ScreenSize = ScreenSize { cols: 80, rows: 24 };

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TerminalGo {
    Pick(usize),
    Close(usize),
    Add,
    SpawnIn(PathBuf),
    RefreshFolders,
    Clear,
    Restart(usize),
    Resize { id: u64, size: ScreenSize },
    Write { id: u64, bytes: Vec<u8> },
    Copy(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TermSelection {
    pub start: TermPos,
    pub end: TermPos,
}

impl TermSelection {
    pub fn ordered(self) -> TermRange {
        if self.start <= self.end {
            TermRange {
                from: self.start,
                to: self.end,
            }
        } else {
            TermRange {
                from: self.end,
                to: self.start,
            }
        }
    }

    pub fn extract(self, snapshot: &TerminalSnapshot) -> Option<String> {
        let range = self.ordered();
        if range.from == range.to || snapshot.rows.is_empty() {
            return None;
        }
        let last_row = range.to.row.min(snapshot.rows.len().saturating_sub(1));
        if range.from.row > last_row {
            return None;
        }
        let mut lines = Vec::new();
        for row_idx in range.from.row..=last_row {
            let line: String = snapshot.rows[row_idx]
                .iter()
                .map(|run| run.text.as_str())
                .collect();
            let chars: Vec<char> = line.chars().collect();
            let start = if row_idx == range.from.row {
                range.from.col.min(chars.len())
            } else {
                0
            };
            let end = if row_idx == range.to.row {
                range.to.col.min(chars.len())
            } else {
                chars.len()
            };
            let piece: String = if start < end {
                chars[start..end].iter().collect()
            } else {
                String::new()
            };
            lines.push(piece);
        }
        let joined = lines.join("\n");
        (!joined.is_empty()).then_some(joined)
    }
}

pub struct TerminalTab {
    pub id: u64,
    pub cwd: PathBuf,
    pub size: ScreenSize,
    pub snapshot: Option<TerminalSnapshot>,
    pub selection: Option<TermSelection>,
    pub snap_bottom: bool,
    pub failed: Option<String>,
}

impl TerminalTab {
    pub fn folder_name(&self) -> String {
        if let Some(home) = home_dir() {
            if self.cwd == home {
                return "Home".to_string();
            }
        }
        self.cwd
            .file_name()
            .and_then(|name| name.to_str())
            .filter(|name| !name.is_empty())
            .map_or_else(|| self.cwd.to_string_lossy().into_owned(), str::to_string)
    }

    pub fn mark(&self) -> TabMark {
        if self
            .snapshot
            .as_ref()
            .is_some_and(|snap| snap.exited.is_some())
        {
            TabMark::Ended
        } else {
            TabMark::None
        }
    }
}

#[derive(Default)]
pub struct TerminalState {
    pub tabs: Vec<TerminalTab>,
    pub picked: usize,
    pub folders: Vec<TerminalFolder>,
    pub was_open: bool,
    pub user_closed_all: bool,
    pub error: Option<String>,
    pub focus_next: bool,
}

impl TerminalState {
    pub fn input_id() -> egui::Id {
        egui::Id::unique("prw-local-terminal-input")
    }

    pub fn is_focused(&self, ctx: &egui::Context) -> bool {
        ctx.memory(|memory| memory.has_focus(Self::input_id()))
    }

    pub fn current(&self) -> Option<&TerminalTab> {
        self.tabs.get(self.picked)
    }

    pub fn current_mut(&mut self) -> Option<&mut TerminalTab> {
        self.tabs.get_mut(self.picked)
    }

    pub fn marks(&self) -> Vec<(String, TabMark)> {
        let mut seen: HashMap<String, usize> = HashMap::new();
        self.tabs
            .iter()
            .map(|tab| {
                let base = tab.folder_name();
                let count = seen.entry(base.clone()).or_insert(0);
                *count += 1;
                let title = if *count == 1 {
                    base
                } else {
                    format!("{base} ({count})")
                };
                (title, tab.mark())
            })
            .collect()
    }

    pub fn display_cwd(path: &Path) -> String {
        if let Some(home) = home_dir() {
            if let Ok(rest) = path.strip_prefix(&home) {
                if rest.as_os_str().is_empty() {
                    return "~".to_string();
                }
                return format!("~/{}", rest.display());
            }
        }
        path.display().to_string()
    }

    pub fn folder_for(&self, repo: &str, pr: Option<prw_types::PrNumber>) -> Option<PathBuf> {
        let of_repo =
            |folder: &&TerminalFolder| folder.repo.as_deref() == Some(repo) && folder.path.is_dir();
        pr.and_then(|number| {
            self.folders
                .iter()
                .filter(of_repo)
                .find(|folder| folder.pr == Some(number))
        })
        .or_else(|| {
            self.folders
                .iter()
                .filter(of_repo)
                .find(|folder| folder.pr.is_none())
        })
        .map(|folder| folder.path.clone())
    }

    pub fn refresh_folders(&mut self, prw: &dyn Prw) {
        self.folders = prw.terminal_folders();
    }

    pub fn open_default(&mut self, prw: &dyn Prw, preferred: PathBuf) {
        self.spawn_tab(prw, preferred, DEFAULT_SIZE);
    }

    pub fn spawn_tab(&mut self, prw: &dyn Prw, cwd: PathBuf, size: ScreenSize) {
        match prw.terminal_spawn(cwd.clone(), size) {
            Ok(id) => {
                let snapshot = prw.terminal_snapshot(id, None);
                self.tabs.push(TerminalTab {
                    id,
                    cwd,
                    size,
                    snapshot,
                    selection: None,
                    snap_bottom: true,
                    failed: None,
                });
                self.picked = self.tabs.len() - 1;
                self.focus_next = true;
                self.error = None;
            }
            Err(err) => {
                self.error = Some(err.to_string());
            }
        }
    }

    pub fn poll(&mut self, prw: &dyn Prw) {
        for tab in &mut self.tabs {
            let since = tab.snapshot.as_ref().map(|snap| snap.version);
            if let Some(snapshot) = prw.terminal_snapshot(tab.id, since) {
                tab.snapshot = Some(snapshot);
            }
        }
    }

    pub fn go(&mut self, go: TerminalGo, prw: &dyn Prw, fallback_cwd: PathBuf) -> Option<String> {
        match go {
            TerminalGo::Pick(at) => {
                if at < self.tabs.len() {
                    self.picked = at;
                    self.focus_next = true;
                }
            }
            TerminalGo::Close(at) => self.close_tab(at, prw),
            TerminalGo::Add => {
                self.user_closed_all = false;
                let size = self.current().map_or(DEFAULT_SIZE, |tab| tab.size);
                self.spawn_tab(prw, fallback_cwd, size);
            }
            TerminalGo::SpawnIn(cwd) => {
                self.user_closed_all = false;
                let size = self.current().map_or(DEFAULT_SIZE, |tab| tab.size);
                self.spawn_tab(prw, cwd, size);
            }
            TerminalGo::RefreshFolders => self.refresh_folders(prw),
            TerminalGo::Clear => {
                if let Some(tab) = self.current_mut() {
                    prw.terminal_clear(tab.id);
                    tab.selection = None;
                    tab.snapshot = prw.terminal_snapshot(tab.id, None);
                }
            }
            TerminalGo::Restart(at) => self.restart_tab(at, prw),
            TerminalGo::Resize { id, size } => {
                if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
                    tab.size = size;
                    prw.terminal_resize(id, size);
                    tab.snapshot = prw.terminal_snapshot(id, None);
                }
            }
            TerminalGo::Write { id, bytes } => {
                prw.terminal_write(id, bytes);
                if let Some(tab) = self.tabs.iter_mut().find(|tab| tab.id == id) {
                    tab.snap_bottom = true;
                    tab.selection = None;
                }
            }
            TerminalGo::Copy(text) => return Some(text),
        }
        None
    }

    fn close_tab(&mut self, at: usize, prw: &dyn Prw) {
        if at >= self.tabs.len() {
            return;
        }
        let tab = self.tabs.remove(at);
        prw.terminal_close(tab.id);
        if self.picked > at || self.picked >= self.tabs.len() {
            self.picked = self.picked.saturating_sub(1);
        }
        if self.tabs.is_empty() {
            self.user_closed_all = true;
        }
    }

    fn restart_tab(&mut self, at: usize, prw: &dyn Prw) {
        let Some(tab) = self.tabs.get_mut(at) else {
            return;
        };
        prw.terminal_close(tab.id);
        match prw.terminal_spawn(tab.cwd.clone(), tab.size) {
            Ok(id) => {
                tab.id = id;
                tab.selection = None;
                tab.snap_bottom = true;
                tab.failed = None;
                tab.snapshot = prw.terminal_snapshot(id, None);
                self.focus_next = true;
            }
            Err(err) => {
                tab.failed = Some(err.to_string());
            }
        }
    }
}

fn home_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    let key = "USERPROFILE";
    #[cfg(not(windows))]
    let key = "HOME";
    std::env::var_os(key)
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
}
