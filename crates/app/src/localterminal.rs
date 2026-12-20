use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use prw_adapters::session::localpty::{LocalPty, LocalPtySnapshot};
use prw_core::config::Settings;
use prw_core::log::OrLog;
use prw_core::session::{LocalHue, LocalRun, LocalSize};
use prw_types::statedir::StateDir;
use prw_window::sessions::{RunStyle, ScreenHue, ScreenRun, ScreenSize};
use prw_window::terminaldata::{TermCursor, TerminalError, TerminalFolder, TerminalSnapshot};
use prw_window::wake::Wake;

pub(crate) struct LocalTerminal {
    pty: LocalPty,
    state_dir: StateDir,
    wake: Wake,
}

impl LocalTerminal {
    pub fn new(state_dir: StateDir, wake: Wake) -> Self {
        Self {
            pty: LocalPty::new(),
            state_dir,
            wake,
        }
    }

    pub fn spawn(&self, cwd: &Path, size: ScreenSize) -> Result<u64, TerminalError> {
        let wake = self.wake.clone();
        self.pty
            .spawn(
                cwd,
                LocalSize::new(size.cols, size.rows),
                Arc::new(move || wake.now()),
            )
            .map_err(|why| TerminalError(why.to_string()))
    }

    pub fn write(&self, id: u64, bytes: Vec<u8>) {
        self.pty.write(id, bytes).or_log("local terminal write");
    }

    pub fn resize(&self, id: u64, size: ScreenSize) {
        self.pty
            .resize(id, LocalSize::new(size.cols, size.rows))
            .or_log("local terminal resize");
    }

    pub fn clear(&self, id: u64) {
        self.pty.clear(id).or_log("local terminal clear");
    }

    pub fn close(&self, id: u64) {
        self.pty.close(id);
    }

    pub fn close_all(&self) {
        self.pty.close_all();
    }

    pub fn snapshot(&self, id: u64, since_version: Option<u64>) -> Option<TerminalSnapshot> {
        self.pty
            .snapshot_since(id, since_version)
            .map(Self::convert_snapshot)
    }

    pub fn folders(&self) -> Vec<TerminalFolder> {
        let home = home_dir();
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for (repo, number, path) in self.state_dir.pr_worktrees() {
            if path.is_dir() && seen.insert(path.clone()) {
                out.push(TerminalFolder {
                    label: format!("{repo} #{number}"),
                    path,
                    repo: Some(repo.as_str().to_string()),
                    pr: Some(number),
                });
            }
        }
        for repo in Settings::of(&self.state_dir).watched() {
            let expanded = expand_tilde(&repo.folder, home.as_deref());
            if expanded.is_dir() && seen.insert(expanded.clone()) {
                out.push(TerminalFolder {
                    label: repo.name.as_str().to_string(),
                    path: expanded,
                    repo: Some(repo.name.as_str().to_string()),
                    pr: None,
                });
            }
        }
        if let Some(home) = home.filter(|path| path.is_dir()) {
            if seen.insert(home.clone()) {
                out.push(TerminalFolder {
                    label: "Home".to_string(),
                    path: home,
                    repo: None,
                    pr: None,
                });
            }
        }
        out
    }

    fn convert_snapshot(snap: LocalPtySnapshot) -> TerminalSnapshot {
        let rows = snap
            .screen
            .rows
            .into_iter()
            .map(|row| row.into_iter().map(Self::convert_run).collect())
            .collect();
        TerminalSnapshot {
            rows,
            cursor: TermCursor {
                row: snap.screen.cursor.row,
                col: snap.screen.cursor.col,
                visible: snap.screen.cursor.visible,
            },
            size: ScreenSize {
                cols: snap.screen.size.cols,
                rows: snap.screen.size.rows,
            },
            version: snap.screen.version,
            bracketed_paste: snap.screen.bracketed_paste,
            exited: snap.exited,
        }
    }

    fn convert_run(run: LocalRun) -> ScreenRun {
        ScreenRun {
            text: run.text,
            fg: Self::convert_hue(run.fg),
            bg: Self::convert_hue(run.bg),
            bold: run.style.bold(),
            dim: run.style.dim(),
            style: RunStyle {
                italic: run.style.italic(),
                under: run.style.under(),
            },
        }
    }

    fn convert_hue(hue: LocalHue) -> ScreenHue {
        match hue {
            LocalHue::Text => ScreenHue::Text,
            LocalHue::Ground => ScreenHue::Ground,
            LocalHue::Ansi(n) => ScreenHue::Ansi(n),
            LocalHue::Rgb { r, g, b } => ScreenHue::Rgb(r, g, b),
        }
    }
}

fn home_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    let key = "USERPROFILE";
    #[cfg(not(windows))]
    let key = "HOME";
    std::env::var_os(key)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
}

fn expand_tilde(raw: &str, home: Option<&Path>) -> PathBuf {
    if let (Some(rest), Some(home)) = (raw.strip_prefix("~/"), home) {
        return home.join(rest);
    }
    if raw == "~" {
        if let Some(home) = home {
            return home.to_path_buf();
        }
    }
    PathBuf::from(raw)
}

#[cfg(test)]
#[path = "tests/localterminal.rs"]
mod tests;
