use prw_core::githost::GitHost;
use prw_core::githost::Wrote;
use prw_core::HostError;
use prw_pr::commentbefore::{Before, CommentBefore};
use prw_store::caller::Caller;
use prw_store::changed::Changed;
use prw_store::store::Db;
use prw_types::failure::{refused, Failure};
use prw_types::footer::Footer;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

use crate::lock::Lock;

pub struct CommentEdit<'a> {
    pub conn: &'a mut Db,
    pub repo: &'a Repo,
    pub pr: &'a PrKey,
    pub id: &'a str,
    pub reads: &'a dyn GitHost,
    pub writes: &'a dyn GitHost,
}

pub struct CommentCall<'a> {
    pub repo: &'a Repo,
    pub pr: &'a PrKey,
    pub id: &'a str,
    pub reads: &'a dyn GitHost,
    pub writes: &'a dyn GitHost,
}

pub struct Undoing {
    mark: u32,
    at: usize,
    edits: Vec<Before>,
}

struct Found {
    review: bool,
    author: String,
    body: String,
}

pub struct CommentDone {
    pub said: String,
    pub changed: Option<Changed>,
    offered: Option<(PrKey, String, u32)>,
}

impl CommentDone {
    pub fn show(
        self,
        conn: &mut Db,
        state_dir: &StateDir,
        caller: &Caller,
    ) -> Result<String, Failure> {
        if let Some(changed) = self.changed {
            changed.show(conn, state_dir, caller)?;
        }
        if let Some((pr, id, mark)) = self.offered {
            CommentBefore { pr: &pr, id: &id }.shown(conn, mark)?;
        }
        Ok(self.said)
    }
}

impl CommentCall<'_> {
    fn found(&self) -> Result<Found, Failure> {
        let number = self.pr.number();
        let unread = |why: HostError| refused(format!("no answer about {}: {why}", self.pr));
        let found = |review: bool, by: Option<String>, body: String| Found {
            review,
            author: by.unwrap_or_default(),
            body,
        };
        let comments = self.reads.conversation(self.repo, number).map_err(unread)?;
        if let Some(one) = comments
            .into_iter()
            .find(|one| one.id.to_string() == self.id)
        {
            return Ok(found(false, one.by, one.body));
        }
        let reviews = self.reads.reviews(self.repo, number).map_err(unread)?;
        reviews
            .into_iter()
            .find(|one| one.id.to_string() == self.id)
            .map(|one| found(true, one.by, one.body))
            .ok_or_else(|| {
                refused(format!(
                    "no conversation comment or review body {} on {}: nothing written. This word edits no inline comment: edit one on GitHub on your user's word, with no Undo.",
                    self.id, self.pr
                ))
            })
    }

    fn write(&self, review: bool, body: &str) -> Wrote {
        if review {
            self.writes
                .edit_review(self.repo, self.pr.number(), self.id, body)
        } else {
            self.writes.edit_comment(self.repo, self.id, body)
        }
    }

    pub fn undo_call(&self, undoing: &Undoing) -> Result<(), Failure> {
        let before = &undoing.edits[undoing.at];
        let now = self.found()?.body;
        let ours = undoing.edits.iter().rposition(|edit| edit.wrote == now);
        if ours.is_none() && now == before.body {
            return Ok(());
        }
        if ours != Some(undoing.at) {
            return Err(refused(format!(
                "{} on {} changed since the edit: nothing written",
                self.id, self.pr
            )));
        }
        CommentEdit::landed(self.write(before.review, &before.body))
    }
}

