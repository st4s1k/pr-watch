use super::batch::{BatchItem, RecheckWorld};
use super::build::BuildWorld;
use super::pick::Pick;
use super::plan::{Ask, Build, PlanBuild, Plans};
use super::prompts::On;
use crate::queue::text::slug_of;
use crate::reader::parts::Parts;
use crate::reader::settings::RunsWhere;
use crate::session::cloud::CloudTask;
use crate::session::{End, Session};

pub(super) struct OneItem<'a> {
    pub w: &'a mut dyn BuildWorld,
    pub pick: &'a Pick,
    pub base: &'a str,
    pub batch: &'a [BatchItem],
}

impl Plans for OneItem<'_> {
    fn say(&mut self, line: &str) {
        self.w.say(line);
    }

    fn read(&mut self, path: &str) -> String {
        self.w.read(path)
    }

    fn plan_file(&mut self) -> String {
        self.w.plan_path(&slug_of(&self.pick.title))
    }

    fn session(&mut self, task: &str, label: &str, size: &str, ask: &Ask) -> End {
        self.w.session(task, label, size, &self.pick.title, ask)
    }

    fn size(&self) -> String {
        if self.batch.len() > 1 {
            "M".to_string()
        } else {
            self.pick.size.clone()
        }
    }

    fn plan_task(&mut self, file: &str, wrong: &str) -> String {
        let (dev, lane) = (self.w.dev(), self.w.lane());
        On {
            base: self.base,
            dev: &dev,
            lane: &lane,
        }
        .plan_prompt(&self.w.plan_prompt(), file, wrong, &self.pick.spec())
            + &BatchItem::plan_note(self.batch)
    }

    fn stage(&mut self, _note: &str) {}

    fn pick(&self) -> Pick {
        let text = if self.batch.len() > 1 {
            String::new()
        } else {
            self.pick.text.clone()
        };
        Pick {
            text,
            ..self.pick.clone()
        }
    }

    fn base(&mut self) -> String {
        self.base.to_string()
    }

    fn touched(&mut self, from: &str, to: &str, paths: &[String]) -> Option<Vec<String>> {
        self.w.touched(from, to, paths)
    }

    fn write(&mut self, path: &str, text: &str) {
        self.w.write(path, text);
    }
}

impl Build for OneItem<'_> {
    fn build_task(&mut self, plan: &str) -> String {
        let (dev, lane, item) = (self.w.dev(), self.w.lane(), self.pick.title.as_str());
        let part = if lane == "testfix" {
            String::new()
        } else {
            self.w.part_path(item, Parts::hand(&self.pick.text))
        };
        let (prompt, tests) = (self.w.prompt(), self.w.test_rules(self.base));
        let task = On {
            base: self.base,
            dev: &dev,
            lane: &lane,
        }
        .build_prompt(&prompt, &tests, &self.pick.spec(), &part);
        let notes =
            On::fold_note(self.w.parts(item)) + &BatchItem::note(self.batch, &self.w.main_head());
        task + &notes
            + &if plan.is_empty() {
                String::new()
            } else {
                PlanBuild::note(plan, "FAILED <your item's title> · ")
            }
    }

    fn fresh(&mut self, first: bool) -> bool {
        if self.w.lane() != "testfix" {
            let item = self.pick.title.clone();
            let n = Parts::hand(&self.pick.text);
            self.w.drop_part(&item, n);
        }
        if !first {
            self.w.keep();
        }
        true
    }

    fn reviewed(&self, size: &str) -> bool {
        self.batch.len() < 2 && Session::reviewed(size)
    }

    fn review_file(&mut self) -> String {
        self.w
            .plan_file(&format!("{}-review", slug_of(&self.pick.title)))
    }

    fn review_task(&mut self, file: &str, sha: &str) -> String {
        let (folder, lane) = (On::shown(&self.w.dev()), self.w.lane());
        On::review_prompt(
            &self.w.review_prompt(),
            &folder,
            (self.base, sha),
            file,
            &self.pick.spec(),
            lane == "refactor",
        )
    }

    fn review_on(&mut self, size: &str) -> String {
        self.w.review_on(size)
    }

    fn cloud_task(&mut self, plan: &str) -> Option<CloudTask> {
        if self.w.runs_on() != RunsWhere::Cloud {
            return None;
        }
        if let Some(sha) = self.unreachable_commit(plan) {
            let line = format!(
                "  the plan names {sha}, which is not on origin, so this build runs on this machine"
            );
            self.w.say(&line);
            return None;
        }
        let prefix = format!("cloud/{}/{}", self.w.lane(), slug_of(&self.pick.title));
        let branch = format!("{prefix}-{}", self.w.cloud_tries(&prefix) + 1);
        let own = self.w.cloud_prompt();
        Some(CloudTask {
            task: On::cloud_prompt(&own, &self.pick.spec(), plan, &branch),
            branch,
            wait_minutes: self.w.cloud_wait(),
        })
    }
}

impl OneItem<'_> {
    fn unreachable_commit(&mut self, plan: &str) -> Option<String> {
        for sha in Self::commit_words(plan) {
            if !self.w.commit_here(&sha) || self.w.on_origin(&sha) {
                continue;
            }
            let pushed = self
                .w
                .local_branches(&sha)
                .into_iter()
                .filter(|branch| branch != "main")
                .any(|branch| self.w.push_branch(&branch));
            if !pushed {
                return Some(sha);
            }
        }
        None
    }

    fn commit_words(plan: &str) -> Vec<String> {
        let mut words: Vec<String> = plan
            .split(|c: char| !c.is_ascii_alphanumeric())
            .filter(|w| (7..=40).contains(&w.len()) && w.chars().all(|c| c.is_ascii_hexdigit()))
            .map(str::to_string)
            .collect();
        words.dedup();
        words
    }
}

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
