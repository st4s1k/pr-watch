use prw_core::session::Kind;
use prw_types::statedir::StateDir;

use crate::kinds::spec;
use crate::{SkillFolder, Step};

const BUILD: &str = include_str!("frames/build.md");
const PR: &str = include_str!("frames/pr.md");
const JIRA: &str = include_str!("frames/jira.md");
const POSTED: &str = include_str!("frames/posted.md");
const STAGED: &str = include_str!("frames/staged.md");
const FIX: &str = include_str!("frames/fix.md");
const REVIEW: &str = include_str!("frames/review.md");
const OTHERS: &str = include_str!("frames/others.md");
const CONFLICT: &str = include_str!("frames/conflict.md");
const CHECK: &str = include_str!("frames/check.md");

pub struct Frame {
    pub step: Step,
    pub kind: Kind,
}

impl Frame {
    pub const WORDS: [(Step, &'static [&'static str]); 6] = [
        (
            Step::Build,
            &[
                "prw step",
                "prw pr-staged",
                "prw jira comment",
                "prw jira transition",
            ],
        ),
        (Step::Review, &["self-start", "self-end"]),
        (
            Step::Others,
            &["start-pass", "end-pass", "review claim", "review release"],
        ),
        (Step::Fix, &["prw fixes-staged", "prw settled"]),
        (
            Step::Conflict,
            &["prw conflicts-solved", "prw conflicts-call"],
        ),
        (Step::Check, &["prw check-staged", "prw check-call"]),
    ];

    fn parts(&self) -> &'static [&'static str] {
        match (self.kind, self.step) {
            (Kind::Local, _) => &[],
            (Kind::Plan, _) => &[BUILD, JIRA, POSTED],
            (Kind::Build, _) => &[BUILD, PR, JIRA, POSTED, STAGED],
            (_, Step::Build) => &[BUILD, PR, JIRA, POSTED],
            (_, Step::Review) => &[REVIEW],
            (_, Step::Others) => &[OTHERS],
            (_, Step::Fix) => &[STAGED, FIX],
            (_, Step::Conflict) => &[CONFLICT],
            (_, Step::Check) => &[CHECK],
        }
    }

    pub fn text(&self, own: &str) -> String {
        self.parts().join("\n").replace("{own}", own)
    }

    pub fn text_in(&self, state_dir: &StateDir) -> String {
        let own = spec(self.kind)
            .skills
            .first()
            .map(|skill| {
                SkillFolder::of(state_dir, skill)
                    .map_or_else(|| skill.to_string(), |folder| folder.display().to_string())
            })
            .unwrap_or_default();
        self.text(&own)
    }

    pub fn of_kind(kind: Kind) -> Option<Frame> {
        Step::of(kind, false).map(|step| Frame { step, kind })
    }
}

#[cfg(test)]
#[path = "tests/frame.rs"]
mod tests;
