//! The findings of a private review kept as items of the PR (kind finding): the item holds the state, a note beside it
//! holds what the card shows (where, the point, the problem, the fix, how bad).
use prw_core::keep;
use prw_core::prkey::PrKey;
use prw_core::table::Who;
use prw_core::wire::{refused, Failure};
use prw_pr::engine::Ctx;
use prw_pr::item::ItemEvent;
use prw_pr::items::{self, mark_of, ItemRow, PrItem, DETAIL};
use prw_pr::request::PullRequest;
use serde::{Deserialize, Serialize};

/// One finding as the session writes it in its findings file.
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Found {
    pub file: String,
    pub line: u32,
    /// A finding about the PR's description or title has this in place of a file and a line.
    #[serde(rename = "where")]
    pub area: String,
    pub title: String,
    pub problem: String,
    pub fix: String,
    /// False when the fix only narrows the problem: `self-end` refuses it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closes: Option<bool>,
    /// A smaller fix or a fallback, only beside the full fix; `stays` is what it leaves open.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub fallback: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub stays: String,
    pub severity: String,
    /// The criterion of the ticket it is about, when it is about one.
    pub ac: String,
    /// The finding is on a line the PR did not change: shown as Already there, it holds no approval and no merge.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub existing: bool,
    /// The id of the earlier finding that is still there.
    #[serde(skip_serializing)]
    pub earlier: String,
}

impl Found {
    fn place(&self) -> String {
        if self.file.is_empty() {
            self.area.clone()
        } else {
            format!("{}:{}", self.file, self.line)
        }
    }
}

/// What the card shows of a finding; empty fields while nothing was kept.
pub fn detail(ctx: &Ctx, key: &str, id: &str) -> Result<Found, Failure> {
    Ok(keep::note_get(ctx.conn, DETAIL, &format!("{key}/{id}"))?
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default())
}

/// One line of an earlier finding for the session: its id, place, mark and point.
pub fn line(ctx: &Ctx, key: &str, row: &ItemRow) -> Result<String, Failure> {
    let found = detail(ctx, key, &row.item)?;
    let mark = match mark_of(&row.state) {
        "" => "open",
        mark => mark,
    };
    Ok(format!(
        "{} {} {mark} {}",
        row.item,
        found.place(),
        found.title
    ))
}

/// The lines that tell a pass which findings your session answered and has not heard the review's verdict on, with
/// its answer; empty when none is in Debating.
pub fn debating_lines(ctx: &Ctx, key: &str) -> Result<String, Failure> {
    let rows = prw_pr::debate::debating(ctx, key)?;
    if rows.is_empty() {
        return Ok(String::new());
    }
    let pr_key: PrKey = key.parse()?;
    let (repo, number) = (pr_key.repo(), pr_key.number());
    let mut text = String::from(
        "debating: your session answered these findings. Check each answer as you checked the code, then give your verdict on each:\n",
    );
    for (id, _) in rows {
        let found = detail(ctx, key, &id)?;
        let said = keep::note_get(ctx.conn, "said", &format!("{key}/{id}"))?.unwrap_or_default();
        text.push_str(&format!(
            "{id} {} {}: your session said: {}\n",
            found.place(),
            found.title,
            said.split_whitespace().collect::<Vec<_>>().join(" ")
        ));
    }
    text.push_str(&format!(
        "settle each with `prw review settle {repo} {number} <id> agreed|\"not a problem\"|\"left as is\"|round|repeated ...` (the words are in your skill)\n"
    ));
    text.push_str(
        "one you agree on: name it again in the findings file (`earlier`) while the head still has it; leave it out once its fix is in the head\n",
    );
    Ok(text)
}

fn check(at: usize, one: &Found) -> Result<(), Failure> {
    let which = at + 1;
    if one.title.trim().is_empty() || one.problem.trim().is_empty() {
        return Err(refused(format!(
            "finding {which}: it needs a title and a problem"
        )));
    }
    if !["critical", "minor"].contains(&one.severity.as_str()) {
        return Err(refused(format!(
            "finding {which}: its severity is critical or minor"
        )));
    }
    if let Some(problem) = fix_problem(one) {
        return Err(refused(format!("finding {which}: {problem}")));
    }
    Ok(())
}

