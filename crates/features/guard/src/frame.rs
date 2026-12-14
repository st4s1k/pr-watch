use prw_core::session::Kind;
use prw_types::statedir::StateDir;

use crate::kinds::spec;
use crate::{SkillFolder, StepKind};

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
    pub step: StepKind,
    pub kind: Kind,
}

impl Frame {
    pub const WORDS: [(StepKind, &'static [&'static str]); 6] = [
        (
            StepKind::Build,
            &[
                "ticket-workflow step",
                "ticket-workflow pr-staged",
                "ticket-workflow jira comment",
                "ticket-workflow jira transition",
            ],
        ),
        (StepKind::Review, &["self-start", "self-end"]),
        (
            StepKind::Others,
            &["start-pass", "end-pass", "review claim", "review release"],
        ),
        (
            StepKind::Fix,
            &["ticket-workflow fixes-staged", "ticket-workflow settled"],
        ),
        (
            StepKind::Conflict,
            &[
                "ticket-workflow conflicts-solved",
                "ticket-workflow conflicts-call",
            ],
        ),
        (
            StepKind::Check,
            &["ticket-workflow check-staged", "ticket-workflow check-call"],
        ),
    ];

    fn parts(&self) -> &'static [&'static str] {
        match (self.kind, self.step) {
            (Kind::Local, _) => &[],
            (Kind::Mine, _) => &[JIRA],
            (Kind::Plan, _) => &[BUILD, JIRA, POSTED],
            (Kind::Build, _) => &[BUILD, PR, JIRA, POSTED, STAGED],
            (_, StepKind::Build) => &[BUILD, PR, JIRA, POSTED],
            (_, StepKind::Review) => &[REVIEW],
            (_, StepKind::Others) => &[OTHERS],
            (_, StepKind::Fix) => &[STAGED, FIX],
            (_, StepKind::Conflict) => &[CONFLICT],
            (_, StepKind::Check) => &[CHECK],
        }
    }

    pub fn text(&self, own: &str) -> String {
        self.parts()
            .join("\n")
            .replace("{own}", own)
            .replace("{bin}", self.kind.binary())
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
        StepKind::of(kind, false).map(|step| Frame { step, kind })
    }
}

#[cfg(test)]
#[path = "tests/frame.rs"]
mod tests;
