use super::endwords::EndWords;
use super::kept::Kept;
use super::pick::Pick;
use super::planfit::PlanFit;
use super::prompts::On;
use crate::session::cloud::CloudTask;
use crate::session::end::ResumeSid;
use crate::session::{End, Session};
use crate::ship::short;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ask {
    pub plans: Vec<String>,
    pub before: Vec<String>,
    pub cloud: Option<CloudTask>,
    pub resume: Option<ResumeSid>,
    pub fallback_task: String,
    pub multi_part: bool,
}

pub trait Plans {
    fn say(&mut self, line: &str);
    fn read(&mut self, path: &str) -> String;
    fn write(&mut self, path: &str, text: &str);
    fn plan_file(&mut self) -> String;
    fn session(&mut self, task: &str, label: &str, size: &str, ask: &Ask) -> End;
    fn size(&self) -> String;
    fn plan_task(&mut self, file: &str, wrong: &str) -> String;
    fn stage(&mut self, note: &str);
    fn pick(&self) -> Pick;
    fn base(&mut self) -> String;
    fn touched(&mut self, from: &str, to: &str, paths: &[String]) -> Option<Vec<String>>;
}

pub trait Build: Plans {
    fn build_task(&mut self, plan: &str) -> String;
    fn fresh(&mut self, first: bool) -> bool;
    fn review_file(&mut self) -> String;
    fn review_task(&mut self, file: &str, sha: &str) -> String;
    fn review_on(&mut self, size: &str) -> String;
    fn cloud_task(&mut self, plan: &str) -> Option<CloudTask> {
        let _ = plan;
        None
    }
    fn planned(&self, size: &str, multi_part: bool) -> bool {
        PlanBuild::planned(size, multi_part)
    }
    fn reviewed(&self, size: &str, multi_part: bool) -> bool {
        Session::reviewed(size, multi_part)
    }
}

pub struct PlanBuild;

impl PlanBuild {
    pub fn note(plan: &str, end: &str) -> String {
        format!(
            "\n\nPLAN NOTE (the maintainer, 2026-10-15: \"those lower models can be good with a good plan\"): a plan session wrote this plan for your item. Build exactly this plan, test first, and read only what it names. A step that cannot work as written (a file or function that is not there, a test that cannot fail first, a change that breaks another test): end {end}plan wrong: <why, in one line>. The plan:\n\n{plan}"
        )
    }

    pub fn planned(size: &str, multi_part: bool) -> bool {
        matches!(size, "L" | "XL") || (size == "M" && multi_part)
    }

    fn name_of(answer: &str) -> String {
        answer.rsplit('/').next().unwrap_or(answer).to_string()
    }

    pub fn plan_once(b: &mut dyn Plans, wrong: &str) -> Result<String, End> {
        let fit = Self::fit_of(b);
        Self::plan(b, &fit, wrong, &mut Ask::default())
    }

    fn fit_of(b: &mut dyn Plans) -> PlanFit {
        let mut fit = PlanFit::of(&b.pick());
        let beside = PlanFit::beside(&b.plan_file());
        let kept = b.read(&beside);
        let base = b.base();
        let sha = PlanFit::line(&kept, 0);
        let subjects = if sha.is_empty() {
            None
        } else {
            b.touched(&sha, &base, &[])
        };
        fit.after_built(subjects.as_deref().unwrap_or(&[]));
        fit
    }

    fn restore(b: &mut dyn Plans, file: &str, saved: &str) {
        if !saved.is_empty() {
            b.write(file, saved);
        }
    }

