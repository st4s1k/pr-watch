use std::path::Path;

use prw_core::git::Git;
use prw_core::state::State;
use prw_pr::debate::Debate;
use prw_pr::engine::Ctx;
use prw_pr::item::Item;
use prw_pr::items::{ItemRow, PrItem};
use prw_pr::pr::Pr;
use prw_pr::request::PullRequest;
use prw_pr::rules::items::{ItemsRule as PrItemsRule, OwnerSnap};
use prw_push::fixsession::FixSession;
use prw_push::nopush::PushedHead;
use prw_push::predit::Edited;
use prw_push::reply::LocalPath;
use prw_push::reword::Reword;
use prw_sessions::owner::Owner;
use prw_store::keep;
use prw_store::shell::{Shell, ShellError};
use prw_types::failure::{refused, usage, Failure};
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

use crate::ask::Ask;
use crate::comments::Comments;
use crate::finding::Finding;
use crate::hand::{Hand, RIDES};
use crate::items::Items;
use crate::messageasks::ASK_SEEN;
use crate::promise::Promise;
use crate::rules::settled::{
    CommitMessageSnap, RiderSnap, SettleAction, SettleItemSnap, SettleThreadSnap, SettledRule,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Fixed,
    NoCode,
    NoChange,
    NotMine,
}

impl Outcome {
    pub fn parse(word: &str) -> Result<Self, Failure> {
        match word {
            "fixed" => Ok(Self::Fixed),
            "no-code" => Ok(Self::NoCode),
            "no-change" => Ok(Self::NoChange),
            "not-mine" => Ok(Self::NotMine),
            _ => Err(refused(format!(
                "{word} is not an outcome: fixed, no-code, no-change, not-mine"
            ))),
        }
    }

    fn word(self) -> &'static str {
        match self {
            Self::Fixed => "fixed",
            Self::NoCode => "no-code",
            Self::NoChange => "no-change",
            Self::NotMine => "not-mine",
        }
    }
}

#[derive(Clone, Copy)]
pub enum Place<'a> {
    Folder(Option<&'a str>),
    Diff(&'a str),
}

impl Place<'_> {
    fn of(folder: Option<&str>) -> Result<String, Failure> {
        let there = match folder {
            Some(folder) => Path::new(folder).to_path_buf(),
            None => std::env::current_dir().unwrap_or_default(),
        };
        if there.join(".git").exists() {
            Ok(there.display().to_string())
        } else {
            Err(refused(format!(
                "say where the fix is: {} is no worktree (--folder <path>)",
                there.display()
            )))
        }
    }

    fn staged(folder: &str, git: &dyn Git) -> Result<(), Failure> {
        let staged = git
            .staged(Path::new(folder))
            .map_err(|why| refused(prw_core::git::said(why)))?;
        if !staged {
            return Err(refused(format!(
                "nothing is staged in {folder}: `git add` the fix first ({})",
                prw_push::nopush::NO_STAGE
            )));
        }
        Ok(())
    }

    fn there(self) -> Result<String, Failure> {
        match self {
            Place::Folder(folder) => Self::of(folder),
            Place::Diff(file) if Path::new(file).is_file() => Ok(file.into()),
            Place::Diff(file) => Err(refused(format!(
                "say where the fix is: {file} is no diff file (--diff <file>)"
            ))),
        }
    }

    fn in_head(self, ctx: &Ctx, key: &str, git: &dyn Git) -> Result<bool, Failure> {
        match self {
            Place::Folder(_) => {
                let there = self.there()?;
                PushedHead { key, git }.holds(ctx, Path::new(&there))
            }
            Place::Diff(_) => Ok(false),
        }
    }

    fn holds_work(self, git: &dyn Git) -> Result<bool, Failure> {
        match self {
            Place::Folder(_) => match self.there() {
                Ok(folder) => git
                    .staged(Path::new(&folder))
                    .map_err(|why| refused(prw_core::git::said(why))),
                Err(_) => Ok(false),
            },
            Place::Diff(_) => Ok(self.there().is_ok()),
        }
    }

    fn at(self, git: &dyn Git) -> Result<String, Failure> {
        let at = self.there()?;
        if matches!(self, Place::Folder(_)) {
            Self::staged(&at, git)?;
        }
        Ok(at)
    }
}

pub struct Close<'a> {
    pub outcome: Outcome,
    pub why: &'a str,
    pub reply: Option<&'a str>,
    pub message: Option<&'a str>,
    pub place: Place<'a>,
    pub git: &'a dyn Git,
    pub words_missing: bool,
}

type Done<'a> = (&'a mut bool, &'a mut Vec<String>);

struct Of<'a, 'c> {
    key: &'a str,
    job: &'a str,
    state_dir: &'a StateDir,
    pr: &'a PrKey,
    close: &'c Close<'c>,
}

