//! The ticket, criterion by criterion, in a private review of your own PR: the "Ticket vs PR" table a pass writes into
//! its findings file (`acs`: each criterion met, partly, missed or out of scope, with where in the code and the test
//! it is met), kept for the card ("AC 6 of 7 met · 1 partly"). A first or full review (the file names `acs_from`, the
//! heading the ticket gives them) makes the table again; a recheck writes again only the rows its change touches, the
//! others stay. Every criterion partly met or missed needs a finding about the code that names it (`ac`), critical.
//! The criteria are only what the ticket, or with none its parent, lists as such; the table keeps that heading, the
//! ticket and whether it numbers them, or that it has none, so the card never shows "AC 3 of 3 met" for criteria the
//! ticket never had.
//!
//! Why (the maintainer, 2026-10-10): every critical issue about the ticket should be caught in the first review run;
//! a criterion's gap on a PR came only on the 4th pass.
use prw_core::keep;
use prw_core::wire::{refused, Failure};
use prw_pr::engine::Ctx;
use prw_pr::items::CRITERIA;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::findings::Found;

const VERDICTS: [&str; 4] = ["met", "partly", "missed", "out of scope"];
/// The verdicts that need a finding about the code.
const GAPS: [&str; 2] = ["partly", "missed"];
const ROW: &str =
    "each row of \"acs\" needs an \"ac\" and a \"verdict\": met, partly, missed or out of scope";
const NONE: &str = "\"acs\" written for a ticket with no criteria: write their heading in \"acs_from\", or leave \"acs\" empty";

/// One criterion as the file writes it and the card shows it.
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Row {
    pub ac: String,
    pub says: String,
    pub verdict: String,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub file: String,
    #[serde(skip_serializing_if = "Row::is_zero")]
    pub line: u32,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub test: String,
}

impl Row {
    fn is_zero(line: &u32) -> bool {
        *line == 0
    }

    /// This row as the card keeps it: its name and verdict made plain, its words cut.
    fn checked(&self) -> Result<Self, Failure> {
        let (ac, verdict) = (
            Criteria::label(&self.ac),
            Criteria::clipped(&self.verdict, 20).to_lowercase(),
        );
        if ac.is_empty() || !VERDICTS.contains(&verdict.as_str()) {
            return Err(refused(ROW));
        }
        Ok(Self {
            ac,
            says: Criteria::clipped(&self.says, 600),
            verdict,
            file: self.file.clone(),
            line: self.line,
            test: Criteria::clipped(&self.test, 300),
        })
    }

    /// The rows of a kept table.
    fn all_of(kept: &Value) -> Vec<Self> {
        serde_json::from_value(kept["acs"].clone()).unwrap_or_default()
    }
}

/// What the findings file says of the criteria: `acs` is none when the file leaves it out; `from` is none when the pass
/// did not read the ticket (a recheck, or a fetch that failed).
#[derive(Default)]
pub struct Draft {
    pub acs: Option<Vec<Row>>,
    pub from: Option<String>,
    pub key: String,
    pub numbered: bool,
}

/// The criteria of a private review: the names, the table a pass keeps and what it prints of it.
pub struct Criteria;

impl Criteria {
    /// A criterion's name as the card shows it after "AC": "AC 3", "AC-3", "Acceptance criterion 3" and "3" are "3".
    pub fn label(value: &str) -> String {
        let words = value.trim();
        let lower = words.to_lowercase();
        let cut = ["acceptance criterion", "acceptance criteria", "ac"]
            .iter()
            .find(|prefix| {
                lower
                    .strip_prefix(**prefix)
                    .is_some_and(|rest| !rest.starts_with(|next: char| next.is_alphabetic()))
            })
            .map_or(0, |prefix| prefix.len());
        words[cut..]
            .trim_start_matches(|c: char| c.is_whitespace() || "#:._-".contains(c))
            .chars()
            .take(40)
            .collect::<String>()
            .trim()
            .to_string()
    }

    fn clipped(text: &str, limit: usize) -> String {
        text.trim().chars().take(limit).collect()
    }

    /// The table kept for the PR, as the card reads it, when it is of this ticket.
    fn earlier(ctx: &Ctx, key: &str, ticket: &str) -> Option<Value> {
        let kept: Value =
            serde_json::from_str(&keep::note_get(ctx.conn, CRITERIA, key).ok()??).ok()?;
        (kept["ticket"] == ticket).then_some(kept)
    }

