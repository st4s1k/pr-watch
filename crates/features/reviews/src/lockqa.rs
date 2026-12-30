use prw_action::action::{Parsed, PlanWord};
use prw_settings::refs::{Kind, RefRepos};
use prw_store::keep;
use prw_store::store::Db;
use prw_types::binary::Binary;
use prw_types::failure::{refused, usage, Failure};
use prw_types::outward::Outward;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

use crate::refschange::RefsChange;

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Question {
    pub q: String,
    pub source: String,
    pub ok: Option<bool>,
    pub answer: String,
    pub link: Option<String>,
}
impl Question {
    fn block(&self, checking_now: bool) -> String {
        let mark = match self.ok {
            None => "⏳",
            Some(true) => "✅",
            Some(false) => "❌",
        };
        let now = if checking_now { " · checking now" } else { "" };
        let mut said = self.answer.clone();
        if let (Some(false), Some(link)) = (self.ok, &self.link) {
            said.push_str(" [See the comment](");
            said.push_str(link);
            said.push_str(").");
        }
        let first = format!("{mark} **{}** · {}{now}", self.q, self.source);
        if said.is_empty() {
            first
        } else {
            format!("{first}\n{said}")
        }
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Searched {
    pub files: usize,
    pub lines: usize,
    pub found: usize,
    pub earlier: String,
}

impl Searched {
    fn part(&self) -> String {
        let said = format!(
            "Read all {}, {}, for anything else",
            Plan::plural(self.files, "changed file"),
            Plan::plural(self.lines, "line")
        );
        let line = if self.found == 0 {
            format!("✅ {said}, and found nothing new.")
        } else {
            format!("❌ {said}, and found {}. See the comments.", self.found)
        };
        if self.earlier.is_empty() {
            format!("#### Searched broadly\n\n{line}")
        } else {
            format!("#### Searched broadly\n\n{line}\n{}", self.earlier)
        }
    }
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Plan {
    pub questions: Vec<Question>,
    pub searched: Option<Searched>,
    pub limits: Vec<String>,
}

impl Plan {
    pub(crate) fn plain(text: &str) -> String {
        let one: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
        one.chars()
            .take(300)
            .collect::<String>()
            .replace('<', "&lt;")
            .replace('>', "&gt;")
            .replace('@', "@\u{2060}")
            .replace('$', "&#36;")
    }

    fn decode(raw: Option<String>) -> Self {
        raw.and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn encode(&self) -> Result<String, Failure> {
        serde_json::to_string(self).map_err(|why| usage(format!("{}: {why}", keep::REVIEW_PLAN)))
    }

    pub fn load(conn: &Db, key: &str) -> Result<Self, Failure> {
        Ok(Self::decode(
            keep::Keep::on(conn).note_get(keep::REVIEW_PLAN, key)?,
        ))
    }

    #[cfg(test)]
    pub(crate) fn save(&self, conn: &mut Db, key: &str) -> Result<(), Failure> {
        let text = self.encode()?;
        keep::Keep::on(conn).note_put(keep::REVIEW_PLAN, key, &text)
    }

    pub fn clear(conn: &mut Db, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(keep::REVIEW_PLAN, key)
    }

    fn check_outward(repo: &Repo, text: &str) -> Result<(), Failure> {
        if Outward::allows_repo(repo.repo.name()) {
            return Ok(());
        }
        Outward::check(text).map_err(refused)
    }

    fn apply(&mut self, repo: &Repo, word: &PlanWord<'_>) -> Result<String, Failure> {
        match *word {
            PlanWord::Ask { source, question } => {
                let q = Self::plain(question);
                let source = Self::plain(source);
                Self::check_outward(repo, &source)?;
                Self::check_outward(repo, &q)?;
                self.questions.push(Question {
                    q,
                    source,
                    ..Question::default()
                });
                Ok(format!("question {} asked", self.questions.len()))
            }
            PlanWord::Answer { n, ok, words, link } => {
                let answer = Self::plain(words);
                Self::check_outward(repo, &answer)?;
                if let Some(url) = link {
                    Self::check_outward(repo, url)?;
                }
                let question = n
                    .checked_sub(1)
                    .and_then(|at| self.questions.get_mut(at))
                    .ok_or_else(|| {
                        usage(format!(
                            "no question {n}: {}",
                            Binary::said(PlanWord::USAGE)
                        ))
                    })?;
                question.ok = Some(ok);
                question.answer = answer;
                question.link = link.map(ToString::to_string);
                Ok(format!("question {n} answered"))
            }
            PlanWord::Searched {
                files,
                lines,
                found,
                earlier,
            } => {
                let earlier = earlier.map(Self::plain).unwrap_or_default();
                Self::check_outward(repo, &earlier)?;
                self.searched = Some(Searched {
                    files,
                    lines,
                    found,
                    earlier,
                });
                Ok("search noted".into())
            }
            PlanWord::Limit(words) => {
                let line = Self::plain(words);
                Self::check_outward(repo, &line)?;
                self.limits.push(line);
                Ok("limit noted".into())
            }
        }
    }

    pub fn command(
        conn: &mut Db,
        repo: &Repo,
        key: &str,
        said: Parsed<PlanWord>,
    ) -> Result<String, Failure> {
        let word = said?;
        let said = keep::Keep::on(conn).note_update(keep::REVIEW_PLAN, key, |before| {
            let mut plan = Self::decode(before);
            let said = plan.apply(repo, &word)?;
            Ok((plan.encode()?, said))
        })?;
        Ok(format!("{said}\n"))
    }

    fn plural(count: usize, word: &str) -> String {
        format!("{count} {word}{}", if count == 1 { "" } else { "s" })
    }

    fn questions_part(&self, running: bool) -> String {
        let first_open = self.questions.iter().position(|item| item.ok.is_none());
        let blocks: Vec<String> = self
            .questions
            .iter()
            .enumerate()
            .map(|(at, item)| item.block(running && Some(at) == first_open))
            .collect();
        format!("#### Checked on purpose\n\n{}", blocks.join("\n\n"))
    }

    pub fn checked_fold(&self, running: bool) -> String {
        let (questions, limits) = (&self.questions, &self.limits);
        if questions.is_empty() && self.searched.is_none() && limits.is_empty() {
            return String::new();
        }
        let title = if running {
            let so_far = if questions.is_empty() {
                String::new()
            } else {
                format!(" · {} so far", Self::plural(questions.len(), "question"))
            };
            format!("<b>What the review is checking</b>{so_far}")
        } else {
            let mut parts = Vec::new();
            if !questions.is_empty() {
                parts.push(Self::plural(questions.len(), "question"));
            }
            if let Some(search) = &self.searched {
                parts.push(Self::plural(search.files, "file"));
            }
            if !limits.is_empty() {
                parts.push("its limits".into());
            }
            format!("<b>What the review checked</b> · {}", parts.join(", "))
        };
        let mut inner = Vec::new();
        if !questions.is_empty() {
            inner.push(self.questions_part(running));
        }
        inner.extend(self.searched.as_ref().map(Searched::part));
        if !limits.is_empty() {
            let lines: Vec<String> = limits.iter().map(|line| format!("⚪ {line}")).collect();
            inner.push(format!("#### Not checked\n\n{}", lines.join("\n")));
        }
        let tag = if running {
            "<details>"
        } else {
            "<details open>"
        };
        format!(
            "{tag}<summary>{title}</summary>\n\n{}\n\n</details>",
            inner.join("\n\n")
        )
    }
}

pub struct Source {
    pub name: String,
    pub kind: Kind,
    pub sha: String,
    pub date: Option<String>,
    pub error: Option<String>,
    pub web: Option<String>,
    pub used: bool,
}

impl Source {
    pub fn all(state_dir: &StateDir) -> Vec<Source> {
        let text = |record: &serde_json::Value, field: &str| {
            record[field].as_str().unwrap_or_default().to_string()
        };
        RefRepos::of(state_dir)
            .status()
            .iter()
            .map(|record| Source {
                name: text(record, "name"),
                kind: Kind::of(record),
                sha: text(record, "sha"),
                date: record["date"].as_str().map(str::to_string),
                error: record["error"].as_str().map(str::to_string),
                web: record["web"].as_str().map(str::to_string),
                used: false,
            })
            .collect()
    }

    pub fn read_by(
        conn: &Db,
        key: &str,
        session: &str,
        known: &[Source],
    ) -> Result<Vec<Source>, Failure> {
        let mut found = Vec::new();
        for (name, paths) in RefsChange::reads(conn, key, session)? {
            if !name.contains('/') || known.iter().any(|one| one.name == name) {
                continue;
            }
            let web = match name.matches('/').count() {
                2 => format!("https://{name}"),
                _ => format!("https://github.com/{name}"),
            };
            let commits: BTreeSet<&String> = paths.values().collect();
            found.extend(commits.into_iter().map(|sha| Source {
                name: name.clone(),
                kind: Kind::Git,
                sha: sha.clone(),
                date: None,
                error: None,
                web: Some(web.clone()),
                used: true,
            }));
        }
        Ok(found)
    }

    pub fn listed(
        conn: &Db,
        key: &str,
        session: &str,
        state_dir: &StateDir,
    ) -> Result<Vec<Source>, Failure> {
        let mut repos = Source::all(state_dir);
        let read = Source::read_by(conn, key, session, &repos)?;
        repos.extend(read);
        Ok(repos)
    }
}
