use std::collections::HashMap;

use prw_core::config::Settings;
use prw_core::jira::adf;
use prw_store::claimed::story_in;
use prw_store::store::Db;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::drawplan::Plan;
use crate::factsof::FactsOf;
use crate::read;
use crate::rules::drawing::Drawing;
use crate::rules::firstcomment::FirstComment;
use crate::rules::storyfacts::StoryFacts;
use crate::rules::wordsowed::WordsOwed;
use crate::storyrows::StoryRows;

pub(crate) struct StoryDrawing<'a> {
    pub(crate) state_dir: &'a StateDir,
}

impl StoryDrawing<'_> {
    pub(crate) fn stories(rows: &[&Value], only: &[&str]) -> Vec<String> {
        let story_of = |row: &Value| {
            story_in(row)
                .or_else(|| row["key"].as_str())
                .map(String::from)
        };
        let wanted: Vec<String> = if only.is_empty() || only == ["all"] {
            Vec::new()
        } else {
            only.iter()
                .map(|key| {
                    rows.iter()
                        .find(|row| row["key"] == *key)
                        .and_then(|row| story_of(row))
                        .unwrap_or_else(|| (*key).to_string())
                })
                .collect()
        };
        if !wanted.is_empty() {
            return wanted;
        }
        let mut found: Vec<String> = Vec::new();
        for row in rows.iter().filter(|row| row["mine"] == true) {
            if let Some(story) = story_of(row) {
                if !found.contains(&story) {
                    found.push(story);
                }
            }
        }
        found
    }

    fn named(&self, nodes: &[Value]) -> Vec<String> {
        let watched = Settings::of(self.state_dir).watched();
        let mut found: Vec<String> = Vec::new();
        for link in adf::links(&Value::Array(nodes.to_vec())) {
            let Some((repo, number)) = prw_types::settings::Repo::pull_of(link) else {
                continue;
            };
            let Some(one) = watched.iter().find(|one| one.repo == repo.repo) else {
                continue;
            };
            let key = format!("{}#{number}", one.name);
            if !found.contains(&key) {
                found.push(key);
            }
        }
        found
    }

    pub(crate) fn skip(rows: &StoryRows, story: &str) -> Option<&'static str> {
        if rows.foreign.contains(story) {
            return Some("a teammate's story");
        }
        let closed = match rows.own(story) {
            Some(row) => read::done(row),
            None => rows.subtasks(story).iter().all(|row| read::done(row)),
        };
        closed.then_some("done in Jira")
    }

    pub(crate) fn plan(&self, facts: &FactsOf<'_>, story: &str, nodes: &[Value]) -> Option<Plan> {
        let named = self.named(nodes);
        let facts = FactsOf {
            named: &named,
            ..*facts
        };
        let now = facts.story(story)?;
        let known = facts.known();
        let drawn = Drawing {
            facts: &now,
            before: facts.before,
            known: &known,
            make: false,
        }
        .of(nodes);
        Some(Plan {
            facts: now,
            named,
            drawn,
            qa_empty: WordsOwed::qa_empty(nodes),
        })
    }

    pub(crate) fn first(
        &self,
        conn: &Db,
        shelf: &prw_pr::pictureshelf::PictureShelf,
        rows: &StoryRows,
        facts: &StoryFacts,
        before: Option<&StoryFacts>,
    ) -> Option<Vec<Value>> {
        let first = FirstComment { facts, before };
        if !first.due() {
            return None;
        }
        let empty = HashMap::new();
        let known = FactsOf {
            state_dir: self.state_dir,
            conn,
            shelf,
            rows,
            prs: &empty,
            before: None,
            named: &[],
        }
        .known();
        Drawing {
            facts,
            before: None,
            known: &known,
            make: true,
        }
        .of(&FirstComment::nodes())
    }
}
