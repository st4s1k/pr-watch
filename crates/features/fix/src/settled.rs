//! `prw settled <repo> <pr> <id> <outcome> ["<why>"]`: the fix session closes each item and each teammate's comment
//! with one of four outcomes. Each outcome uses the moves an item already has, so the log names it.
use std::path::Path;

use prw_core::git::Git;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use prw_core::table::Who;
use prw_core::wire::{refused, usage, Failure};
use prw_core::{clock, keep};
use prw_pr::debate::Debate;
use prw_pr::engine::Ctx;
use prw_pr::item::ItemEvent;
use prw_pr::items::{ItemRow, PrItem, FIXED_AT, SAID};
use prw_pr::request::PullRequest;
use prw_push::nopush::PushedHead;
use prw_push::predit::Edited;
use prw_sessions::owner::Owner;

use crate::comments::Comments;
use crate::finding::Finding;
use crate::hand::{Hand, RIDES};
use crate::items::{Items, ANSWERABLE, SAID_AT};

/// What a refusal says to a session whose fix needs no staging: the review agreed, and the head has it already.
const IN_HEAD: &str =
    "its fix already in the pushed head: `prw settled <id> fixed` with nothing staged";

/// How the fix session closes an item.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// The fix is staged.
    Fixed,
    /// Done with no code in the commit (a description edit, a reply redrafted).
    NoCode,
    /// Kept as it is: a change is left as is, a finding is disputed.
    NoChange,
    /// Not for this PR.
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

/// Where a fix is, as the session says it: the worktree it made it in, or a diff file of it.
#[derive(Clone, Copy)]
pub enum Place<'a> {
    Folder(Option<&'a str>),
    Diff(&'a str),
}

impl Place<'_> {
    /// Where a fix is: the folder named, else the folder the word runs in. It must be a worktree.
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

    /// A fix of code is staged in `folder` (a worktree): the mark "fixed locally" waits for it.
    fn staged(folder: &str) -> Result<(), Failure> {
        let git = Git::find().map_err(usage)?;
        if git
            .run(Path::new(folder), &["diff", "--cached", "--quiet"])
            .is_ok()
        {
            return Err(refused(format!(
                "nothing is staged in {folder}: `git add` the fix first ({})",
                prw_push::nopush::NO_STAGE
            )));
        }
        Ok(())
    }

    /// The place exists (a worktree, or a diff file).
    fn there(self) -> Result<String, Failure> {
        match self {
            Place::Folder(folder) => Self::of(folder),
            Place::Diff(file) if Path::new(file).is_file() => Ok(file.into()),
            Place::Diff(file) => Err(refused(format!(
                "say where the fix is: {file} is no diff file (--diff <file>)"
            ))),
        }
    }

    /// The place is a worktree that has the fix of `key` in the pushed head already, with nothing to stage.
    fn in_head(self, ctx: &Ctx, key: &str) -> Result<bool, Failure> {
        match self {
            Place::Folder(_) => PushedHead(key).holds(ctx, Path::new(&self.there()?)),
            Place::Diff(_) => Ok(false),
        }
    }

    /// The place the review reads the fix from; a worktree must have the fix staged.
    fn at(self) -> Result<String, Failure> {
        let at = self.there()?;
        if matches!(self, Place::Folder(_)) {
            Self::staged(&at)?;
        }
        Ok(at)
    }
}

/// What the session says: the outcome, its why, the reply it drafts for a comment and where the fix is.
pub struct Close<'a> {
    pub outcome: Outcome,
    pub why: &'a str,
    pub reply: Option<&'a str>,
    pub place: Place<'a>,
}

/// What one call has done so far: whether a description edit was used, and the findings closed beside their change.
type Done<'a> = (&'a mut bool, &'a mut Vec<String>);

/// What a close of one item needs besides the item.
struct Of<'a, 'c> {
    key: &'a str,
    job: &'a str,
    state_dir: &'a StateDir,
    pr: &'a PrKey,
    close: &'c Close<'c>,
}

