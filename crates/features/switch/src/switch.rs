use prw_core::git::Git;
use prw_core::here::Here;
use prw_core::log::{self, OrLog};
use prw_core::programs::Programs;
use prw_install::merge::Merge;
use prw_install::release::Release;
use prw_install::SkillsError;
use prw_store::memory::Memory;
use prw_store::registry::Registry;
use prw_store::store;
use prw_types::clock;
use prw_types::statedir::StateDir;

use crate::agent::Agent;
use crate::carry::Plan;
use crate::claude::Claude;
use crate::tmux::Tmux;
use crate::Error;

pub(crate) const VERSION: &str = "switch-version";
pub(crate) const TIME: &str = "switch-time";
pub(crate) const CARRIED: &str = "switch-carry";
pub(crate) const TMUX: &str = "switch-tmux";

pub struct Switch<'a> {
    state_dir: &'a StateDir,
    registry: &'a Registry,
    agent: Agent<'a>,
    tmux: Tmux<'a>,
    git: Option<&'a dyn Git>,
}

impl<'a> Switch<'a> {
    pub fn new(
        state_dir: &'a StateDir,
        registry: &'a Registry,
        programs: &'a dyn Programs,
        git: Option<&'a dyn Git>,
    ) -> Self {
        Self {
            state_dir,
            registry,
            agent: Agent::new(state_dir, programs),
            tmux: Tmux::new(programs),
            git,
        }
    }

    fn old_app(&self) -> bool {
        self.state_dir.join("actions.log").is_file()
            || self.agent.plist().is_some_and(|plist| plist.is_file())
    }

    fn skills(&self, dry: bool) -> Vec<String> {
        if dry {
            return vec!["skills: would be merged with the release's".into()];
        }
        let merged = Release::folder()
            .map_err(SkillsError::from)
            .and_then(|folder| Merge::new(self.state_dir, self.git).update(&folder));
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

    pub fn run(&self, dry: bool) -> Result<Vec<String>, Error> {
        let plan = Plan::read(self.state_dir)?;
        let old = self.old_app();
        let mut lines = Vec::new();
        let mut conn = None;
        if !dry {
            conn = Some(store::open(&self.state_dir.db())?);
        }
        let now = clock::now();
        if old {
            lines.push(self.agent.retire(dry));
            let step = self.tmux.end(dry);
            lines.push(step.line);
            if let (Some(conn), Some(state)) = (conn.as_ref(), step.state) {
                Memory::on(conn).set(TMUX, state, now)?;
            }
        }
        lines.extend(self.skills(dry));
        lines.extend(Claude::new(self.state_dir).lines(dry));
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
            for (key, value) in [
                (VERSION, Here::running_version(self.git)),
                (TIME, clock::stamp(now)),
            ] {
                if Memory::on(conn).get(key)?.is_none() {
                    Memory::on(conn).set(key, &value, now)?;
                }
            }
        }
        for line in &lines {
            log::action(&format!("switch: {line}"));
        }
        Ok(lines)
    }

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
        if self.agent.plist().is_some_and(|plist| plist.is_file()) {
            log::action(&format!("switch: {}", self.agent.retire(false)));
        }
        if Memory::on(&conn).get(TMUX).ok().flatten().as_deref() == Some("waiting") {
            let step = self.tmux.end(false);
            log::action(&format!("switch: {}", step.line));
            if let Some(state) = step.state {
                Memory::on(&conn)
                    .set(TMUX, state, clock::now())
                    .or_log("tmux memory");
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/switch.rs"]
mod tests;
