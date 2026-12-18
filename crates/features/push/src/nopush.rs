use prw_core::config::Settings;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;
use std::path::Path;

use prw_core::git::Git;
use prw_core::table::Who;
use prw_pr::engine::{Ctx, PassEnded, PrivateHead};
use prw_pr::item::ItemEvent;
use prw_pr::items::{self, PrItem, FIXED_AT};
use prw_pr::picture::Thread;
use prw_store::keep::{self, SayEvent, SayMove};
use prw_store::store::Db;
use prw_types::failure::{refused, Failure};

use crate::fixes::Staged;
use crate::post::Post;
use crate::predit::Edited;
use prw_pr::items::ItemRow;
use prw_pr::request::PullRequest;

pub const NO_PUSH: &str = "no_push";

pub const NO_STAGE: &str = "a fix with no code: `ticket-workflow settled <id> no-code`; one already in the pushed head: `ticket-workflow settled <id> fixed`";

pub struct PushedHead<'a> {
    pub key: &'a str,
    pub git: &'a dyn Git,
}

impl PushedHead<'_> {
    pub fn holds(&self, ctx: &Ctx, folder: &Path) -> Result<bool, Failure> {
        let head = ctx.picture(self.key)?.head;
        let clean = self.git.clean(folder);
        let at_head = self
            .git
            .head(folder)
            .is_ok_and(|at| head.as_ref() == Some(&at));
        Ok(folder.join(".git").exists() && clean && at_head)
    }
}

pub struct NoPush<'a> {
    pub(crate) git: &'a dyn Git,
    pub(crate) post: Post<'a>,
}

impl NoPush<'_> {
    pub fn run(
        &self,
        ctx: &mut Ctx,
        state_dir: &StateDir,
        key: &str,
        job: &str,
        folder: &Path,
    ) -> Result<Staged, Failure> {
        let nothing = || {
            refused(format!(
                "nothing is staged in {}: `git add` the fixes first ({NO_STAGE})",
                folder.display()
            ))
        };
        if !job.starts_with("fix-") {
            return Err(nothing());
        }
        let fixed: Vec<String> = ItemRow::list(ctx, key)?
            .into_iter()
            .filter(|row| row.state == "fixed_locally")
            .map(|row| row.item)
            .collect();
        let mut pushed: Vec<&String> = Vec::new();
        for id in &fixed {
            let place = keep::Keep::on(ctx.conn)
                .note_get(FIXED_AT, &format!("{key}/{id}"))?
                .unwrap_or_default();
            let head = PushedHead { key, git: self.git };
            if head.holds(ctx, Path::new(&place))? {
                pushed.push(id);
            } else if !Self::outside_repo(&place) {
                return Err(nothing());
            }
        }
        let written = keep::Replies::on(ctx.conn).written(key)?;
        if fixed.is_empty() && written.is_empty() {
            return Err(nothing());
        }
        let pr_key: PrKey = key.parse()?;
        if fixed.is_empty() && !Edited(key).is_kept(ctx.conn) {
            for reply in &written {
                if Self::speaks_of_change(ctx.conn, key, &reply.thread)? {
                    return Err(refused(format!(
                        "nothing is staged in {}, and your reply to {} speaks of a change: `git add` it there (or pass --folder), then run this again",
                        folder.display(),
                        reply.thread
                    )));
                }
            }
        }
        for id in &fixed {
            let item = PrItem::of(key, id);
            if pushed.contains(&id) {
                item.advance(ctx, ItemEvent::Stage, Who::Session(job), job)?;
                item.advance(ctx, ItemEvent::Push, Who::App, job)?;
            } else {
                item.advance(ctx, ItemEvent::Applied, Who::Session(job), job)?;
            }
        }
        if !pushed.is_empty() {
            PrivateHead::clear(ctx.conn, key)?;
            PassEnded::clear(ctx.conn, key)?;
        }
        let unchanged = SayMove {
            event: SayEvent::Due,
            who: Who::App,
            why: "no push is due",
        };
        keep::Replies::on(ctx.conn).move_written(ctx.reg, key, &unchanged, ctx.now)?;
        let repo = pr_key
            .repo_name()
            .and_then(|name| Settings::of(state_dir).repo_with_login(&name, self.post.account()))
            .ok_or_else(|| refused(format!("{key} is not a watched repo")))?;
        self.post.due(ctx, &repo, key);
        let answer = PullRequest::done(ctx, key, "nothing_to_fix", job)?;
        Ok(Staged::new(answer, NO_PUSH))
    }

    pub(crate) fn speaks_of_change(conn: &Db, key: &str, thread: &str) -> Result<bool, Failure> {
        let word = keep::Keep::on(conn)
            .note_get(items::SAID, &format!("{key}/{thread}"))?
            .unwrap_or_default();
        Ok(!(word.starts_with(Thread::UNCHANGED) || word.starts_with("your call")))
    }

    fn outside_repo(place: &str) -> bool {
        let Ok(text) = std::fs::read_to_string(place) else {
            return false;
        };
        let paths: Vec<&str> = text
            .lines()
            .filter_map(|line| line.strip_prefix("+++ "))
            .map(|path| path.split('\t').next().unwrap_or(path))
            .filter(|path| *path != "/dev/null")
            .collect();
        !paths.is_empty() && paths.iter().all(|path| Self::on_this_mac(path))
    }

    fn on_this_mac(path: &str) -> bool {
        let rest = path.split_once('/').map_or(path, |(_, rest)| rest);
        let absolute = format!("/{rest}");
        if Path::new(&absolute).is_file() {
            return true;
        }
        let folders: Vec<&str> = absolute.split('/').collect();
        folders.len() > 3 && Path::new(&folders[..3].join("/")).is_dir()
    }
}

#[cfg(test)]
#[path = "tests/nopush.rs"]
mod tests;
