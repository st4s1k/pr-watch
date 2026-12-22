use prw_core::sessions::Sessions;
use prw_sessions::sender::{Sender, Sent};
use prw_sessions::wait::Wait;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

use prw_core::lent::{self, Lent};
use prw_core::log::{self, OrLog};
use prw_core::state::State;
use prw_pr::engine::Ctx;
use prw_pr::item::Item;
use prw_pr::items::ItemRow;
use prw_pr::moves::{Moves, WHAT};
use prw_pr::request::PullRequest;
use prw_store::keep;
use prw_store::shell::{Shell, ShellError};
use prw_types::failure::Failure;

use crate::press::Press;
use crate::rules::hand::{HandAction, HandChangeSnap, HandRule};
use crate::rules::settled::SettledRule;
use crate::tell::{Listener, Tell};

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
        let pr_open = pr.is_open();
        let pr_state = pr.state();
        let pr_version = pr.version();
        let pr_state_word = ctx.word(&pr.kept().state);
        let mut next_picture = ctx.picture(&key)?;
        next_picture.handed = next_picture.handed.max(1);
        let moved_to = pr.moved_by(&next_picture);
        let existing_changes = keep::Keep::on(ctx.conn)
            .items_of(&key)?
            .iter()
            .filter(|(_, kind)| kind == "change")
            .count();
        let open_findings: Vec<String> = ItemRow::list(ctx, &key)?
            .into_iter()
            .filter(|row| {
                row.kind == "finding" && SettledRule::is_open_finding(Item::parse(&row.state))
            })
            .map(|row| row.item)
            .collect();
        let (decision, mut out) = HandRule::decide_change(
            &HandChangeSnap {
                key: key.clone(),
                shown: pr_key.shown(),
                pr_open,
                pr_state,
                pr_version,
                pr_state_word,
                moved_to,
                existing_changes,
                open_findings,
                what: what.to_string(),
                why: why.map(str::to_string),
                finding: finding.map(str::to_string),
                by: by.to_string(),
                now: ctx.now,
            },
            ctx.table()?,
        )?;
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &decision.changes)
        .map_err(ShellError::into_failure)?;
        for action in decision.actions {
            match action {
                HandAction::ReplaceOlder { id } => {
                    Moves::of(&key).replace_older(ctx, &id)?;
                }
                HandAction::Lend => {
                    out += &Self::lend(ctx, state_dir, pr_key)?;
                }
                HandAction::NotifySession { id, text } => {
                    out += &self.notify(ctx, &key, &id, &text)?;
                }
            }
        }
        Ok(out)
    }

    fn notify(&self, ctx: &Ctx, key: &str, id: &str, text: &str) -> Result<String, Failure> {
        let wait = match Tell::listener(ctx.conn, key) {
            Ok(Listener::Nobody) => return Ok(String::new()),
            Ok(Listener::Stopped(session)) => {
                return Ok(format!(
                "{} is not told: telling it about this PR is stopped. {id} waits on the card.\n",
                session.id
            ))
            }
            Ok(Listener::Hears(session)) => {
                match Sender::new(self.state_dir, self.sessions).send(&session, text) {
                    Ok(Sent::NotNow(wait)) => wait,
                    sent => {
                        sent.or_log("notify fix session");
                        return Ok(String::new());
                    }
                }
            }
            Err(why) => {
                log::action(&format!("{key}: its session was not read: {why}"));
                Wait::Unread
            }
        };
        Press::hold(ctx.conn, key, id)?;
        Ok(format!("The fix session {wait}: it hears this after.\n"))
    }

    pub(crate) fn lend(ctx: &Ctx, state_dir: &StateDir, pr: &PrKey) -> Result<String, Failure> {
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
        let saved = Lent::new(state_dir).set(&key, &state_dir.pr_worktree(pr), &commands);
        Ok(saved.err().map_or_else(String::new, |why| {
            let line = format!("{key}: the lending of the commands could not be saved ({why})");
            log::action(&line);
            line + "\n"
        }))
    }
}

#[cfg(test)]
#[path = "tests/hand.rs"]
mod tests;
