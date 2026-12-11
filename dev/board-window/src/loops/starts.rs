use super::plan::Ask;
use crate::session::cmd::SessionCmd;
use crate::session::settingsline::SettingsLine;
use crate::session::{End, Opts};
use crate::ship::world::Real as Ship;
use std::fs;
use std::path::Path;

pub struct LaneStart<'a>(pub &'a Ship);

impl LaneStart<'_> {
    pub fn off_subscription(&self) -> bool {
        let ship = self.0;
        SettingsLine::lane_off_subscription(&ship.q.tools, &ship.lane.env)
    }

    pub fn off_subscription_for(&self, size: &str) -> bool {
        let ship = self.0;
        SettingsLine::lane_off_subscription_for(&ship.q.tools, &ship.lane.env, size)
    }

    pub fn plan_prompt(&self) -> String {
        fs::read_to_string(self.0.q.tools.join("runner/prompt-plan.md")).unwrap_or_default()
    }

    pub fn cloud_prompt(&self) -> String {
        fs::read_to_string(self.0.q.tools.join("runner/prompt-cloud.md")).unwrap_or_default()
    }

    pub fn review_prompt(&self) -> String {
        fs::read_to_string(self.0.q.tools.join("runner/prompt-review.md")).unwrap_or_default()
    }

    pub fn review_on(&self, size: &str) -> String {
        let ship = self.0;
        let args = [
            ship.lane.env.clone(),
            "--stage".to_string(),
            "review".to_string(),
            "--size".to_string(),
            size.to_string(),
        ];
        SettingsLine::at(&ship.q.tools, &args)
    }

    pub fn plan_path(&self, slug: &str) -> String {
        let ship = self.0;
        let plans = ship.state("plans");
        let _ = fs::create_dir_all(&plans);
        plans
            .join(format!("{}-{slug}.md", ship.lane.folder))
            .display()
            .to_string()
    }

    pub fn plan_file(&self, slug: &str) -> String {
        let file = self.plan_path(slug);
        let _ = fs::remove_file(&file);
        file
    }

    pub fn write(&self, path: &str, text: &str) {
        let _ = fs::write(path, text);
    }

    pub fn touched(&self, from: &str, to: &str, paths: &[String]) -> Option<Vec<String>> {
        let branch = &self.0.q.branch;
        let range = format!("{from}..{to}");
        let mut args = vec!["log", "--format=%s", range.as_str(), "--"];
        args.extend(paths.iter().map(String::as_str));
        let ran = branch.run(&branch.repo, &args, "");
        ran.ok()
            .then(|| ran.stdout.lines().map(String::from).collect())
    }

    pub fn session(
        &self,
        dir: &Path,
        task: &str,
        label: &str,
        size: &str,
        item: &str,
        ask: &Ask,
    ) -> End {
        let ship = self.0;
        let opts = Opts {
            size: size.to_string(),
            plans: ask.plans.clone(),
            before: ask.before.clone(),
            cloud: ask.cloud.clone(),
            ends: ship.lane.folder.clone(),
            item: item.to_string(),
            resume: ask.resume.clone(),
            fallback_task: ask.fallback_task.clone(),
            multi_part: ask.multi_part,
            ..Opts::default()
        };
        SessionCmd::start(&ship.q.tools, dir, task, label, opts)
    }
}