    /// The criteria of the PR after this pass, from the file's `draft` over the earlier table, with each finding about a
    /// criterion partly met or missed made critical; none when nothing is to be kept (no ticket, or a pass on the text).
    /// Refused when the file breaks a rule, before anything is kept.
    pub fn next(
        ctx: &Ctx,
        key: &str,
        (ticket, head): (&str, &str),
        (draft, found): (Draft, &mut [Found]),
    ) -> Result<Option<Value>, Failure> {
        if ticket.is_empty() {
            return Ok(None);
        }
        let before = Self::earlier(ctx, key, ticket);
        let given: Vec<Row> = draft
            .acs
            .iter()
            .flatten()
            .map(Row::checked)
            .collect::<Result<_, _>>()?;
        let mut table = json!({"ticket": ticket, "head": head});
        let rows = match (&draft.from, &before) {
            (Some(heading), _) => {
                let heading = Self::clipped(heading, 80);
                if heading.is_empty() && !given.is_empty() {
                    return Err(refused(NONE));
                }
                let named = if draft.key.is_empty() {
                    ticket
                } else {
                    &draft.key
                };
                table["acs_from"] = json!(heading);
                table["acs_key"] = json!(Self::clipped(named, 40));
                if heading.is_empty() {
                    table["noCriteria"] = json!(true);
                } else {
                    table["acs_numbered"] = json!(draft.numbered);
                }
                given
            }
            (None, Some(kept)) => {
                let mut rows = Row::all_of(kept);
                for new in given {
                    match rows.iter_mut().find(|old| old.ac == new.ac) {
                        Some(old) => *old = new,
                        None => rows.push(new),
                    }
                }
                for name in ["acs_from", "acs_key", "acs_numbered", "noCriteria"] {
                    if !kept[name].is_null() {
                        table[name] = kept[name].clone();
                    }
                }
                rows
            }
            (None, None) => given,
        };
        Self::gaps(&rows, found)?;
        table["acs"] = json!(rows);
        Ok(Some(table))
    }

    /// Each finding about the code that names a criterion partly met or missed is critical; a gap with no such finding
    /// refuses the file.
    fn gaps(rows: &[Row], found: &mut [Found]) -> Result<(), Failure> {
        for gap in rows
            .iter()
            .filter(|row| GAPS.contains(&row.verdict.as_str()))
        {
            let mut named = false;
            for one in found
                .iter_mut()
                .filter(|one| one.area.is_empty() && Self::label(&one.ac) == gap.ac)
            {
                one.severity = "critical".into();
                named = true;
            }
            if !named {
                return Err(refused(format!(
                "AC {} is {}: add a finding about the code with \"ac\": \"{}\" (critical), or write its row again if this head meets it",
                gap.ac, gap.verdict, gap.ac
            )));
            }
        }
        Ok(())
    }

    /// Keep the table `next` made.
    pub fn keep_table(ctx: &mut Ctx, key: &str, table: &Value) -> Result<(), Failure> {
        keep::note_put(ctx.conn, CRITERIA, key, &table.to_string())
    }

    /// What `self-start` prints of the table a recheck keeps up to date: its rows, or that the ticket has none. Nothing
    /// when there is no table of this ticket (the pass reads the ticket) or the pass makes it again.
    pub fn start_lines(ctx: &Ctx, key: &str, ticket: &str, again: bool) -> Vec<String> {
        let Some(kept) = Self::earlier(ctx, key, ticket).filter(|_| !again) else {
            return Vec::new();
        };
        let at: String = kept["head"]
            .as_str()
            .unwrap_or_default()
            .chars()
            .take(7)
            .collect();
        if kept["noCriteria"] == true {
            let from = kept["acs_key"].as_str().unwrap_or(ticket);
            return vec![format!(
                "criteria: none in {from} or its parent, at {at}: review against the description"
            )];
        }
        let heading = kept["acs_from"]
            .as_str()
            .filter(|heading| !heading.is_empty())
            .map_or(String::new(), |heading| format!(" ({heading})"));
        let mut said = vec![format!(
        "criteria{heading}, at {at} (ac, verdict, what it asks): write again in \"acs\" only the rows the change touches; the others stay as they are, and so do \"acs_from\", \"acs_key\" and \"acs_numbered\": leave them out"
    )];
        said.extend(Row::all_of(&kept).iter().map(|row| {
            format!("  AC {} {} {}", row.ac, row.verdict, row.says)
                .trim_end()
                .to_string()
        }));
        said
    }
}