impl CommentEdit<'_> {
    fn call(&self) -> CommentCall<'_> {
        CommentCall {
            repo: self.repo,
            pr: self.pr,
            id: self.id,
            reads: self.reads,
            writes: self.writes,
        }
    }

    fn landed(wrote: Wrote) -> Result<(), Failure> {
        wrote
            .landed()
            .map(|_| ())
            .map_err(|why| refused(why.to_string()))
    }

    fn overwritten(conn: &Db, pr: &PrKey, id: &str) -> Result<String, Failure> {
        let running = Lock::get(conn, &pr.to_string())?;
        Ok(if running.is_some_and(|lock| lock.id == id) {
            format!(
                "A review pass runs on {pr}: it rewrites this lock within a minute, over your edit.\n"
            )
        } else {
            String::new()
        })
    }

    fn done(
        conn: &Db,
        pr: &PrKey,
        id: &str,
        what: &str,
        mark: Option<u32>,
    ) -> Result<CommentDone, Failure> {
        let changed = Changed {
            text: format!("PR Watch's comment {id} on {pr} {what}"),
            undo: mark.map(|mark| format!("undo-comment {pr} {id} {mark}")),
        };
        Ok(CommentDone {
            said: format!("{}\n{}", changed.text, Self::overwritten(conn, pr, id)?),
            changed: Some(changed),
            offered: mark.map(|mark| (pr.clone(), id.to_string(), mark)),
        })
    }

    pub fn edit(self, body: &str) -> Result<CommentDone, Failure> {
        let call = self.call();
        let found = call.found()?;
        let ours = self
            .repo
            .me
            .as_ref()
            .is_some_and(|me| found.author.eq_ignore_ascii_case(me.as_str()))
            && Footer::Short.add(&found.body) == found.body;
        if !ours {
            return Err(refused(format!(
                "{} on {} is not PR Watch's comment: nothing written. Edit it on GitHub on your user's word, with no Undo.",
                self.id, self.pr
            )));
        }
        let note = CommentBefore {
            pr: self.pr,
            id: self.id,
        };
        let earlier = note.get(self.conn)?;
        let new = Footer::Short.add(body);
        if new == found.body {
            let unshown = earlier
                .edits
                .iter()
                .rfind(|edit| edit.wrote == new)
                .filter(|edit| !edit.shown)
                .map(|edit| edit.mark);
            let said = format!("{} on {} says that already\n", self.id, self.pr);
            return Ok(match unshown {
                Some(mark) => CommentDone {
                    said,
                    ..Self::done(self.conn, self.pr, self.id, "edited", Some(mark))?
                },
                None => CommentDone {
                    said,
                    changed: None,
                    offered: None,
                },
            });
        }
        let mut kept = earlier.clone();
        kept.last += 1;
        let mark = kept.last;
        kept.edits.push(Before {
            mark,
            review: found.review,
            body: found.body,
            wrote: new,
            shown: false,
        });
        note.keep(self.conn, &kept)?;
        let wrote = call.write(found.review, body);
        if matches!(wrote, Wrote::Refused(_) | Wrote::Unreached(_)) {
            note.keep(self.conn, &earlier)?;
        }
        Self::landed(wrote)?;
        Self::done(self.conn, self.pr, self.id, "edited", Some(mark))
    }

    pub fn undo(self, mark: u32) -> Result<Option<CommentDone>, Failure> {
        let Some(undoing) = Self::undo_plan(self.conn, self.pr, self.id, mark)? else {
            return Ok(None);
        };
        self.call().undo_call(&undoing)?;
        Self::undo_keep(self.conn, self.pr, self.id, &undoing).map(Some)
    }

    pub fn undo_plan(
        conn: &Db,
        pr: &PrKey,
        id: &str,
        mark: u32,
    ) -> Result<Option<Undoing>, Failure> {
        let edits = CommentBefore { pr, id }.get(conn)?.edits;
        Ok(edits
            .iter()
            .position(|edit| edit.mark == mark)
            .map(|at| Undoing { mark, at, edits }))
    }

    pub fn undo_keep(
        conn: &Db,
        pr: &PrKey,
        id: &str,
        undoing: &Undoing,
    ) -> Result<CommentDone, Failure> {
        let note = CommentBefore { pr, id };
        let mut kept = note.get(conn)?;
        kept.edits.retain(|edit| edit.mark != undoing.mark);
        note.keep(conn, &kept)?;
        Self::done(conn, pr, id, "written back", None)
    }
}

#[cfg(test)]
#[path = "tests/commentedit.rs"]
mod tests;
