use prw_core::config::Settings;
use prw_core::log;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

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

    pub fn answer_with(&self, state_dir: &StateDir, now: i64, extra: &[Value]) -> Value {
        let Self { kind, repo, page } = *self;
        let settings = Settings::of(state_dir);
        let (repos, keep) = (settings.watched(), settings.keep_logs_days());
        let mut lines: Vec<String> = [log::ACTIONS, log::SETTINGS]
            .iter()
            .flat_map(|name| LogFile { state_dir, name }.all(keep, now))
            .collect();
        lines.sort();
        let mut items = Vec::new();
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
            items.push(json!({
                "at": at, "kind": said.kind, "repo": said.repo, "number": said.number,
                "text": said.short, "detail": text, "url": url,
            }));
        }
        items.extend(extra.iter().cloned());
        items.sort_by(|a, b| {
            a["at"]
                .as_str()
                .unwrap_or("")
                .cmp(b["at"].as_str().unwrap_or(""))
        });
        items.reverse();
        let kinds: serde_json::Map<String, Value> = KINDS
            .iter()
            .map(|one| {
                (
                    one.to_string(),
                    json!(items.iter().filter(|item| item["kind"] == *one).count()),
                )
            })
            .collect();
        let mut names: Vec<&str> = items
            .iter()
            .filter_map(|item| item["repo"].as_str())
            .collect();
        names.sort_unstable();
        names.dedup();
        let names = json!(names);
        let shown: Vec<&Value> = items
            .iter()
            .filter(|item| {
                (kind.is_empty() || item["kind"] == kind)
                    && (repo.is_empty() || item["repo"] == repo)
            })
            .collect();
        let pages = shown.len().div_ceil(PER_PAGE).max(1);
        let at = page.parse::<usize>().unwrap_or(1).clamp(1, pages);
        json!({
            "items": shown.iter().skip((at - 1) * PER_PAGE).take(PER_PAGE).collect::<Vec<_>>(),
            "page": at, "pages": pages, "total": shown.len(), "kinds": kinds, "repos": names,
            "path": state_dir,
        })
    }
}