impl Close<'_> {
    pub fn settle(
        &self,
        ctx: &mut Ctx,
        state_dir: &StateDir,
        pr: &PrKey,
        ids: &str,
    ) -> Result<String, Failure> {
        let close = self;
        let key = pr.to_string();
        let asked = Self::asked_ids(ctx, &key, ids)?;
        SettledRule::validate_request(
            close.outcome,
            close.why,
            asked.is_empty(),
            close.message.is_some(),
            close.words_missing && Self::ready_with_ticket(ctx, &key),
            &key,
        )?;
        let of = Of {
            key: &key,
            job: &PullRequest::load(ctx, &key)?.into_kept().job,
            state_dir,
            pr,
            close,
        };
        if let Some(text) = close.message {
            of.fix_job(ctx)?;
            Reword(&key).keep(ctx, text)?;
        }
        let mut lines = String::new();
        let mut edit_used = false;
        let mut riders: Vec<String> = Vec::new();
        for id in &asked {
            if riders.contains(id) {
                continue;
            }
            lines += &match Comments::named_thread(ctx, &key, id)? {
                Some(thread) => of.on_thread(ctx, &thread)?,
                None => of.on_item(ctx, id, (&mut edit_used, &mut riders))?,
            };
        }
        if edit_used {
            Edited(&key).used(ctx.conn);
        }
        Ok(lines)
    }

    fn ready_with_ticket(ctx: &Ctx, key: &str) -> bool {
        PullRequest::is_open_at(ctx, key)
            && ctx
                .picture(key)
                .is_ok_and(|pic| pic.mine && !pic.flags.draft && pic.ticket.is_some())
    }

    fn asked_ids(ctx: &Ctx, key: &str, ids: &str) -> Result<Vec<String>, Failure> {
        if ids == "all" {
            return Ok(ItemRow::list(ctx, key)?
                .into_iter()
                .filter(Items::closable)
                .map(|row| row.item)
                .collect());
        }
        let mut named: Vec<String> = Vec::new();
        for id in ids.split(',') {
            let known = Comments::named_thread(ctx, key, id)?.is_some()
                || Items::item(ctx, key, id)?.is_some();
            if !known {
                return Err(refused(format!("{key} has no open {id}")));
            }
            if !named.iter().any(|seen| seen == id) {
                named.push(id.to_string());
            }
        }
        Ok(named)
    }
}

impl Of<'_, '_> {
    fn fix_job(&self, ctx: &mut Ctx) -> Result<String, Failure> {
        FixSession(self.key).takes(
            ctx,
            &[Pr::ChecksRunning, Pr::WaitsForApproval, Pr::ReadyToMerge],
        )?;
        let kept = PullRequest::load(ctx, self.key)?.into_kept();
        if kept.job.starts_with("fix-") {
            return Ok(kept.job);
        }
        let held = ctx.picture(self.key).ok().and_then(|picture| {
            Owner::of(
                self.key,
                picture.ticket.as_ref(),
                &picture.branch,
                Some(self.close.git),
            )
            .nothing_to(ctx.conn, self.state_dir, "settle")
        });
        Err(refused(held.unwrap_or_else(|| {
            format!(
                "no fix job runs on {}: it is {}",
                self.key,
                ctx.word(&kept.state)
            )
        })))
    }

    fn message_moved(&self, ctx: &Ctx, thread: &prw_pr::picture::Thread) -> Result<bool, Failure> {
        let Close { place, git, .. } = *self.close;
        let seen =
            keep::Keep::on(ctx.conn).note_get(ASK_SEEN, &format!("{}/{}", self.key, thread.id))?;
        let Some(seen) = seen else {
            return Ok(false);
        };
        let head = place
            .there()
            .ok()
            .and_then(|folder| git.message(Path::new(&folder), "HEAD").ok());
        Ok(head.is_some_and(|head| head != seen))
    }

    fn on_thread(
        &self,
        ctx: &mut Ctx,
        thread: &prw_pr::picture::Thread,
    ) -> Result<String, Failure> {
        let Close {
            outcome,
            why,
            reply,
            place,
            ..
        } = *self.close;
        let reworded = Reword(self.key).kept(ctx)?.is_some();
        let about_message = Ask::about_message(thread);
        let message_moved = if outcome == Outcome::Fixed && about_message && !reworded {
            self.message_moved(ctx, thread)?
        } else {
            false
        };
        let word = SettledRule::thread_word(&SettleThreadSnap {
            thread_id: thread.id.clone(),
            outcome,
            has_reply: reply.is_some(),
            commit_message: CommitMessageSnap {
                about: about_message,
                reworded,
                moved: message_moved,
            },
        })?;
        if outcome == Outcome::Fixed {
            place.there()?;
        }
        LocalPath::refuse(reply)?;
        Promise::kept_to(reply, || Ok(reworded || place.holds_work(self.close.git)?))?;
        let posted = Comments::say(ctx, self.state_dir, self.key, thread, word, why, reply)?;
        prw_core::log::action(&format!(
            "{}: {} settled {} by session:{} ({})",
            self.key,
            thread.id,
            outcome.word(),
            self.job,
            Items::cut(why)
        ));
        Ok(format!("{}: {} {word}, {posted}\n", self.key, thread.id))
    }

