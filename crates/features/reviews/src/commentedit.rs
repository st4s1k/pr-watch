use prw_core::github::Wrote;
use prw_core::prreads::PrReads;
use prw_core::prwrites::PrWrites;
use prw_core::GithubError;
use prw_pr::commentbefore::{Before, CommentBefore};
use prw_store::caller::Caller;
use prw_store::changed::Changed;
use prw_store::store::Connection;
use prw_types::failure::{refused, Failure};
use prw_types::footer::Footer;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::lock::Lock;

pub struct CommentEdit<'a> {
    pub conn: &'a mut Connection,
    pub repo: &'a Repo,
    pub pr: &'a PrKey,
    pub id: &'a str,
    pub reads: &'a dyn PrReads,
    pub writes: &'a dyn PrWrites,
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
        conn: &mut Connection,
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

impl CommentEdit<'_> {
    fn found(&self) -> Result<Found, Failure> {
        let number = self.pr.number();
        let unread = |why: GithubError| refused(format!("no answer about {}: {why}", self.pr));
        let one_of = |all: Vec<Value>, review: bool| {
            all.into_iter()
                .find(|one| {
                    one["id"]
                        .as_u64()
                        .is_some_and(|id| id.to_string() == self.id)
                })
                .map(|one| Found {
                    review,
                    author: one["user"]["login"].as_str().unwrap_or_default().into(),
                    body: one["body"].as_str().unwrap_or_default().into(),
                })
        };
        let comments = self.reads.conversation(self.repo, number).map_err(unread)?;
        if let Some(found) = one_of(comments, false) {
            return Ok(found);
        }
        one_of(self.reads.reviews(self.repo, number).map_err(unread)?, true)
            .ok_or_else(|| {
                refused(format!(
                    "no conversation comment or review body {} on {}: nothing written. This word edits no inline comment: edit one with gh on your user's word, with no Undo.",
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

    fn landed(wrote: Wrote) -> Result<(), Failure> {
        wrote
            .landed()
            .map(|_| ())
            .map_err(|why| refused(why.to_string()))
    }

    fn overwritten(&self) -> Result<String, Failure> {
        let running = Lock::get(self.conn, &self.pr.to_string())?;
        Ok(if running.is_some_and(|lock| lock.id == self.id) {
            format!(
                "A review pass runs on {}: it rewrites this lock within a minute, over your edit.\n",
                self.pr
            )
        } else {
            String::new()
        })
    }

    fn done(&self, what: &str, mark: Option<u32>) -> Result<CommentDone, Failure> {
        let changed = Changed {
            text: format!("PR Watch's comment {} on {} {what}", self.id, self.pr),
            undo: mark.map(|mark| format!("undo-comment {} {} {mark}", self.pr, self.id)),
        };
        Ok(CommentDone {
            said: format!("{}\n{}", changed.text, self.overwritten()?),
            changed: Some(changed),
            offered: mark.map(|mark| (self.pr.clone(), self.id.to_string(), mark)),
        })
    }

    pub fn edit(self, body: &str) -> Result<CommentDone, Failure> {
        let found = self.found()?;
        let ours = self
            .repo
            .me
            .as_ref()
            .is_some_and(|me| found.author.eq_ignore_ascii_case(me.as_str()))
            && Footer::Short.add(&found.body) == found.body;
        if !ours {
            return Err(refused(format!(
                "{} on {} is not PR Watch's comment: nothing written. Edit it with gh on your user's word, with no Undo.",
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
                    ..self.done("edited", Some(mark))?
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
        let wrote = self.write(found.review, body);
        if matches!(wrote, Wrote::Refused(_) | Wrote::Unreached(_)) {
            note.keep(self.conn, &earlier)?;
        }
        Self::landed(wrote)?;
        self.done("edited", Some(mark))
    }

    pub fn undo(self, mark: u32) -> Result<Option<CommentDone>, Failure> {
        let note = CommentBefore {
            pr: self.pr,
            id: self.id,
        };
        let mut kept = note.get(self.conn)?;
        let Some(at) = kept.edits.iter().position(|edit| edit.mark == mark) else {
            return Ok(None);
        };
        let now = self.found()?.body;
        if kept.edits.iter().rposition(|edit| edit.wrote == now) != Some(at) {
            return Err(refused(format!(
                "{} on {} changed since the edit: nothing written",
                self.id, self.pr
            )));
        }
        let before = kept.edits.remove(at);
        Self::landed(self.write(before.review, &before.body))?;
        note.keep(self.conn, &kept)?;
        self.done("written back", None).map(Some)
    }
}

#[cfg(test)]
#[path = "tests/commentedit.rs"]
mod tests;
