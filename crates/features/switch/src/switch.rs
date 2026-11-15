use prw_core::here::Here;
use prw_core::memory::Memory;
use prw_core::statedir::StateDir;
use prw_core::table::Registry;
use prw_core::{clock, log, store};
use prw_install::merge::Merge;
use prw_install::release::Release;
use prw_install::SkillsError;

use crate::agent::Agent;
use crate::carry::Plan;
use crate::claude::Claude;
use crate::{tmux, Error};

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
            || Agent::new(self.state_dir)
                .plist()
                .is_some_and(|plist| plist.is_file())
    }

    /// The release's skills over the installed copies, as an update merges them.
    fn skills(&self, dry: bool) -> Vec<String> {
        if dry {
            return vec!["skills: would be merged with the release's".into()];
        }
        let merged = Release::folder()
            .map_err(SkillsError::from)
            .and_then(|folder| Merge::new(self.state_dir).update(&folder));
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
    pub fn run(&self, dry: bool) -> Result<Vec<String>, Error> {
        let old = self.old_app();
        let mut lines = Vec::new();
        let mut conn = None;
        if !dry {
            conn = Some(store::open(&self.state_dir.db())?);
        }
        let now = clock::now();
        if old {
            lines.push(Agent::new(self.state_dir).retire(dry));
            let step = tmux::end(dry);
            lines.push(step.line);
            if let (Some(conn), Some(state)) = (conn.as_ref(), step.state) {
                Memory::on(conn).set(TMUX, state, now)?;
            }
        }
        lines.extend(self.skills(dry));
        lines.extend(Claude::new(self.state_dir).lines(dry));
        let plan = Plan::read(self.state_dir);
        match conn.as_mut() {
            None => lines.push(format!("carry-over: would copy {}", plan.words())),
            Some(conn) if Memory::on(conn).get(CARRIED)?.is_some() => {
                lines.push("carry-over: done before".into());
            }
            Some(conn) => {
                plan.apply(self.registry, conn, now)?;
                Memory::on(conn).set(CARRIED, &clock::stamp(now), now)?;
                lines.push(format!("carry-over: {}", plan.words()));
            }
        }
        if let Some(conn) = conn.as_ref() {
            // The first run's word stays: a key already kept is not written again.
            for (key, value) in [
                (VERSION, Here::running_version()),
                (TIME, clock::stamp(now)),
            ] {
                if Memory::on(conn).get(key)?.is_none() {
                    Memory::on(conn).set(key, &value, now)?;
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
        let Ok(conn) = store::open(&self.state_dir.db()) else {
            return;
        };
        if Memory::on(&conn).get(TIME).ok().flatten().is_none() {
            drop(conn);
            if let Err(why) = self.run(false) {
                log::action(&format!("switch: not made: {why}"));
            }
            return;
        }
        if !self.old_app() {
            return;
        }
        if Agent::new(self.state_dir)
            .plist()
            .is_some_and(|plist| plist.is_file())
        {
            log::action(&format!(
                "switch: {}",
                Agent::new(self.state_dir).retire(false)
            ));
        }
        if Memory::on(&conn).get(TMUX).ok().flatten().as_deref() == Some("waiting") {
            let step = tmux::end(false);
            log::action(&format!("switch: {}", step.line));
            if let Some(state) = step.state {
                let _ = Memory::on(&conn).set(TMUX, state, clock::now());
            }
        }
    }
}
