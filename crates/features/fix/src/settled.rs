use std::fmt::Write as _;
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
use prw_store::store::Db;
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

struct Closed {
    line: String,
    actions: Vec<SettleAction>,
}

#[derive(Default)]
struct Settled {
    lines: String,
    rider_lines: String,
    ids: Vec<String>,
    edit_used: bool,
}

impl Settled {
    fn add(&mut self, key: &str, id: &str, closed: Closed) {
        self.lines += &closed.line;
        self.ids.push(id.to_string());
        for action in closed.actions {
            match action {
                SettleAction::EditUsed => self.edit_used = true,
                SettleAction::ClosedRider(rider) => {
                    let _ = writeln!(self.rider_lines, "{key}: {rider} closed with {id}");
                    self.ids.push(rider);
                }
            }
        }
    }

    fn stopped(&self, why: Failure, asked: &[String]) -> Failure {
        if self.ids.is_empty() {
            return why;
        }
        let left: Vec<&str> = asked
            .iter()
            .filter(|id| !self.ids.contains(id))
            .map(String::as_str)
            .collect();
        Failure {
            line: format!(
                "{}\nDone before it: {}{}Not done: {}. Say the word again for these only.",
                why.line,
                self.lines,
                self.rider_lines,
                left.join(", ")
            ),
            ..why
        }
    }
}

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
        let mut settled = Settled::default();
        let ended = of.each(ctx, &asked, &mut settled);
        if settled.edit_used {
            Edited(&key).used(ctx.conn);
        }
        match ended {
            Ok(()) => Ok(settled.lines),
            Err(why) => Err(settled.stopped(why, &asked)),
        }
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
    fn each(&self, ctx: &mut Ctx, asked: &[String], settled: &mut Settled) -> Result<(), Failure> {
        for id in asked {
            if settled.ids.contains(id) {
                continue;
            }
            let closed = match Comments::named_thread(ctx, self.key, id)? {
                Some(thread) => self.on_thread(ctx, &thread)?,
                None => self.on_item(ctx, id)?,
            };
            settled.add(self.key, id, closed);
        }
        Ok(())
    }

    fn fix_job(&self, ctx: &mut Ctx) -> Result<String, Failure> {
        FixSession(self.key).takes(
            ctx,
            &[Pr::ChecksRunning, Pr::WaitsForApproval, Pr::ReadyToMerge],
        )?;
        let kept = PullRequest::load(ctx, self.key)?.into_kept();
        if kept.job.starts_with("fix-") {
            return Ok(kept.job);
        }
        let held = match ctx.picture(self.key) {
            Ok(picture) => Owner::of(
                self.key,
                picture.ticket.as_ref(),
                &picture.branch,
                Some(self.close.git),
            )
            .nothing_to(ctx.conn, self.state_dir, "settle"),
            Err(_) => Ok(None),
        };
        Err(FixSession(self.key).no_job(held, &ctx.word(&kept.state)))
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
    ) -> Result<Closed, Failure> {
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
        Ok(Closed {
            line: format!("{}: {} {word}, {posted}\n", self.key, thread.id),
            actions: Vec::new(),
        })
    }

    fn on_item(&self, ctx: &mut Ctx, id: &str) -> Result<Closed, Failure> {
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
        let at = self.fixed_at(ctx, &row)?;
        Db::write_step_in(
            ctx,
            |ctx| ctx.conn,
            |ctx| self.close_item(ctx, &row, &job, at.as_deref()),
        )
    }

    fn close_item(
        &self,
        ctx: &mut Ctx,
        row: &ItemRow,
        job: &str,
        at: Option<&str>,
    ) -> Result<Closed, Failure> {
        let snap = self.item_snap(ctx, row, job)?;
        let (decision, line) =
            SettledRule::decide_item(&snap, self.close.outcome, self.close.why, job, at, ctx.now)?;
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &decision.changes)
        .map_err(ShellError::into_failure)?;
        let skip_lend = self.close.outcome == Outcome::NoChange
            && (row.kind == "check" || (row.kind != "change" && snap.debate_to_you.is_some()));
        if !skip_lend {
            self.lend_if_change(ctx, row)?;
        }
        Ok(Closed {
            line: format!("{}: {line}\n", self.key),
            actions: decision.actions,
        })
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

    fn fixed_at(&self, ctx: &Ctx, row: &ItemRow) -> Result<Option<String>, Failure> {
        let Close {
            outcome,
            place,
            git,
            message,
            ..
        } = *self.close;
        if outcome != Outcome::Fixed {
            return Ok(None);
        }
        let needs_no_stage =
            message.is_some() || (row.state == "agreed" && place.in_head(ctx, self.key, git)?);
        if needs_no_stage {
            place.there().map(Some)
        } else {
            place.at(git).map(Some)
        }
    }

    fn item_snap(
        &self,
        ctx: &mut Ctx,
        row: &ItemRow,
        job: &str,
    ) -> Result<SettleItemSnap, Failure> {
        let key = self.key;
        let id = row.item.as_str();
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
        let said = if state == Some(Item::YourCall) {
            PrItem::of(key, id).said(ctx.conn)?.unwrap_or_default()
        } else {
            String::new()
        };
        Ok(SettleItemSnap {
            key: key.to_string(),
            id: row.item.clone(),
            kind: row.kind.clone(),
            state,
            word: row.word.clone(),
            version: row.version,
            about_description: row.kind != "change" && Finding::about_description(ctx, key, id),
            edited_kept: Edited(key).is_kept(ctx.conn),
            debate_to_you,
            said,
            rider,
        })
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
