use prw_pr::engine::{Ctx, PrivateHead};
use prw_pr::items::ItemRow;
use prw_pr::picture::Picture;
use prw_store::keep;
use prw_store::store::Db;
use prw_types::failure::{refused, Failure};
use prw_types::outside::Outside;
use serde_json::{json, Value};
use std::fmt::Write as _;

use crate::findings::Found;
use crate::ticketprint::TicketPrint;

const READ: &str = "text-read";
pub const CHANGED: &str = "text-changed";
const START: &str = "text-start";
const STAGED: &str = "text-staged";
const SAID: &str = "title or description edited";
const LONGEST: usize = 6000;

pub const ONLY_TEXT: &str = "this pass reads only the title and description: each finding has \"where\" (\"description\" or \"title\"), never a file";

const LINE: &str = "pass: a short pass on the title and description: only they changed since the last review, at this same head. The code was reviewed at that head and its findings stay as they are (pr-watch keeps them). Read the new text against that review and check each claim it makes against the PR at that head: the tests it names (they exist and test what it says), the commits it names, the ticket's acceptance criteria it says are met, what it says the change does or risks. Read only what a claim needs: no skill, no review of the code. Every finding is about the title or description: \"where\" is \"description\" or \"title\", never a file; name each earlier one still there as its \"earlier\"; one the edit fixed is left out. No \"acs\": the criteria stay as they are.";

pub struct TextPass;

impl TextPass {
    fn print_of(picture: &Picture) -> String {
        TicketPrint::short_hash(&json!([picture.title, picture.description]))
    }

    pub fn marked(conn: &Db, key: &str) -> Option<String> {
        keep::Keep::on(conn).note_get(CHANGED, key).ok().flatten()
    }

    fn read_of(conn: &Db, key: &str) -> Option<(String, String)> {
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

    pub fn text_only(conn: &Db, key: &str, head: &str, other: bool) -> bool {
        Self::marked(conn, key).is_some()
            && !other
            && Self::read_of(conn, key).is_some_and(|(read, _)| read == head)
    }

    pub fn begin(ctx: &mut Ctx, key: &str, other: bool) -> Result<bool, Failure> {
        let picture = ctx.picture(key)?;
        let only = Self::text_only(ctx.conn, key, picture.head_str(), other);
        keep::Keep::on(ctx.conn).note_del(START, key)?;
        let read = json!({"head": picture.head_str(), "print": Self::print_of(&picture)});
        keep::Keep::on(ctx.conn).note_put(STAGED, key, &read.to_string())?;
        if only {
            keep::Keep::on(ctx.conn).note_put(START, key, "only")?;
        }
        Ok(only)
    }

    pub fn only(ctx: &Ctx, key: &str) -> Result<bool, Failure> {
        Ok(keep::Keep::on(ctx.conn).note_get(START, key)?.is_some())
    }

    pub fn finish(ctx: &mut Ctx, key: &str) -> Result<(), Failure> {
        if let Some(staged) = keep::Keep::on(ctx.conn).note_get(STAGED, key)? {
            keep::Keep::on(ctx.conn).note_put(READ, key, &staged)?;
        }
        keep::Keep::on(ctx.conn).note_del(CHANGED, key)?;
        keep::Keep::on(ctx.conn).note_del(START, key)?;
        keep::Keep::on(ctx.conn).note_del(STAGED, key)
    }

    pub fn check(found: &[Found]) -> Result<(), Failure> {
        if found
            .iter()
            .any(|one| !one.file.is_empty() || one.area.is_empty())
        {
            return Err(refused(ONLY_TEXT));
        }
        Ok(())
    }

    pub fn start_lines(ctx: &Ctx, key: &str, earlier: &[&ItemRow]) -> Result<String, Failure> {
        let picture = ctx.picture(key)?;
        let body = picture.description.replace("\r\n", "\n");
        let body = body.trim();
        let shown: String = body.chars().take(LONGEST).collect();
        let mut said = format!(
            "{LINE}\ntitle: {}\n",
            Outside::wrap("PR title", None, &picture.title)
        );
        if shown.is_empty() {
            said.push_str("description: (empty)\n");
        } else {
            let _ = writeln!(
                said,
                "description:\n{}",
                Outside::wrap("PR description", None, &shown)
            );
        }
        if body.chars().count() > LONGEST {
            let _ = writeln!(
                said,
                "… cut at {LONGEST} characters: `pr-watch read pr <repo> <pr>` shows the rest"
            );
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
        let head = &picture.head_str()[..picture.head_str().len().min(7)];
        if code.is_empty() {
            let _ = writeln!(said, "the code, reviewed at {head}: no findings");
        } else {
            let _ = writeln!(said, "the code, reviewed at {head}: its findings stay as they are (pr-watch keeps them; for reference, never name them):\n{}", code.join("\n"));
        }
        if text.is_empty() {
            said.push_str("earlier findings about the text: none\n");
        } else {
            let _ = writeln!(
                said,
                "earlier findings about the text:\n{}",
                text.join("\n")
            );
        }
        Ok(said)
    }

    pub fn watch(ctx: &mut Ctx) -> Result<(), Failure> {
        for (key, _) in keep::Keep::on(ctx.conn).notes(READ)? {
            let Some((head, print)) = Self::read_of(ctx.conn, &key) else {
                continue;
            };
            let Ok(picture) = ctx.picture(&key) else {
                continue;
            };
            let reviewed = PrivateHead::get(ctx.conn, &key)?;
            if picture.head_str() == head
                && reviewed.as_deref() == Some(head.as_str())
                && Self::marked(ctx.conn, &key).is_none()
                && Self::print_of(&picture) != print
            {
                keep::Keep::on(ctx.conn).note_put(CHANGED, &key, SAID)?;
                PrivateHead::clear(ctx.conn, &key)?;
                prw_core::log::action(&format!(
                "{key}: {SAID}: a short pass on the title and description goes in line at the next check"
            ));
            }
        }
        Ok(())
    }
}
