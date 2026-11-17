//! The skill a session's first prompt names must load (DECISIONS 2026-11-16): checked in the plugin folder before the
//! launch, and read in the transcript after it, where Claude Code answers "Unknown skill" for a name it does not have.
use std::path::Path;

use prw_core::paths;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;

use crate::record::Record;
use crate::tail::Call;

/// What Claude Code answers to a skill it does not have.
const UNKNOWN: &str = "Unknown skill";

/// The first skill of the kind's table when it is one of the session-only ones: the plugin folder alone gives it.
pub fn first_of(kind: Kind) -> Option<&'static str> {
    prw_guard::spec(kind)
        .skills
        .first()
        .copied()
        .filter(|skill| paths::SESSION_ONLY.contains(skill))
}

/// The plugin folder of the session-only skills, in a state folder.
pub struct Plugin<'a> {
    state_dir: &'a StateDir,
}

impl<'a> Plugin<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Plugin { state_dir }
    }

    /// Whether the plugin folder has `<skill>/SKILL.md` with that `name:`.
    pub fn has(&self, skill: &str) -> bool {
        let file = self
            .state_dir
            .session_skills()
            .join("skills")
            .join(skill)
            .join("SKILL.md");
        named(&file, skill)
    }

    /// One record in Errors: the session's first skill did not load, and what PR Watch did about it.
    pub fn report(&self, session: &Record, name: &str, done: &str) {
        let mut error = prw_errors::Report::new(
            "sessions",
            "error",
            &format!("unknown skill {name}, {done}"),
        );
        error.repo = Some(session.repo().to_string()).filter(|repo| !repo.is_empty());
        error.fix_hint =
            Some("Update PR Watch: the plugin folder `session-skills` must hold the skill.".into());
        error.send(self.state_dir);
    }
}

fn named(file: &Path, skill: &str) -> bool {
    std::fs::read_to_string(file).is_ok_and(|text| {
        text.lines()
            .take_while(|line| *line == "---" || !line.is_empty())
            .any(|line| {
                line.strip_prefix("name:")
                    .is_some_and(|name| name.trim() == skill)
            })
    })
}

/// How many of the calls were answered "Unknown skill".
pub fn refused_in(calls: &[Call]) -> usize {
    calls
        .iter()
        .filter(|call| call.error && call.result.contains(UNKNOWN))
        .count()
}