impl Close<'_> {
    /// `ids` are comma apart, or `all` (every open finding, check and change).
    pub fn settle(
        &self,
        ctx: &mut Ctx,
        state_dir: &StateDir,
        pr: &PrKey,
        ids: &str,
    ) -> Result<String, Failure> {
        let close = self;
        let key = pr.to_string();
        if close.why.is_empty() && matches!(close.outcome, Outcome::NoChange | Outcome::NotMine) {
            return Err(usage(
                "say why: prw settled <repo> <pr> <id> <outcome> \"<why>\"",
            ));
        }
        let asked: Vec<String> = if ids == "all" {
            ItemRow::list(ctx, &key)?
                .into_iter()
                .filter(Items::closable)
                .map(|row| row.item)
                .collect()
        } else {
            let mut named: Vec<String> = Vec::new();
            for id in ids.split(',') {
                let known = Comments::named_thread(ctx, &key, id)?.is_some()
                    || Items::item(ctx, &key, id)?.is_some();
                if !known {
                    return Err(refused(format!("{key} has no open {id}")));
                }
                if !named.iter().any(|seen| seen == id) {
                    named.push(id.to_string());
                }
            }
            named
        };
        if asked.is_empty() {
            return Err(refused(format!("{key} has no open item to close")));
        }
        let of = Of {
            key: &key,
            job: &PullRequest::load(ctx, &key)?.into_kept().job,
            state_dir,
            pr,
            close,
        };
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
}

impl Of<'_, '_> {
    /// The job the fix session runs on `key` (its id), or why none runs.
    fn fix_job(&self, ctx: &Ctx) -> Result<String, Failure> {
        let kept = PullRequest::load(ctx, self.key)?.into_kept();
        if kept.job.starts_with("fix-") {
            return Ok(kept.job);
        }
        let held = ctx.picture(self.key).ok().and_then(|picture| {
            Owner::of(self.key, &picture.ticket, &picture.branch).nothing_to(
                ctx.conn,
                self.state_dir,
                "settle",
            )
        });
        Err(refused(held.unwrap_or_else(|| {
            format!(
                "no fix job runs on {}: it is {}",
                self.key,
                ctx.word(&kept.state)
            )
        })))
    }

