use super::batch::{BatchItem, RecheckWorld};
use super::build::cloud::BuildCloud;
use super::build::git::Git;
use super::build::queue::BuildQueue;
use super::build::sessions::Sessions;
use super::build::ship::BuildShip;
use super::pack::PlanPack;
use super::passworld::PassWorld;
use super::pick::Pick;
use super::plan::{Ask, Build, PlanBuild, Plans};
use super::prompts::On;
use crate::queue::text::slug_of;
use crate::reader::parts::Parts;
use crate::reader::settings::RunsWhere;
use crate::session::cloud::CloudTask;
use crate::session::{End, Session};

pub(super) struct OneItem<'a> {
    pub pass: &'a mut dyn PassWorld,
    pub git: &'a dyn Git,
    pub cloud: &'a dyn BuildCloud,
    pub queue: &'a dyn BuildQueue,
    pub ship: &'a dyn BuildShip,
    pub sessions: &'a dyn Sessions,
    pub pick: &'a Pick,
    pub base: &'a str,
    pub batch: &'a [BatchItem],
}

impl Plans for OneItem<'_> {
    fn say(&mut self, line: &str) {
        self.pass.say(line);
    }

    fn read(&mut self, path: &str) -> String {
        self.git.read(path)
    }

    fn plan_file(&mut self) -> String {
        self.sessions.plan_path(&slug_of(&self.pick.title))
    }

    fn session(&mut self, task: &str, label: &str, size: &str, ask: &Ask) -> End {
        self.sessions
            .session(task, label, size, &self.pick.title, ask)
    }

    fn size(&self) -> String {
        if self.batch.len() > 1 {
            "M".to_string()
        } else {
            self.pick.size.clone()
        }
    }

    fn plan_task(&mut self, file: &str, wrong: &str) -> String {
        let (dev, lane) = (self.git.dev(), self.queue.lane());
        On {
            base: self.base,
            dev: &dev,
            lane: &lane,
        }
        .plan_prompt(&self.sessions.plan_prompt(), file, wrong, &self.pick.spec())
            + &BatchItem::plan_note(self.batch)
    }

    fn stage(&mut self, note: &str) {
        self.pass.standing_stage(
            crate::standing::Stage::from_plan_note(note),
            &self.pick.title,
        );
    }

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
        self.git.touched(from, to, paths)
    }

    fn write(&mut self, path: &str, text: &str) {
        self.git.write(path, text);
    }
}

impl Build for OneItem<'_> {
    fn build_task(&mut self, plan: &str) -> String {
        let (dev, lane, item) = (self.git.dev(), self.queue.lane(), self.pick.title.as_str());
        let part = if lane == "testfix" {
            String::new()
        } else {
            self.queue.part_path(item, Parts::hand(&self.pick.text))
        };
        let (prompt, tests) = (self.sessions.prompt(), self.ship.test_rules(self.base));
        let task = On {
            base: self.base,
            dev: &dev,
            lane: &lane,
        }
        .build_prompt(&prompt, &tests, &self.pick.spec(), &part);
        let notes = On::fold_note(self.queue.parts(item))
            + &BatchItem::note(self.batch, &self.git.main_head());
        task + &notes
            + &if plan.is_empty() {
                String::new()
            } else {
                let packed =
                    PlanPack::pack(plan, &mut |rel| self.git.read(&format!("{dev}/{rel}")));
                PlanBuild::note(plan, "FAILED <your item's title> · ") + &packed
            }
    }

    fn fresh(&mut self, first: bool) -> bool {
        if self.queue.lane() != "testfix" {
            let item = self.pick.title.clone();
            let n = Parts::hand(&self.pick.text);
            self.queue.drop_part(&item, n);
        }
        if !first {
            self.git.keep();
        }
        true
    }

    fn planned(&self, size: &str, multi_part: bool) -> bool {
        self.batch.len() > 1 || PlanBuild::planned(size, multi_part)
    }

    fn reviewed(&self, size: &str, multi_part: bool) -> bool {
        self.batch.len() < 2 && Session::reviewed(size, multi_part)
    }

    fn review_file(&mut self) -> String {
        self.sessions
            .plan_file(&format!("{}-review", slug_of(&self.pick.title)))
    }

    fn review_task(&mut self, file: &str, sha: &str) -> String {
        let (folder, lane) = (On::shown(&self.git.dev()), self.queue.lane());
        On::review_prompt(
            &self.sessions.review_prompt(),
            &folder,
            (self.base, sha),
            file,
            &self.pick.spec(),
            lane == "refactor",
        )
    }

    fn review_on(&mut self, size: &str) -> String {
        self.sessions.review_on(size)
    }

    fn cloud_task(&mut self, plan: &str) -> Option<CloudTask> {
        if self.cloud.runs_on() != RunsWhere::Cloud {
            return None;
        }
        if let Some(sha) = self.unreachable_commit(plan) {
            let line = format!(
                "  the plan names {sha}, which is not on origin, so this build runs on this machine"
            );
            self.pass.say(&line);
            return None;
        }
        let prefix = cloud_prefix(&self.queue.lane(), &slug_of(&self.pick.title));
        let branch = format!("{prefix}-{}", self.cloud.cloud_tries(&prefix) + 1);
        let own = self.cloud.cloud_prompt();
        Some(CloudTask {
            task: On::cloud_prompt(&own, &self.pick.spec(), plan, &branch, &self.queue.lane()),
            branch,
            wait_minutes: self.cloud.cloud_wait(),
        })
    }
}

pub(crate) fn cloud_prefix(lane: &str, slug: &str) -> String {
    let lane = if lane.is_empty() { "queue" } else { lane };
    format!("cloud/{lane}/{slug}")
}

impl OneItem<'_> {
    fn unreachable_commit(&mut self, plan: &str) -> Option<String> {
        for sha in Self::commit_words(plan) {
            if !self.cloud.commit_here(&sha) || self.cloud.on_origin(&sha) {
                continue;
            }
            let pushed = self
                .cloud
                .local_branches(&sha)
                .into_iter()
                .filter(|branch| branch != "main" && !branch.starts_with("stopped/"))
                .any(|branch| self.cloud.push_branch(&branch));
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

pub(super) struct Rechecker<'a> {
    pub pass: &'a mut dyn PassWorld,
    pub queue: &'a dyn BuildQueue,
    pub ship: &'a dyn BuildShip,
}

impl RecheckWorld for Rechecker<'_> {
    fn recheck(&mut self, sha: &str, tests: &[String]) -> Option<Vec<String>> {
        self.ship.recheck(sha, tests)
    }

    fn drop_item(&mut self, title: &str, why: &str) {
        self.queue.drop_item(title, why);
    }

    fn say(&mut self, line: &str) {
        self.pass.say(line);
    }

    fn came(&mut self) -> bool {
        self.pass.came()
    }
}

#[cfg(test)]
#[path = "tests/builditem.rs"]
mod tests;
