//! What the review checked: the questions a pass asks, the broad search it makes and what it did not check, kept in
//! `pr-watch.db` for the PR. The session writes them with `prw review ask|answer|searched|limit`; the lock shows them as
//! one fold under its line and stepper, closed while the pass runs and open once it ended (`checked_fold`). Never a finding's text beyond the one line that says what
//! decided a question: it is the answer, not the comment.
use std::path::Path;

use prw_core::keep;
use prw_core::store::Connection;
use prw_core::wire::{usage, Failure};
use prw_settings::refs::{self, Kind};
use serde::{Deserialize, Serialize};

const PLAN: &str = "review-plan";
const USAGE: &str = "prw review ask <repo> <pr> <source> <question>, answer <repo> <pr> <n> yes|no <answer> [<comment link>], searched <repo> <pr> <files> <lines> <found> [<earlier comments, one line>], limit <repo> <pr> <what was not checked>";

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

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Searched {
    pub files: usize,
    pub lines: usize,
    pub found: usize,
    pub earlier: String,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Plan {
    pub questions: Vec<Question>,
    pub searched: Option<Searched>,
    pub limits: Vec<String>,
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

/// The reference repos the last sync recorded (no network).
pub fn sources(state_dir: &Path) -> Vec<Source> {
    let text = |record: &serde_json::Value, field: &str| {
        record[field].as_str().unwrap_or_default().to_string()
    };
    refs::status(state_dir)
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

pub fn load(conn: &Connection, key: &str) -> Result<Plan, Failure> {
    Ok(keep::note_get(conn, PLAN, key)?
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default())
}

fn save(conn: &mut Connection, key: &str, plan: &Plan) -> Result<(), Failure> {
    let text = serde_json::to_string(plan).map_err(|why| usage(format!("{PLAN}: {why}")))?;
    keep::note_put(conn, PLAN, key, &text)
}

/// A new pass starts with an empty plan.
pub fn clear(conn: &mut Connection, key: &str) -> Result<(), Failure> {
    keep::note_del(conn, PLAN, key)
}

fn number(text: &str) -> Result<usize, Failure> {
    text.trim()
        .parse()
        .map_err(|_| usage(format!("{text} is not a number: {USAGE}")))
}

/// `ask|answer|searched|limit` of a session: what it prints. Usage (exit 2) for words that do not fit.
pub fn command(
    conn: &mut Connection,
    key: &str,
    word: &str,
    more: &[&str],
) -> Result<String, Failure> {
    let mut plan = load(conn, key)?;
    let said = match (word, more) {
        ("ask", [source, question]) => {
            plan.questions.push(Question {
                q: plain(question),
                source: plain(source),
                ..Question::default()
            });
            format!("question {} asked", plan.questions.len())
        }
        ("answer", [n, yes @ ("yes" | "no"), words, link @ ..]) if link.len() <= 1 => {
            let n = number(n)?;
            let question = n
                .checked_sub(1)
                .and_then(|at| plan.questions.get_mut(at))
                .ok_or_else(|| usage(format!("no question {n}: {USAGE}")))?;
            question.ok = Some(*yes == "yes");
            question.answer = plain(words);
            question.link = link.first().map(ToString::to_string);
            format!("question {n} answered")
        }
        ("searched", [files, lines, found, earlier @ ..])
            if earlier.len() <= 1
                && !earlier
                    .iter()
                    .any(|one| one.trim().parse::<usize>().is_ok()) =>
        {
            plan.searched = Some(Searched {
                files: number(files)?,
                lines: number(lines)?,
                found: number(found)?,
                earlier: earlier.first().map(|one| plain(one)).unwrap_or_default(),
            });
            "search noted".into()
        }
        ("limit", [words]) => {
            plan.limits.push(plain(words));
            "limit noted".into()
        }
        _ => {
            return Err(usage(format!(
                "that is not how prw review {word} is written: {USAGE}"
            )))
        }
    };
    save(conn, key, &plan)?;
    Ok(format!("{said}\n"))
}

fn plural(count: usize, word: &str) -> String {
    format!("{count} {word}{}", if count == 1 { "" } else { "s" })
}

fn question_block(item: &Question, checking_now: bool) -> String {
    let mark = match item.ok {
        None => "⏳",
        Some(true) => "✅",
        Some(false) => "❌",
    };
    let now = if checking_now { " · checking now" } else { "" };
    let mut said = item.answer.clone();
    if let (Some(false), Some(link)) = (item.ok, &item.link) {
        said.push_str(&format!(" [See the comment]({link})."));
    }
    let first = format!("{mark} **{}** · {}{now}", item.q, item.source);
    if said.is_empty() {
        first
    } else {
        format!("{first}\n{said}")
    }
}

fn questions_part(questions: &[Question], running: bool) -> String {
    let first_open = questions.iter().position(|item| item.ok.is_none());
    let blocks: Vec<String> = questions
        .iter()
        .enumerate()
        .map(|(at, item)| question_block(item, running && Some(at) == first_open))
        .collect();
    format!("#### Checked on purpose\n\n{}", blocks.join("\n\n"))
}

fn search_part(search: &Searched) -> String {
    let said = format!(
        "Read all {}, {}, for anything else",
        plural(search.files, "changed file"),
        plural(search.lines, "line")
    );
    let line = if search.found == 0 {
        format!("✅ {said}, and found nothing new.")
    } else {
        format!("❌ {said}, and found {}. See the comments.", search.found)
    };
    if search.earlier.is_empty() {
        format!("#### Searched broadly\n\n{line}")
    } else {
        format!("#### Searched broadly\n\n{line}\n{}", search.earlier)
    }
}

/// The fold "What the review checked" ("is checking" while it runs), "" when the plan has no question, no search and no
/// limit. Closed while it runs, open once the pass ended.
pub fn checked_fold(plan: &Plan, running: bool) -> String {
    let (questions, limits) = (&plan.questions, &plan.limits);
    if questions.is_empty() && plan.searched.is_none() && limits.is_empty() {
        return String::new();
    }
    let title = if running {
        let so_far = if questions.is_empty() {
            String::new()
        } else {
            format!(" · {} so far", plural(questions.len(), "question"))
        };
        format!("<b>What the review is checking</b>{so_far}")
    } else {
        let mut parts = Vec::new();
        if !questions.is_empty() {
            parts.push(plural(questions.len(), "question"));
        }
        if let Some(search) = &plan.searched {
            parts.push(plural(search.files, "file"));
        }
        if !limits.is_empty() {
            parts.push("its limits".into());
        }
        format!("<b>What the review checked</b> · {}", parts.join(", "))
    };
    let mut inner = Vec::new();
    if !questions.is_empty() {
        inner.push(questions_part(questions, running));
    }
    inner.extend(plan.searched.as_ref().map(search_part));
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
