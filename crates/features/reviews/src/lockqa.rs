//! What the review checked: the questions a pass asks, the broad search it makes and what it did not check, kept in
//! `pr-watch.db` for the PR. The session writes them with `prw review ask|answer|searched|limit`; the lock shows them as
//! one fold under its line and stepper, closed while the pass runs and open once it ended (`checked_fold`). Never a finding's text beyond the one line that says what
//! decided a question: it is the answer, not the comment.

use prw_core::action::{Parsed, PlanWord};
use prw_core::keep;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::wire::{usage, Failure};
use prw_settings::refs::{Kind, RefRepos};
use serde::{Deserialize, Serialize};

const PLAN: &str = "review-plan";

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Question {
    pub q: String,
    pub source: String,
    /// None while open.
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
            said.push_str(&format!(" [See the comment]({link})."));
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
    /// A text that renders as written: one line, no HTML ("List<Order>"), no mention of a GitHub user ("@Transactional"),
    /// no math ("$").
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

    pub fn load(conn: &Connection, key: &str) -> Result<Self, Failure> {
        Ok(keep::Keep::on(conn)
            .note_get(PLAN, key)?
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default())
    }

    fn save(&self, conn: &mut Connection, key: &str) -> Result<(), Failure> {
        let text = serde_json::to_string(self).map_err(|why| usage(format!("{PLAN}: {why}")))?;
        keep::Keep::on(conn).note_put(PLAN, key, &text)
    }

    /// A new pass starts with an empty plan.
    pub fn clear(conn: &mut Connection, key: &str) -> Result<(), Failure> {
        keep::Keep::on(conn).note_del(PLAN, key)
    }

    /// `ask|answer|searched|limit` of a session: what it prints. The call is parsed in prw-core (`PlanWord`); a wrong
    /// shape says its line (exit 2) once the plan is read.
    pub fn command(
        conn: &mut Connection,
        key: &str,
        said: Parsed<PlanWord>,
    ) -> Result<String, Failure> {
        let mut plan = Self::load(conn, key)?;
        let said = match said? {
            PlanWord::Ask { source, question } => {
                plan.questions.push(Question {
                    q: Self::plain(question),
                    source: Self::plain(source),
                    ..Question::default()
                });
                format!("question {} asked", plan.questions.len())
            }
            PlanWord::Answer { n, ok, words, link } => {
                let question = n
                    .checked_sub(1)
                    .and_then(|at| plan.questions.get_mut(at))
                    .ok_or_else(|| usage(format!("no question {n}: {}", PlanWord::USAGE)))?;
                question.ok = Some(ok);
                question.answer = Self::plain(words);
                question.link = link.map(ToString::to_string);
                format!("question {n} answered")
            }
            PlanWord::Searched {
                files,
                lines,
                found,
                earlier,
            } => {
                plan.searched = Some(Searched {
                    files,
                    lines,
                    found,
                    earlier: earlier.map(Self::plain).unwrap_or_default(),
                });
                "search noted".into()
            }
            PlanWord::Limit(words) => {
                plan.limits.push(Self::plain(words));
                "limit noted".into()
            }
        };
        plan.save(conn, key)?;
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

    /// The fold "What the review checked" ("is checking" while it runs), "" when the plan has no question, no search and no
    /// limit. Closed while it runs, open once the pass ended.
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

/// One reference repo as the last sync recorded it.
pub struct Source {
    pub name: String,
    pub kind: Kind,
    pub sha: String,
    pub error: Option<String>,
    /// The repo's GitHub web address, when it has one.
    pub web: Option<String>,
}

impl Source {
    /// The reference repos the last sync recorded (no network).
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
                error: record["error"].as_str().map(str::to_string),
                web: record["web"].as_str().map(str::to_string),
            })
            .collect()
    }
}
