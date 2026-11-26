use super::endwords::EndWords;
use super::kept::Kept;
use super::pick::Pick;
use super::planfit::PlanFit;
use super::prompts::On;
use crate::session::{End, Session, Settings};
use crate::ship::short;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ask {
    pub retry: bool,
    pub plans: Vec<String>,
    pub before: Vec<String>,
}

pub trait Build {
    fn say(&mut self, line: &str);
    fn read(&mut self, path: &str) -> String;
    fn plan_file(&mut self) -> String;
    fn session(&mut self, task: &str, label: &str, ask: &Ask) -> End;
    fn size(&self) -> String;
    fn plan_task(&mut self, file: &str, wrong: &str) -> String;
    fn build_task(&mut self, plan: &str) -> String;
    fn fresh(&mut self, first: bool) -> bool;
    fn review_file(&mut self) -> String;
    fn review_task(&mut self, file: &str, sha: &str) -> String;
    fn review_on(&mut self) -> String;
    fn reviewed(&self) -> bool {
        Session::reviewed(&self.size())
    }
    fn stage(&mut self, note: &str);
    fn pick(&self) -> Pick;
    fn base(&mut self) -> String;
    fn touched(&mut self, from: &str, to: &str, paths: &[String]) -> Option<Vec<String>>;
    fn write(&mut self, path: &str, text: &str);
}

pub struct PlanBuild;

impl PlanBuild {
    pub fn note(plan: &str, end: &str) -> String {
        format!(
            "\n\nPLAN NOTE (the maintainer, 2026-10-15: \"those lower models can be good with a good plan\"): a plan session wrote this plan for your item. Build exactly this plan, test first, and read only what it names. A step that cannot work as written (a file or function that is not there, a test that cannot fail first, a change that breaks another test): end {end}plan wrong: <why, in one line>. The plan:\n\n{plan}"
        )
    }

    pub fn planned(size: &str) -> bool {
        size != "S"
    }

    fn name_of(answer: &str) -> String {
        answer.rsplit('/').next().unwrap_or(answer).to_string()
    }

    fn plan(b: &mut dyn Build, fit: &PlanFit, wrong: &str, ask: &mut Ask) -> Result<String, End> {
        b.stage("planning");
        let file = b.plan_file();
        let beside = PlanFit::beside(&file);
        let old = if fit.n > 1 {
            b.read(&file).trim().to_string()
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
                return Ok(fit.section(&old));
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
        let made = b.session(&task, "plan", &Ask::default());
        let name = Self::name_of(&made.answer);
        ask.plans.push(name.clone());
        if made.stopped || made.cut_off() {
            return Err(End {
                result: String::new(),
                ..made
            });
        }
        if EndWords(&made.result).already_built() {
            return Err(made);
        }
        let plan = if made.result.starts_with("READY") {
            b.read(&file).trim().to_string()
        } else {
            String::new()
        };
        if !plan.is_empty() {
            let base = b.base();
            b.write(&beside, &PlanFit::kept(&base, &fit.list, &name));
        }
        Ok(fit.section(&plan))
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

    fn resume(b: &mut dyn Build, fit: &PlanFit, kept: Kept, ask: &mut Ask) -> End {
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
        let plan = fit.section(b.read(&file).trim());
        b.stage(stage);
        let task = b.build_task(&plan) + &Self::resume_note(&kept);
        Self::keep(b, &kept);
        let mut end = b.session(&task, "build", ask);
        if end.result.starts_with("READY") && b.reviewed() {
            end = Self::review_rounds(b, fit, &plan, end, ask, false, kept.round);
        }
        Self::settle(b, end)
    }

    pub fn run(b: &mut dyn Build) -> Option<End> {
        let size = b.size();
        let fit = PlanFit::of(&b.pick());
        let mut ask = Ask::default();
        let mut wrong = String::new();
        let mut first = true;
        if let Some(kept) = Self::kept(b, &fit) {
            if !b.fresh(true) {
                return None;
            }
            return Some(Self::resume(b, &fit, kept, &mut ask));
        }
        loop {
            if !b.fresh(first) {
                return None;
            }
            let mut plan = String::new();
            if Self::planned(&size) {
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
            let mut end = b.session(&task, "build", &ask);
            let why = EndWords(&end.result).wrong_plan();
            if !why.is_empty() && !plan.is_empty() && first {
                b.say(&format!(
                    "  the build found the plan wrong ({why}): one more plan"
                ));
                ask.before.push(Self::name_of(&end.answer));
                (wrong, first) = (why, false);
                continue;
            }
            let mut retried = false;
            if EndWords::failed(&end) && !end.model.to_lowercase().contains("opus") {
                retried = true;
                b.say("  the build did not finish: one more, on Opus, high");
                ask.before.push(Self::name_of(&end.answer));
                if !b.fresh(false) {
                    return None;
                }
                b.stage("building again");
                let task = b.build_task(if why.is_empty() { &plan } else { "" });
                end = b.session(
                    &task,
                    "build",
                    &Ask {
                        retry: true,
                        ..ask.clone()
                    },
                );
            }
            if end.result.starts_with("READY") && b.reviewed() {
                let plan = if why.is_empty() { plan.as_str() } else { "" };
                end = Self::review_rounds(b, &fit, plan, end, &mut ask, retried, 0);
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
            "A review found these {n} things. Fix each real one, test first. Run your check again. Fold the fix into that ONE commit (git commit --amend). End `READY <full sha> <title> · fixed <M> of {n}`, and name each find you dropped and why. The finds:\n\n{finds}"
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
            "\n\nRUNNER NOTE, overrides step 1: an earlier start of this part built commit {sha}, and it stopped before {before}. Do not build the part again. Run `git cherry-pick {sha}` in your folder; settle a conflict by the item. {rest}",
            sha = kept.sha
        )
    }

    fn review_words(on: &str, ran: &str) -> String {
        let mut words = on.split_whitespace();
        let (model, effort) = (
            words.next().unwrap_or("default"),
            words.next().unwrap_or("default"),
        );
        if Settings::is_fable(model) && !ran.is_empty() && !Settings::is_fable(ran) {
            "opus high".to_string()
        } else {
            format!("{model} {effort}")
        }
    }

    fn review_rounds(
        b: &mut dyn Build,
        fit: &PlanFit,
        plan: &str,
        mut end: End,
        ask: &mut Ask,
        retry: bool,
        round: usize,
    ) -> End {
        let (size, on) = (b.size(), b.review_on());
        for k in round..2 {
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
            let made = b.session(&task, "review", &Ask::default());
            ask.before.push(Self::name_of(&made.answer));
            let words = Self::review_words(&on, &made.model);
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
            let task = b.build_task(plan) + &Self::review_note(&text, &sha, n);
            (kept.round, kept.finds, kept.text) = (k + 1, n, text);
            let ask = Ask {
                retry,
                ..ask.clone()
            };
            Self::keep(b, &kept);
            let fix = b.session(&task, "build", &ask);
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
