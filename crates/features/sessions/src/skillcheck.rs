use std::path::Path;

use prw_core::session::Kind;
use prw_types::paths;
use prw_types::statedir::StateDir;

use crate::record::Record;
use crate::tail::Call;

const UNKNOWN: &str = "Unknown skill";

pub fn first_of(kind: Kind) -> Option<&'static str> {
    prw_guard::spec(kind)
        .skills
        .first()
        .copied()
        .filter(|skill| paths::SESSION_ONLY.contains(skill))
}

pub struct Plugin<'a> {
    state_dir: &'a StateDir,
}

impl<'a> Plugin<'a> {
    pub fn of(state_dir: &'a StateDir) -> Self {
        Plugin { state_dir }
    }

    pub fn has(&self, skill: &str) -> bool {
        let file = self
            .state_dir
            .session_skills()
            .join("skills")
            .join(skill)
            .join("SKILL.md");
        named(&file, skill)
    }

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

pub(crate) fn named(file: &Path, skill: &str) -> bool {
    std::fs::read_to_string(file).is_ok_and(|text| {
        text.lines()
            .take_while(|line| *line == "---" || !line.is_empty())
            .any(|line| {
                line.strip_prefix("name:")
                    .is_some_and(|name| name.trim() == skill)
            })
    })
}

pub fn refused_in(calls: &[Call]) -> usize {
    calls
        .iter()
        .filter(|call| call.error && call.result.contains(UNKNOWN))
        .count()
}
