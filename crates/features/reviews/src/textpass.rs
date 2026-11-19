//! The title and description a private review read, and the short pass when only they are edited afterwards
//! (`bin/myprs/textpass.py` is the reference). The pass keeps a short hash of the PR's title and description with the head
//! it read; a check that finds a PR still at that head, still reviewed, with other text marks the review out of date
//! ("title or description edited"). The next pass then reads the new text against the review it has: the code was read at
//! that head, so its findings stay as they are and the pass may add or settle findings about the text only. A push, or
//! a ticket or reference change as well, makes the next pass a full recheck, which reads the text too.
use prw_core::keep;
use prw_core::store::Connection;
use prw_core::wire::{refused, Failure};
use prw_pr::engine::{Ctx, PRIVATE};
use prw_pr::items::ItemRow;
use prw_pr::picture::Picture;
use serde_json::{json, Value};

use crate::findings::Found;
use crate::ticketprint::TicketPrint;

/// The note of what a private review read of the text: `{head, print}` (key: the PR).
const READ: &str = "text-read";
/// The note of the edit that marks the review out of date (key: the PR): the card's words.
pub const CHANGED: &str = "text-changed";
/// The note `self-start` leaves for `self-end` when this pass reads the text alone (key: the PR).
const START: &str = "text-start";
const SAID: &str = "title or description edited";
/// How much of the description `self-start` prints.
const LONGEST: usize = 6000;

pub const ONLY_TEXT: &str = "this pass reads only the title and description: each finding has \"where\" (\"description\" or \"title\"), never a file";

const LINE: &str = "pass: a short pass on the title and description: only they changed since the last review, at this same head. The code was reviewed at that head and its findings stay as they are (pr-watch keeps them). Read the new text against that review and check each claim it makes against the PR at that head: the tests it names (they exist and test what it says), the commits it names, the ticket's acceptance criteria it says are met, what it says the change does or risks. Read only what a claim needs: no skill, no review of the code. Every finding is about the title or description: \"where\" is \"description\" or \"title\", never a file; name each earlier one still there as its \"earlier\"; one the edit fixed is left out. No \"acs\": the criteria stay as they are.";

/// A pass that reads only the title and the description of a PR.
pub struct TextPass;

impl TextPass {
    fn print_of(picture: &Picture) -> String {
        TicketPrint::short_hash(&json!([picture.title, picture.description]))
    }

    /// The words of the edit that marks the review of `key`, if any.
    pub fn marked(conn: &Connection, key: &str) -> Option<String> {
        keep::Keep::on(conn).note_get(CHANGED, key).ok().flatten()
    }

    fn read_of(conn: &Connection, key: &str) -> Option<(String, String)> {
        let value = keep::Keep::on(conn)
            .note_get(READ, key)
            .ok()
            .flatten()
            .and_then(|text| serde_json::from_str::<Value>(&text).ok())?;
        Some((
            value["head"].as_str()?.to_string(),
            value["print"].as_str()?.to_string(),
        ))
    }

    /// At `self-start`: takes the print of the text the pass reads and clears the mark. Returns true when this pass reads
    /// the text alone: the review was marked for the text at the head it read, and nothing else changed (`other`: the
    /// ticket or a reference repo did).
    pub fn begin(ctx: &mut Ctx, key: &str, other: bool) -> Result<bool, Failure> {
        let picture = ctx.picture(key)?;
        let only = Self::marked(ctx.conn, key).is_some()
            && !other
            && Self::read_of(ctx.conn, key).is_some_and(|(head, _)| head == picture.head);
        keep::Keep::on(ctx.conn).note_del(CHANGED, key)?;
        keep::Keep::on(ctx.conn).note_del(START, key)?;
        let read = json!({"head": picture.head, "print": Self::print_of(&picture)});
        keep::Keep::on(ctx.conn).note_put(READ, key, &read.to_string())?;
        if only {
            keep::Keep::on(ctx.conn).note_put(START, key, "only")?;
        }
        Ok(only)
    }

    /// At `self-end`, before the findings are kept: whether this pass read the text alone. A findings file refused leaves
    /// it so, for the file that follows.
    pub fn only(ctx: &Ctx, key: &str) -> Result<bool, Failure> {
        Ok(keep::Keep::on(ctx.conn).note_get(START, key)?.is_some())
    }

    /// At `self-end`, once the findings are kept: the pass is over.
    pub fn finish(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        keep::Keep::on(ctx.conn).note_del(START, key)
    }

    /// A finding of a text pass is about the text: it names "title" or "description", never a file.
    pub fn check(found: &[Found]) -> Result<(), Failure> {
        if found
            .iter()
            .any(|one| !one.file.is_empty() || one.area.is_empty())
        {
            return Err(refused(ONLY_TEXT));
        }
        Ok(())
    }

    /// What `self-start` prints for a text pass, after the PR's head and ticket: the instruction, the new text and the
    /// findings (the code's, for reference; the text's, to settle).
    pub fn start_lines(ctx: &Ctx, key: &str, earlier: &[&ItemRow]) -> Result<String, Failure> {
        let picture = ctx.picture(key)?;
        let body = picture.description.replace("\r\n", "\n");
        let body = body.trim();
        let shown: String = body.chars().take(LONGEST).collect();
        let mut said = format!("{LINE}\ntitle: {}\n", picture.title);
        if shown.is_empty() {
            said.push_str("description: (empty)\n");
        } else {
            said.push_str(&format!("description:\n{shown}\n"));
        }
        if body.chars().count() > LONGEST {
            said.push_str(&format!(
                "… cut at {LONGEST} characters: gh pr view shows the rest\n"
            ));
        }
        let (mut text, mut code) = (Vec::new(), Vec::new());
        for row in earlier {
            let line = Found::line(ctx, key, row)?;
            if Found::detail(ctx, key, &row.item)?.area.is_empty() {
                code.push(line);
            } else {
                text.push(line);
            }
        }
        let head = &picture.head[..picture.head.len().min(7)];
        if code.is_empty() {
            said.push_str(&format!("the code, reviewed at {head}: no findings\n"));
        } else {
            said.push_str(&format!("the code, reviewed at {head}: its findings stay as they are (pr-watch keeps them; for reference, never name them):\n{}\n", code.join("\n")));
        }
        if text.is_empty() {
            said.push_str("earlier findings about the text: none\n");
        } else {
            said.push_str(&format!(
                "earlier findings about the text:\n{}\n",
                text.join("\n")
            ));
        }
        Ok(said)
    }

    /// Each check: a private review that read this PR's head and its text, and is still current, is marked when the text
    /// is another; the head is then no longer reviewed.
    pub fn watch(ctx: &mut Ctx) -> Result<(), Failure> {
        for (key, _) in keep::Keep::on(ctx.conn).notes(READ)? {
            let Some((head, print)) = Self::read_of(ctx.conn, &key) else {
                continue;
            };
            let Ok(picture) = ctx.picture(&key) else {
                continue;
            };
            let reviewed = keep::Keep::on(ctx.conn).note_get(PRIVATE, &key)?;
            if picture.head == head
                && reviewed.as_deref() == Some(head.as_str())
                && Self::marked(ctx.conn, &key).is_none()
                && Self::print_of(&picture) != print
            {
                keep::Keep::on(ctx.conn).note_put(CHANGED, &key, SAID)?;
                keep::Keep::on(ctx.conn).note_del(PRIVATE, &key)?;
                prw_core::log::action(&format!(
                "{key}: {SAID}: a short pass on the title and description goes in line at the next check"
            ));
            }
        }
        Ok(())
    }
}