    /// The note of an item: the why, or the outcome's word when none was given (the card needs a said text).
    fn said(&self, ctx: &mut Ctx, id: &str) -> Result<(), Failure> {
        let text = if self.close.why.is_empty() {
            self.close.outcome.word()
        } else {
            self.close.why
        };
        keep::Keep::on(ctx.conn).note_put(SAID, &format!("{}/{id}", self.key), text)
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
        } = *self.close;
        let word = match outcome {
            Outcome::Fixed => {
                place.there()?;
                "fixed"
            }
            Outcome::NoChange => "not changed",
            Outcome::NotMine if reply.is_some() => {
                return Err(usage("not-mine drafts nothing: leave out --reply"))
            }
            Outcome::NotMine => "not changed",
            Outcome::NoCode => {
                return Err(refused(format!(
                    "{} is a comment: say fixed, no-change or not-mine",
                    thread.id
                )))
            }
        };
        let posted = Comments::say(ctx, self.key, thread, (word, why), reply)?;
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
        let line = match self.close.outcome {
            Outcome::Fixed => self.fixed(ctx, &row, riders)?,
            Outcome::NoCode => self.no_code(ctx, &row, (edit_used, riders))?,
            Outcome::NoChange => self.no_change(ctx, &row)?,
            Outcome::NotMine => self.not_mine(ctx, &row)?,
        };
        Ok(format!("{key}: {line}\n"))
    }

    /// A change closed with its rider finding (the one it is the fix of): `close` runs on each.
    fn with_rider(
        &self,
        ctx: &mut Ctx,
        row: &ItemRow,
        close: impl Fn(&mut Ctx, &str) -> Result<(), Failure>,
        riders: &mut Vec<String>,
    ) -> Result<(), Failure> {
        close(ctx, &row.item)?;
        if row.kind == "change" {
            if let Some(finding) =
                keep::Keep::on(ctx.conn).note_get(RIDES, &format!("{}/{}", self.key, row.item))?
            {
                let waits = ItemRow::list(ctx, self.key)?
                    .iter()
                    .any(|row| row.item == finding && ANSWERABLE.contains(&row.state.as_str()));
                if waits {
                    close(ctx, &finding)?;
                    riders.push(finding);
                }
            }
        }
        Ok(())
    }

    fn lend_if_change(&self, ctx: &Ctx, row: &ItemRow) -> Result<(), Failure> {
        if row.kind == "change" {
            Hand::lend(ctx, self.state_dir, self.pr)?;
        }
        Ok(())
    }

    fn fixed(
        &self,
        ctx: &mut Ctx,
        row: &ItemRow,
        riders: &mut Vec<String>,
    ) -> Result<String, Failure> {
        let job = self.fix_job(ctx)?;
        let place = self.close.place;
        // only a finding the review agreed on: an open one is fixed here, or the review's next pass finds it gone
        let at = if row.state == "agreed" && place.in_head(ctx, self.key)? {
            place.there()?
        } else {
            place.at()?
        };
        self.with_rider(
            ctx,
            row,
            |ctx, id| {
                Items::fixed(ctx, self.key, id, &job)?;
                keep::Keep::on(ctx.conn).note_put(FIXED_AT, &format!("{}/{id}", self.key), &at)
            },
            riders,
        )?;
        self.said(ctx, &row.item)?;
        self.lend_if_change(ctx, row)?;
        Ok(format!("{} fixed locally", row.item))
    }

    fn no_code(
        &self,
        ctx: &mut Ctx,
        row: &ItemRow,
        (edit_used, riders): Done,
    ) -> Result<String, Failure> {
        let job = self.fix_job(ctx)?;
        if row.kind != "change" {
            if !Finding::about_description(ctx, self.key, &row.item) {
                return Err(refused(format!(
                    "{} is about the code: stage the fix and say fixed, or say no-change with the why ({IN_HEAD})",
                    row.item
                )));
            }
            if !Edited(self.key).is_kept(ctx.conn) {
                return Err(refused(
                    "the description is not edited yet: run `prw pr-edit <repo#number> --body-file <file>` (or `--title`), then prw settled <id> no-code",
                ));
            }
            *edit_used = true;
        }
        self.with_rider(
            ctx,
            row,
            |ctx, id| Items::edited(ctx, self.key, id, &job),
            riders,
        )?;
        self.said(ctx, &row.item)?;
        self.lend_if_change(ctx, row)?;
        Ok(format!("{} done", row.item))
    }

    fn no_change(&self, ctx: &mut Ctx, row: &ItemRow) -> Result<String, Failure> {
        let (key, id) = (self.key, row.item.as_str());
        if row.kind == "check" {
            keep::Keep::on(ctx.conn).note_put(SAID, &format!("{key}/{id}"), self.close.why)?;
            keep::Keep::on(ctx.conn).note_put(
                SAID_AT,
                &format!("{key}/{id}"),
                &clock::stamp(ctx.now),
            )?;
            return Ok(format!("{id} word kept on the card"));
        }
        let job = self.fix_job(ctx)?;
        if row.kind == "change" {
            if !Items::closable(row) {
                return Err(refused(format!(
                    "{id} is {}: it cannot be left as is",
                    row.word
                )));
            }
            PrItem::of(key, id).advance(ctx, ItemEvent::Leave, Who::Session(&job), &job)?;
            self.said(ctx, id)?;
            self.lend_if_change(ctx, row)?;
            return Ok(format!("{id} left as is"));
        }
        match row.state.as_str() {
            "open" | "asked" | "debating" => {}
            "your_call" => {
                let why = keep::Keep::on(ctx.conn)
                    .note_get(SAID, &format!("{key}/{id}"))?
                    .unwrap_or_default();
                return Err(refused(format!(
                    "{id} went to you ({why}): answer it no more, you pick on the card"
                )));
            }
            "agreed" => {
                return Err(refused(format!(
                    "{id} is Agreed: nothing to dispute ({IN_HEAD})"
                )))
            }
            _ => return Err(refused(format!("{id} is {}: nothing to dispute", row.word))),
        }
        if let Some(why) =
            Debate::of(key).answered(ctx, id, &row.state, Who::Session(&job), &job)?
        {
            return Ok(format!("{id} goes to you ({why})"));
        }
        self.said(ctx, id)?;
        Ok(format!("{id} answered, the review reads it"))
    }

    fn not_mine(&self, ctx: &mut Ctx, row: &ItemRow) -> Result<String, Failure> {
        let job = self.fix_job(ctx)?;
        if !Items::closable(row) {
            return Err(refused(format!(
                "{} is {}: it cannot be not mine",
                row.item, row.word
            )));
        }
        PrItem::of(self.key, &row.item).advance(
            ctx,
            ItemEvent::NotRelevant,
            Who::Session(&job),
            &job,
        )?;
        self.said(ctx, &row.item)?;
        self.lend_if_change(ctx, row)?;
        Ok(format!("{} not mine", row.item))
    }
}
