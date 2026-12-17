use prw_core::sessions::Sessions;
use prw_sessions::sender::Sender;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

use prw_core::lent::{self, Lent};
use prw_core::log::OrLog;
use prw_core::table::Who;
use prw_pr::engine::Ctx;
use prw_pr::item::ItemEvent;
use prw_pr::items::{PrItem, OPEN_FINDING};
use prw_pr::moves::{Moves, WHAT};
use prw_pr::request::PullRequest;
use prw_store::keep;
use prw_types::clock;
use prw_types::failure::{refused, Failure};
use serde_json::json;

use crate::tell::Tell;
use prw_pr::items::ItemRow;

pub(crate) const RIDES: &str = "rides";

pub struct Hand<'a> {
    pub state_dir: &'a StateDir,
    pub sessions: &'a dyn Sessions,
}

impl Hand<'_> {
    pub fn change(
        &self,
        ctx: &mut Ctx,
        pr_key: &PrKey,
        what: &str,
        why: Option<&str>,
        finding: Option<&str>,
        by: &str,
    ) -> Result<String, Failure> {
        let state_dir = self.state_dir;
        let key = pr_key.to_string();
        let pr = PullRequest::load(ctx, &key)?;
        if !pr.is_open() {
            return Err(refused(format!(
                "{key} is {}: nothing to change",
                ctx.word(&pr.kept().state)
            )));
        }
        if let Some(finding) = finding {
            let open: Vec<String> = ItemRow::list(ctx, &key)?
                .into_iter()
                .filter(|row| row.kind == "finding" && OPEN_FINDING.contains(&row.state.as_str()))
                .map(|row| row.item)
                .collect();
            if !open.contains(&finding.to_string()) {
                return Err(refused(format!(
                    "{}: no open finding {finding}; its open findings: {}",
                    pr_key.shown(),
                    if open.is_empty() {
                        "none".into()
                    } else {
                        open.join(", ")
                    }
                )));
            }
        }
        let id = format!(
            "h{}",
            keep::Keep::on(ctx.conn)
                .items_of(&key)?
                .iter()
                .filter(|(_, kind)| kind == "change")
                .count()
                + 1
        );
        keep::Keep::on(ctx.conn).put_item(&key, &id, "change")?;
        PrItem::of(&key, &id)
            .machine(ctx.conn)?
            .advance(ItemEvent::Found, Who::App)
            .why(what)
            .send(ctx.conn, ctx.reg, ctx.now)?;
        keep::Keep::on(ctx.conn).note_put(WHAT, &format!("{key}/{id}"), what)?;
        let why = why.map(|why| why.split_whitespace().collect::<Vec<_>>().join(" "));
        let detail = json!({"what": what, "why": why, "by": by, "at": clock::stamp(ctx.now), "finding": finding});
        PrItem::of(&key, &id).set_detail(ctx.conn, &detail.to_string())?;
        if let Some(finding) = finding {
            keep::Keep::on(ctx.conn).note_put(RIDES, &format!("{key}/{id}"), finding)?;
        }
        Moves::of(&key).replace_older(ctx, &id)?;
        Self::lend(ctx, state_dir, pr_key)?;
        let picture = ctx.picture(&key)?;
        if let Some(to) = pr.moved_by(&picture) {
            pr.enter(ctx, to, Who::App, "a change was handed")?;
        }
        if let Some(session) = Tell::holder(ctx.conn, &key) {
            let with = finding.map_or(String::new(), |finding| format!(" with {finding}"));
            let why = why.as_deref().filter(|why| !why.is_empty());
            let why = why.map_or(String::new(), |why| format!(" ({why})"));
            let text = format!("PR Watch: {key}: a change is handed to you, {id}{with}{why}: {what}. Make it, then run `ticket-workflow settled <repo> <pr> {id} fixed` (staged), or `no-code` when nothing is staged.");
            Sender::new(state_dir, self.sessions)
                .send(&session, &text)
                .or_log("notify fix session");
        }
        let with = finding.map_or(String::new(), |finding| format!(" · with {finding}"));
        Ok(format!("{key}: {id} handed to the fix session{with}\n"))
    }

    pub(crate) fn lend(ctx: &Ctx, state_dir: &StateDir, pr: &PrKey) -> Result<(), Failure> {
        let key = pr.to_string();
        let mut commands: Vec<Vec<String>> = Vec::new();
        for row in ItemRow::list(ctx, &key)?
            .iter()
            .filter(|row| row.kind == "change" && row.state == "open")
        {
            let what = keep::Keep::on(ctx.conn)
                .note_get(WHAT, &format!("{key}/{}", row.item))?
                .unwrap_or_default();
            for words in lent::wanted(&what) {
                if !commands.contains(&words) {
                    commands.push(words);
                }
            }
        }
        Lent::new(state_dir)
            .set(&key, &state_dir.pr_worktree(pr), &commands)
            .map_err(|why| {
                refused(format!(
                    "{key}: the lending of the commands could not be saved ({why})"
                ))
            })
    }
}