/// What a pass read, and so what it may settle: a full pass settles every finding, a short pass on a reference repo
/// settles none, one on the title and description only the findings about the text.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Read {
    Code,
    References,
    Text,
}

/// Keep what a pass found: a new finding is an item, one that is still there stays (its note says it again), one
/// settled by your mark is never raised again, and one the pass does not name again is fixed (as far as `read` says it
/// read what the finding is about). The review is private and its pass is the session's: the items are kept even when
/// a check gave the PR to another job meanwhile.
pub fn keep_all(
    ctx: &mut Ctx,
    key: &str,
    job: &str,
    found: &[Found],
    read: Read,
) -> Result<(), Failure> {
    for (at, one) in found.iter().enumerate() {
        check(at, one)?;
    }
    if read == Read::Text {
        crate::textpass::check(found)?;
    }
    let by = Who::Session(job);
    let owner = PullRequest::load(ctx, key)?.into_kept().job;
    let rows: Vec<ItemRow> = items::list(ctx, key)?
        .into_iter()
        .filter(|row| row.kind == "finding")
        .collect();
    let (mut named, mut count) = (Vec::new(), rows.len());
    for one in found {
        let earlier = rows.iter().find(|row| row.item == one.earlier);
        let id = match earlier {
            Some(row) if matches!(row.state.as_str(), "done" | "not_relevant" | "left_as_is") => {
                named.push(row.item.clone());
                continue;
            }
            Some(row) => row.item.clone(),
            None => {
                count += 1;
                let id = format!("{}-f{count}", key.replace('#', "-"));
                PrItem::of(key, &id).of_kind(Some("finding")).advance(
                    ctx,
                    ItemEvent::Found,
                    by,
                    &owner,
                )?;
                id
            }
        };
        let text = serde_json::to_string(one).unwrap_or_default();
        keep::note_put(ctx.conn, DETAIL, &format!("{key}/{id}"), &text)?;
        named.push(id);
    }
    if read == Read::References {
        return Ok(());
    }
    // What the pass read and does not name is fixed, agreed or not: an agreed finding whose fix is still owed is named.
    for row in rows.iter().filter(|row| !named.contains(&row.item)) {
        if read == Read::Text && detail(ctx, key, &row.item)?.area.is_empty() {
            continue;
        }
        let event = match row.state.as_str() {
            "open" | "asked" | "debating" | "agreed" => ItemEvent::NotFound,
            "pushed" => ItemEvent::Read,
            _ => continue,
        };
        PrItem::of(key, &row.item).advance(ctx, event, by, &owner)?;
    }
    Ok(())
}

// The best fix: each finding's "fix" is checked to close the problem. A fix that only narrows it is never offered as
// the fix, and a fallback ("name it in the CHANGELOG", "out of scope") goes only beside the full fix, saying what it
// leaves open. The findings file's words are in the pr-review skill; `self-end` checks them here.
const NARROWS: &str = "a fix that only narrows the problem is not the fix: write the one that closes it in \"fix\" (a smaller one may go in \"fallback\", with what it leaves open in \"stays\")";
const NO_STAYS: &str = "a \"fallback\" needs \"stays\": what it leaves open";
const ALONE: &str = "a \"fallback\" goes only beside the full fix: write that in \"fix\"";

/// Why a finding of the findings file breaks the rule, or none when it keeps it.
fn fix_problem(one: &Found) -> Option<&'static str> {
    let (fallback, fix) = (!one.fallback.trim().is_empty(), !one.fix.trim().is_empty());
    if one.closes == Some(false) {
        Some(NARROWS)
    } else if fallback && !fix {
        Some(ALONE)
    } else if fallback && one.stays.trim().is_empty() {
        Some(NO_STAYS)
    } else {
        None
    }
}
