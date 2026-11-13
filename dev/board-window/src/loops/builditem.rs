// What the build loop (build.rs) hands on of its world: one item's sessions as plan.rs builds them, and the tests runner's
// recheck (batch.rs).
use super::batch::{batch_note, plan_batch_note, BatchItem, RecheckWorld};
use super::build::BuildWorld;
use super::plan::{plan_note, Ask, Build};
use super::prompts::{build_prompt, fold_note, plan_prompt, review_prompt, shown, On};
use super::tools::Pick;
use crate::queue::text::slug_of;
use crate::session::{reviewed, End};

/// One item of the build loop, as plan.rs builds it: its sessions in the clone, on the base `base`; `batch`: the tests runner's
/// items for one session
pub(super) struct OneItem<'a> {
    pub w: &'a mut dyn BuildWorld,
    pub pick: &'a Pick,
    pub base: &'a str,
    pub batch: &'a [BatchItem],
}

impl OneItem<'_> {
    /// The item as a prompt names it: its title, a blank line, then its own text
    fn spec(&self) -> String {
        if self.pick.text.is_empty() { self.pick.title.clone() } else { format!("{}\n\n{}", self.pick.title, self.pick.text) }
    }
}

impl Build for OneItem<'_> {
    fn say(&mut self, line: &str) {
        self.w.say(line);
    }

    fn read(&mut self, path: &str) -> String {
        self.w.read(path)
    }

    fn plan_file(&mut self) -> String {
        self.w.plan_file(&slug_of(&self.pick.title))
    }

    fn session(&mut self, task: &str, label: &str, ask: &Ask) -> End {
        let size = self.size();
        self.w.session(task, label, &size, ask)
    }

    /// A batch of 2 or more is planned as an M item
    fn size(&self) -> String {
        if self.batch.len() > 1 { "M".to_string() } else { self.pick.size.clone() }
    }

    fn plan_task(&mut self, file: &str, wrong: &str) -> String {
        let (dev, lane) = (self.w.dev(), self.w.lane());
        plan_prompt(&self.w.plan_prompt(), &On { base: self.base, dev: &dev, lane: &lane }, file, wrong, &self.spec()) + &plan_batch_note(self.batch)
    }

    fn build_task(&mut self, plan: &str) -> String {
        let (dev, lane, item) = (self.w.dev(), self.w.lane(), self.pick.title.as_str());
        let part = if lane == "testfix" { String::new() } else { self.w.part_path(item) }; // a test fix is never built in parts
        let (prompt, tests) = (self.w.prompt(), self.w.test_rules(self.base));
        let task = build_prompt(&prompt, &On { base: self.base, dev: &dev, lane: &lane }, &tests, &self.spec(), &part);
        let notes = fold_note(self.w.parts(item)) + &batch_note(self.batch, &self.w.main_head());
        task + &notes + &if plan.is_empty() { String::new() } else { plan_note(plan, "FAILED <your item's title> · ") }
    }

    /// What an earlier session left uncommitted goes on a branch; the folder can always be made clean
    fn fresh(&mut self, first: bool) -> bool {
        if self.w.lane() != "testfix" {
            let item = self.pick.title.clone();
            self.w.drop_part(&item); // once per build round: a review's fix session keeps what the build wrote
        }
        if !first {
            self.w.keep();
        }
        true
    }

    /// A batch is one session over several items, a commit each: the review sees one commit, so it has none
    fn reviewed(&self) -> bool {
        self.batch.len() < 2 && reviewed(&self.size())
    }

    fn review_file(&mut self) -> String {
        self.w.plan_file(&format!("{}-review", slug_of(&self.pick.title)))
    }

    fn review_task(&mut self, file: &str, sha: &str) -> String {
        let (folder, lane) = (shown(&self.w.dev()), self.w.lane());
        review_prompt(&self.w.review_prompt(), &folder, sha, file, &self.spec(), lane == "refactor")
    }

    fn review_on(&mut self) -> String {
        let size = self.size();
        self.w.review_on(&size)
    }

    /// The plan and build sessions say it in queue.log themselves
    fn stage(&mut self, _note: &str) {}
}

/// The build loop's world as a recheck takes it
pub(super) struct Rechecker<'a>(pub &'a mut dyn BuildWorld);

impl RecheckWorld for Rechecker<'_> {
    fn recheck(&mut self, sha: &str, tests: &[String]) -> Option<Vec<String>> {
        self.0.recheck(sha, tests)
    }

    fn drop_item(&mut self, title: &str, why: &str) {
        self.0.drop_item(title, why);
    }

    fn say(&mut self, line: &str) {
        self.0.say(line);
    }

    fn came(&mut self) -> bool {
        self.0.came()
    }
}
