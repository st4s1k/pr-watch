use prw_core::here::Here;
use prw_core::statedir::StateDir;
use prw_core::table::Registry;
use prw_core::{clock, log, memory};
use prw_install::{merge, release};

use crate::claude::Claude;
use crate::{agent, carry, tmux};

pub(crate) const VERSION: &str = "switch-version";
pub(crate) const TIME: &str = "switch-time";
pub(crate) const CARRIED: &str = "switch-carry";
/// What became of the old tmux server: `waiting` for a session at work, `ended`.
pub(crate) const TMUX: &str = "switch-tmux";

/// The switch of one state folder: what it takes over from the old app, and what it keeps in the registry's tables.
pub struct Switch<'a> {
    state_dir: &'a StateDir,
    registry: &'a Registry,
}

impl<'a> Switch<'a> {
    pub fn new(state_dir: &'a StateDir, registry: &'a Registry) -> Self {
        Self {
            state_dir,
            registry,
        }
    }

    /// The old app's files where it ran: its watcher's log or its LaunchAgent. Nothing outside the state folder is
    /// touched without one of them (a sandbox or a fresh install has none).
    fn old_app(&self) -> bool {
        self.state_dir.join("actions.log").is_file()
            || agent::plist(self.state_dir).is_some_and(|plist| plist.is_file())
    }

    /// The release's skills over the installed copies, as an update merges them.
    fn skills(&self, dry: bool) -> Vec<String> {
        if dry {
            return vec!["skills: would be merged with the release's".into()];
        }
        let merged = release::folder().and_then(|folder| merge::update(self.state_dir, &folder));
        match merged {
            Ok(done) if done.clashes.is_empty() => vec![format!("skills: {} files taken from the release", done.merged)],
            Ok(done) => done
                .clashes
                .iter()
                .map(|clash| format!("skills: {}/{} was changed by you and by the release: yours is used, the release's waits beside it as .new", clash.skill, clash.file))
                .collect(),
            Err(why) => vec![format!("skills: not merged: {why}")],
        }
    }

    /// The steps of the switch, one line each. `dry` writes and ends nothing. Err is why it could not start.
    pub fn run(&self, dry: bool) -> Result<Vec<String>, String> {
        let old = self.old_app();
        let mut lines = Vec::new();
        let mut conn = None;
        if !dry {
            conn = Some(carry::open(self.state_dir)?);
        }
        let now = clock::now();
        if old {
            lines.push(agent::retire(self.state_dir, dry));
            let step = tmux::end(dry);
            lines.push(step.line);
            if let (Some(conn), Some(state)) = (conn.as_mut(), step.state) {
                memory::set(conn, TMUX, state, now).map_err(|why| why.line)?;
            }
        }
        lines.extend(self.skills(dry));
        lines.extend(Claude::new(self.state_dir).lines(dry));
        let plan = carry::plan(self.state_dir);
        match conn.as_mut() {
            None => lines.push(format!("carry-over: would copy {}", plan.words())),
            Some(conn)
                if memory::get(conn, CARRIED)
                    .map_err(|why| why.line)?
                    .is_some() =>
            {
                lines.push("carry-over: done before".into());
            }
            Some(conn) => {
                plan.apply(self.registry, conn, now)?;
                memory::set(conn, CARRIED, &clock::stamp(now), now).map_err(|why| why.line)?;
                lines.push(format!("carry-over: {}", plan.words()));
            }
        }
        if let Some(conn) = conn.as_mut() {
            // The first run's word stays: a key already kept is not written again.
            for (key, value) in [
                (VERSION, Here::running_version()),
                (TIME, clock::stamp(now)),
            ] {
                if memory::get(conn, key).map_err(|why| why.line)?.is_none() {
                    memory::set(conn, key, &value, now).map_err(|why| why.line)?;
                }
            }
        }
        lines
            .iter()
            .for_each(|line| log::action(&format!("switch: {line}")));
        Ok(lines)
    }

    /// What prw serve does at its start: the whole switch when none was made yet. After it, only what a back-out may
    /// have brought back: the old LaunchAgent (the old release's Install writes it again) and the old tmux server while a
    /// session of it was at work. Never stops the start: what it could not do is in the actions log.
    pub fn on_start(&self) {
        let Ok(mut conn) = carry::open(self.state_dir) else {
            return;
        };
        if memory::get(&conn, TIME).ok().flatten().is_none() {
            drop(conn);
            if let Err(why) = self.run(false) {
                log::action(&format!("switch: not made: {why}"));
            }
            return;
        }
        if !self.old_app() {
            return;
        }
        if agent::plist(self.state_dir).is_some_and(|plist| plist.is_file()) {
            log::action(&format!("switch: {}", agent::retire(self.state_dir, false)));
        }
        if memory::get(&conn, TMUX).ok().flatten().as_deref() == Some("waiting") {
            let step = tmux::end(false);
            log::action(&format!("switch: {}", step.line));
            if let Some(state) = step.state {
                let _ = memory::set(&mut conn, TMUX, state, clock::now());
            }
        }
    }
}
