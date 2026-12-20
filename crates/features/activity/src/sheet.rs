use std::collections::BTreeMap;

use prw_answers::activity::{ActivityAnswer, ActivityRow};
use prw_core::config::Settings;
use prw_core::log;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::lines::LogFile;
use crate::said::Said;

const PER_PAGE: usize = 50;

const KINDS: [&str; 6] = ["guard", "review", "update", "config", "press", "learned"];

#[derive(Clone, Copy)]
pub struct Sheet<'a> {
    pub kind: &'a str,
    pub repo: &'a str,
    pub page: &'a str,
}

impl Sheet<'_> {
    pub fn answer(&self, state_dir: &StateDir, now: i64) -> Value {
        self.answer_with(state_dir, now, &[])
    }

    pub fn answer_typed(
        &self,
        state_dir: &StateDir,
        now: i64,
        extra: &[ActivityRow],
    ) -> ActivityAnswer {
        let Self { kind, repo, page } = *self;
        let settings = Settings::of(state_dir);
        let (repos, keep) = (settings.watched(), settings.keep_logs_days());
        let mut lines: Vec<String> = [log::ACTIONS, log::SETTINGS]
            .iter()
            .flat_map(|name| LogFile { state_dir, name }.all(keep, now))
            .collect();
        lines.sort();
        let mut items: Vec<ActivityRow> = Vec::new();
        for line in lines {
            let (at, text) = line.split_once(' ').unwrap_or((&line, ""));
            let Some(said) = Said::of(text) else { continue };
            let url = said.link.clone().or_else(|| {
                let (name, number) = said.repo.as_deref().zip(said.number)?;
                Some(
                    repos
                        .iter()
                        .find(|one| one.name.as_str() == name)?
                        .pr_url(number),
                )
            });
            items.push(ActivityRow {
                at: at.to_string(),
                kind: said.kind.to_string(),
                repo: said.repo,
                number: said.number,
                text: said.short,
                detail: text.to_string(),
                url,
                rev_id: None,
                undone: false,
                repeat: false,
                promote_id: None,
            });
        }
        items.extend(extra.iter().cloned());
        items.sort_by(|a, b| a.at.cmp(&b.at));
        items.reverse();
        let kinds: BTreeMap<String, usize> = KINDS
            .iter()
            .map(|one| {
                (
                    (*one).to_string(),
                    items.iter().filter(|item| item.kind == *one).count(),
                )
            })
            .collect();
        let mut names: Vec<String> = items.iter().filter_map(|item| item.repo.clone()).collect();
        names.sort_unstable();
        names.dedup();
        let shown: Vec<ActivityRow> = items
            .into_iter()
            .filter(|item| {
                (kind.is_empty() || item.kind == kind)
                    && (repo.is_empty() || item.repo.as_deref() == Some(repo))
            })
            .collect();
        let total = shown.len();
        let pages = total.div_ceil(PER_PAGE).max(1);
        let at = page.parse::<usize>().unwrap_or(1).clamp(1, pages);
        let paged = shown
            .into_iter()
            .skip((at - 1) * PER_PAGE)
            .take(PER_PAGE)
            .collect();
        ActivityAnswer {
            items: paged,
            page: at,
            pages,
            total,
            kinds,
            repos: names,
            models: Vec::new(),
            has_claude: true,
            path: state_dir.display().to_string(),
        }
    }

    pub fn answer_with(&self, state_dir: &StateDir, now: i64, extra: &[Value]) -> Value {
        let extra_rows: Vec<ActivityRow> = extra
            .iter()
            .filter_map(|val| serde_json::from_value(val.clone()).ok())
            .collect();
        serde_json::to_value(self.answer_typed(state_dir, now, &extra_rows)).unwrap_or(Value::Null)
    }
}