    fn plan(b: &mut dyn Plans, fit: &PlanFit, wrong: &str, ask: &mut Ask) -> Result<String, End> {
        b.stage("planning");
        let file = b.plan_file();
        let beside = PlanFit::beside(&file);
        let saved = b.read(&file);
        let old = if fit.n > 1 {
            saved.trim().to_string()
        } else {
            String::new()
        };
        let why = if old.is_empty() {
            b.write(&file, "");
            String::new()
        } else if wrong.is_empty() {
            let (kept, base) = (b.read(&beside), b.base());
            let why = fit.misfit(&old, &kept, &mut |sha, paths| b.touched(sha, &base, paths));
            if why.is_empty() {
                b.say(&format!(
                    "  part {} reuses the plan {}",
                    fit.n,
                    PlanFit::answer(&kept)
                ));
                return Ok(old);
            }
            why
        } else {
            wrong.to_string()
        };
        let note = if why.is_empty() {
            On::parts_note(fit.total)
        } else {
            b.say(&format!("  part {} plans again: {why}", fit.n));
            On::replan_note(&file, fit.n, &why)
        };
        let task = b.plan_task(&file, if fit.n > 1 { "" } else { wrong }) + &note;
        let size = b.size();
        let made = b.session(&task, "plan", &size, &Ask::default());
        let name = Self::name_of(&made.answer);
        ask.plans.push(name.clone());
        if made.stopped || made.cut_off() {
            Self::restore(b, &file, &saved);
            return Err(End {
                result: String::new(),
                ..made
            });
        }
        if EndWords(&made.result).already_built() {
            Self::restore(b, &file, &saved);
            return Err(made);
        }
        let plan = if made.result.starts_with("READY") {
            b.read(&file).trim().to_string()
        } else {
            String::new()
        };
        if plan.is_empty() {
            Self::restore(b, &file, &saved);
        } else {
            let base = b.base();
            b.write(&beside, &PlanFit::kept(&base, &fit.list, &name));
        }
        Ok(plan)
    }

    fn kept(b: &mut dyn Build, fit: &PlanFit) -> Option<Kept> {
        let path = Kept::path(&b.plan_file());
        Kept::of(&b.read(&path), fit.n).filter(|k| b.touched(&k.sha, &k.sha, &[]).is_some())
    }

    fn keep(b: &mut dyn Build, kept: &Kept) {
        let path = Kept::path(&b.plan_file());
        b.write(&path, &kept.line());
    }

    fn settle(b: &mut dyn Build, end: End) -> End {
        if !(end.stopped || end.cut_off()) {
            let path = Kept::path(&b.plan_file());
            b.write(&path, "");
        }
        end
    }

    fn resume(b: &mut dyn Build, fit: &PlanFit, kept: &Kept, ask: &mut Ask) -> End {
        let (left, stage) = if kept.finds == 0 {
            ("its review left".to_string(), "building again")
        } else {
            (
                format!("{} finds left", kept.finds),
                "fixing the review's finds",
            )
        };
        b.say(&format!(
            "  part {} goes on from its built commit {}: {left}",
            fit.n,
            short(&kept.sha)
        ));
        let file = b.plan_file();
        let plan = b.read(&file).trim().to_string();
        let size = b.size();
        let multi_part = fit.total > 1;
        ask.multi_part = multi_part;
        b.stage(stage);
        let task = b.build_task(&plan) + &Self::resume_note(kept);
        Self::keep(b, kept);
        let mut end = b.session(&task, "build", &size, ask);
        if end.result.starts_with("READY") && b.reviewed(&size, multi_part) {
            end = Self::review_rounds(b, fit, (&plan, &size), end, ask, kept.round);
        }
        Self::settle(b, end)
    }

    pub fn run(b: &mut dyn Build) -> Option<End> {
        let size = b.size();
        let fit = Self::fit_of(b);
        let multi_part = fit.total > 1;
        let mut ask = Ask {
            multi_part,
            ..Ask::default()
        };
        let mut wrong = String::new();
        let mut first = true;
        if let Some(kept) = Self::kept(b, &fit) {
            if !b.fresh(true) {
                return None;
            }
            return Some(Self::resume(b, &fit, &kept, &mut ask));
        }
        loop {
            if !b.fresh(first) {
                return None;
            }
            let mut plan = String::new();
            if b.planned(&size, multi_part) {
                plan = match Self::plan(b, &fit, &wrong, &mut ask) {
                    Ok(plan) => plan,
                    Err(end) => return Some(end),
                };
                if plan.is_empty() {
                    b.say("  no plan came: the build goes on without one");
                }
            }
            b.stage("building");
            let task = b.build_task(&plan);
            let asked = Ask {
                cloud: b.cloud_task(&plan),
                ..ask.clone()
            };
            let mut end = b.session(&task, "build", &size, &asked);
            let why = EndWords(&end.result).wrong_plan();
            if !why.is_empty() && !plan.is_empty() && first {
                b.say(&format!(
                    "  the build found the plan wrong ({why}): one more plan"
                ));
                ask.before.push(Self::name_of(&end.answer));
                (wrong, first) = (why, false);
                continue;
            }
            if end.result.starts_with("READY") && b.reviewed(&size, multi_part) {
                let plan = if why.is_empty() { plan.as_str() } else { "" };
                end = Self::review_rounds(b, &fit, (plan, &size), end, &mut ask, 0);
                end = Self::settle(b, end);
            }
            return Some(end);
        }
    }

