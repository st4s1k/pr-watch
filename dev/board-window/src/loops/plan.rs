use super::endwords::EndWords;
use crate::session::{End, Session, Settings};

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

    pub fn run(b: &mut dyn Build) -> Option<End> {
        let size = b.size();
        let mut ask = Ask::default();
        let mut wrong = String::new();
        let mut first = true;
        loop {
            if !b.fresh(first) {
                return None;
            }
            let mut plan = String::new();
            if Self::planned(&size) {
                b.stage("planning");
                let file = b.plan_file();
                let task = b.plan_task(&file, &wrong);
                let made = b.session(&task, "plan", &Ask::default());
                ask.plans.push(Self::name_of(&made.answer));
                if made.stopped || made.cut_off() {
                    return Some(End {
                        result: String::new(),
                        ..made
                    });
                }
                if EndWords(&made.result).already_built() {
                    return Some(made);
                }
                if made.result.starts_with("READY") {
                    plan = b.read(&file).trim().to_string();
                }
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
                end = Self::review_rounds(b, &size, plan, end, &mut ask, retried);
            }
            return Some(end);
        }
    }

    pub fn review_note(finds: &str, sha: &str, n: usize) -> String {
        format!(
            "\n\nRUNNER NOTE, overrides step 1 and the base above: your commit {sha} is built in this folder; check out nothing. A review found these {n} things. Fix each real one, test first. Run your check again. Fold the fix into that ONE commit (git commit --amend). End `READY <full sha> <title> · fixed <M> of {n}`, and name each find you dropped and why. The finds:\n\n{finds}"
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
        size: &str,
        plan: &str,
        mut end: End,
        ask: &mut Ask,
        retry: bool,
    ) -> End {
        let on = b.review_on();
        for _ in 0..2 {
            let sha = end.result.split(' ').nth(1).unwrap_or("").to_string();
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
            let fix = b.session(
                &task,
                "build",
                &Ask {
                    retry,
                    ..ask.clone()
                },
            );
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