    fn on_item(
        &self,
        ctx: &mut Ctx,
        id: &str,
        (edit_used, riders): Done,
    ) -> Result<String, Failure> {
        if self.close.reply.is_some() {
            return Err(usage("--reply is for a comment: an item has no draft"));
        }
        let key = self.key;
        let row =
            Items::item(ctx, key, id)?.ok_or_else(|| refused(format!("{key} has no open {id}")))?;
        let job = if self.close.outcome == Outcome::NoChange && row.kind == "check" {
            self.job.to_string()
        } else {
            self.fix_job(ctx)?
        };
        let (snap, at) = self.item_snap(ctx, &row, &job)?;
        let (decision, line) = SettledRule::decide_item(
            &snap,
            self.close.outcome,
            &self.item_why(ctx, &row)?,
            &job,
            at.as_deref(),
            ctx.now,
        )?;
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &decision.changes)
        .map_err(ShellError::into_failure)?;
        for action in decision.actions {
            match action {
                SettleAction::EditUsed => *edit_used = true,
                SettleAction::ClosedRider(rid) => riders.push(rid),
            }
        }
        let skip_lend = self.close.outcome == Outcome::NoChange
            && (row.kind == "check" || (row.kind != "change" && snap.debate_to_you.is_some()));
        if !skip_lend {
            self.lend_if_change(ctx, &row)?;
        }
        Ok(format!("{key}: {line}\n"))
    }

    fn item_why(&self, ctx: &Ctx, row: &ItemRow) -> Result<String, Failure> {
        if row.state == "your_call" {
            Ok(PrItem::of(self.key, &row.item)
                .said(ctx.conn)?
                .unwrap_or_default())
        } else {
            Ok(self.close.why.to_string())
        }
    }

    fn refuse_owner(&self, ctx: &Ctx, item: &str, job: &str) -> Result<(), Failure> {
        let kept_pr = PullRequest::load(ctx, self.key)?.into_kept();
        let owners = keep::Keep::on(ctx.conn).item_owners(item)?;
        PrItemsRule::refuse_another_owner(&OwnerSnap {
            pr: self.key,
            item,
            state_word: &ctx.word(&kept_pr.state),
            kept_job: &kept_pr.job,
            yours: false,
            job,
            item_owners: &owners,
        })
    }

    fn item_snap(
        &self,
        ctx: &mut Ctx,
        row: &ItemRow,
        job: &str,
    ) -> Result<(SettleItemSnap, Option<String>), Failure> {
        let key = self.key;
        let id = row.item.as_str();
        let at = if self.close.outcome == Outcome::Fixed {
            let Close {
                place,
                git,
                message,
                ..
            } = *self.close;
            Some(
                if message.is_some() || (row.state == "agreed" && place.in_head(ctx, key, git)?) {
                    place.there()?
                } else {
                    place.at(git)?
                },
            )
        } else {
            None
        };
        if self.close.outcome != Outcome::NoChange || row.kind != "check" {
            self.refuse_owner(ctx, id, job)?;
        }
        let state = Item::parse(&row.state);
        let rider = if row.kind == "change" {
            keep::Keep::on(ctx.conn)
                .note_get(RIDES, &format!("{key}/{id}"))?
                .and_then(|rid| {
                    ItemRow::list(ctx, key)
                        .ok()?
                        .into_iter()
                        .find(|r| r.item == rid)
                        .map(|r| RiderSnap {
                            id: r.item,
                            state: Item::parse(&r.state),
                            version: r.version,
                        })
                })
        } else {
            None
        };
        if matches!(self.close.outcome, Outcome::Fixed | Outcome::NoCode) {
            if let Some(r) = rider
                .as_ref()
                .filter(|r| SettledRule::is_answerable(r.state))
            {
                self.refuse_owner(ctx, &r.id, job)?;
            }
        }
        let debate_to_you = if self.close.outcome == Outcome::NoChange
            && row.kind != "check"
            && row.kind != "change"
            && SettledRule::is_closable(state)
        {
            Debate::of(key).answered(
                ctx,
                id,
                &row.state,
                prw_core::table::Who::Session(job),
                job,
            )?
        } else {
            None
        };
        Ok((
            SettleItemSnap {
                key: key.to_string(),
                id: row.item.clone(),
                kind: row.kind.clone(),
                state,
                word: row.word.clone(),
                version: row.version,
                about_description: row.kind != "change" && Finding::about_description(ctx, key, id),
                edited_kept: Edited(key).is_kept(ctx.conn),
                debate_to_you,
                rider,
            },
            at,
        ))
    }

    fn lend_if_change(&self, ctx: &Ctx, row: &ItemRow) -> Result<(), Failure> {
        if row.kind == "change" {
            Hand::lend(ctx, self.state_dir, self.pr)?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/settled.rs"]
mod tests;