    pub fn review_note(finds: &str, sha: &str, n: usize) -> String {
        format!(
            "\n\nRUNNER NOTE, overrides step 1 and the base above: your commit {sha} is built in this folder; check out nothing. {}",
            Self::fix_words(finds, n)
        )
    }

    fn fix_words(finds: &str, n: usize) -> String {
        format!(
            "A review found these {n} things. Fix each real one, test first. Run your check again. Fold each fix into the commit of the part it belongs to (`git commit --fixup <its sha>`, then `GIT_SEQUENCE_EDITOR=: git rebase -i --autosquash <the commit before your first part>`); with one commit, `git commit --amend`. End `READY <full sha> <title> · fixed <M> of {n}`, and name each find you dropped and why. The finds:\n\n{finds}"
        )
    }

    fn resume_note(kept: &Kept) -> String {
        let (before, rest) = if kept.finds == 0 {
            (
                "its review ended",
                "Run your check. End `READY <full sha> <title>`.".to_string(),
            )
        } else {
            (
                "its review's finds were fixed",
                Self::fix_words(&kept.text, kept.finds),
            )
        };
        format!(
            "\n\nRUNNER NOTE, overrides step 1: an earlier start of this item built up to commit {sha}, and it stopped before {before}. Do not build its parts again. Run `git cherry-pick $(git merge-base HEAD {sha})..{sha}` in your folder (every commit that start made, one per part); settle a conflict by the item. {rest}",
            sha = kept.sha
        )
    }

    pub fn review_size(size: &str, round: usize) -> String {
        match (round, size) {
            (0, _) => size,
            (_, "XL") => "L",
            (_, "L") => "M",
            _ => size,
        }
        .to_string()
    }

    fn review_rounds(
        b: &mut dyn Build,
        fit: &PlanFit,
        (plan, part_size): (&str, &str),
        mut end: End,
        ask: &mut Ask,
        round: usize,
    ) -> End {
        for k in round..2 {
            let size = Self::review_size(part_size, k);
            let size = size.as_str();
            let on = b.review_on(size);
            let words = on.split_whitespace().take(2).collect::<Vec<_>>().join(" ");
            let sha = end.result.split(' ').nth(1).unwrap_or("").to_string();
            let mut kept = Kept {
                part: fit.n,
                round: k,
                finds: 0,
                sha: sha.clone(),
                text: String::new(),
            };
            Self::keep(b, &kept);
            let file = b.review_file();
            b.stage("reviewing");
            let task = b.review_task(&file, &sha);
            let made = b.session(&task, "review", size, &Ask::default());
            ask.before.push(Self::name_of(&made.answer));
            let finds = EndWords(&made.result).finds();
            let text = if finds.is_some_and(|n| n > 0) {
                b.read(&file).trim().to_string()
            } else {
                String::new()
            };
            let Some(n) = finds.filter(|n| *n == 0 || !text.is_empty()) else {
                let said = if made.result.is_empty() {
                    "cut off"
                } else {
                    made.result.as_str()
                };
                b.say(&format!("review: {size}, {words}, no answer ({said})"));
                return end;
            };
            if n == 0 {
                b.say(&format!("review: {size}, {words}, 0 finds, 0 fixed"));
                return end;
            }
            b.stage("fixing the review's finds");
            let note = Self::review_note(&text, &sha, n);
            let full = b.build_task(plan) + &note;
            let (task, fix_ask) = match end.resume.as_deref() {
                Some(resume) if !resume.sid.is_empty() => (
                    note.trim_start().to_string(),
                    Ask {
                        cloud: None,
                        resume: Some(resume.clone()),
                        fallback_task: full,
                        ..ask.clone()
                    },
                ),
                _ => (
                    full,
                    Ask {
                        cloud: None,
                        resume: None,
                        fallback_task: String::new(),
                        ..ask.clone()
                    },
                ),
            };
            (kept.round, kept.finds, kept.text) = (k + 1, n, text);
            Self::keep(b, &kept);
            let fix = b.session(&task, "build", part_size, &fix_ask);
            let fixed = EndWords(&fix.result)
                .fixed()
                .map_or("fixed not said".to_string(), |m| format!("{m} fixed"));
            b.say(&format!("review: {size}, {words}, {n} finds, {fixed}"));
            end = fix;
            if !end.result.starts_with("READY") {
                return end;
            }
        }
        end
    }
}

#[cfg(test)]
#[path = "tests/reviewsize.rs"]
mod reviewsize;
