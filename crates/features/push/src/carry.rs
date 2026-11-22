//! A head of your PR whose patches are the same as the head the private review read: the review moves to it, and no
//! pass reads it again. The one owner of the move: Auto-rebase (`rebase`'s `pushed`), the app's own push (`after_push`)
//! and a push from elsewhere (`run`, a step of each check).
use std::path::Path;

use prw_core::check::Round;
use prw_core::checkouts::Checkouts;
use prw_core::config::Settings;
use prw_core::git::{said, Git};
use prw_core::prkey::PrKey;
use prw_core::wire::Failure;
use prw_core::{keep, log};
use prw_pr::engine::{pass_active, Ctx, CARRIED, PRIVATE};
use prw_pr::items::DETAIL;
use prw_pr::pictures::Pictures;
use serde_json::json;

use crate::linemap::LineMap;
use crate::rangediff::{Compared, Span};
use crate::Error;

/// The note (key: the PR) of the head a check already looked at for a carry: a head is tried once.
const CARRY_TRIED: &str = "carry-tried";

/// The PR and its two heads to compare for a carry.
struct Heads<'a> {
    key: &'a str,
    base: &'a str,
    old: &'a str,
    new: &'a str,
}

/// The move of a PR's head, to carry its private review across when no patch changed.
pub struct Carry<'a> {
    pub git: &'a Git,
    pub folder: &'a Path,
    pub key: &'a str,
    /// The name of the base the PR is on.
    pub base: &'a str,
    pub old: Span<'a>,
    pub new: Span<'a>,
}

impl Carry<'_> {
    /// What `git range-diff` says of the two spans.
    pub fn compared(&self) -> Compared {
        Compared::compare(self.git, self.folder, self.old, self.new)
    }

    /// Move the private review of the PR from the head `old` to `new` when `compared` says no patch changed and the
    /// review had read `old`: its findings, marks kept, follow main's changes to their lines, and the card says
    /// "carried over". False when nothing moved.
    pub fn review(&self, ctx: &mut Ctx, compared: &Compared) -> Result<bool, Failure> {
        let (key, old, new) = (self.key, self.old.head, self.new.head);
        if compared.same != Some(true)
            || keep::Keep::on(ctx.conn).note_get(PRIVATE, key)?.as_deref() != Some(old)
        {
            return Ok(false);
        }
        let map = LineMap {
            git: self.git,
            folder: self.folder,
            old,
            new,
        };
        for (item, kind) in keep::Keep::on(ctx.conn).items_of(key)? {
            if kind != "finding" {
                continue;
            }
            let at = format!("{key}/{item}");
            let Some(mut found) = keep::Keep::on(ctx.conn)
                .note_get(DETAIL, &at)?
                .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            else {
                continue;
            };
            let (file, line) = (
                found["file"].as_str().unwrap_or_default().to_string(),
                found["line"].as_u64().and_then(|l| u32::try_from(l).ok()),
            );
            if let (false, Some(line)) = (file.is_empty(), line) {
                found["line"] = map.moved(&file, line).into();
                keep::Keep::on(ctx.conn).note_put(DETAIL, &at, &found.to_string())?;
            }
        }
        keep::Keep::on(ctx.conn).note_put(PRIVATE, key, new)?;
        let carried = json!({"from": old, "to": new, "base": self.base, "main": self.new.base});
        keep::Keep::on(ctx.conn).note_put(CARRIED, key, &carried.to_string())?;
        log::action(&format!(
            "{key}: no patch changed: its private review moved to the new head"
        ));
        Ok(true)
    }

    /// The step of each check for a push from elsewhere: a PR of yours whose private review read another head than the
    /// one GitHub shows now, and that is no plain push (its new head does not come after the old one), gets its review
    /// carried over when `git range-diff` finds each patch the same. A head is tried once, after git has answered.
    pub(crate) fn run(round: &mut Round) {
        if round.offline() {
            return;
        }
        let Ok(git) = Git::find() else { return };
        let state_dir = round.state_dir;
        let settings = Settings::of(state_dir);
        let heads: Vec<(String, String, String)> = Pictures::found(round.found)
            .iter()
            .filter(|one| {
                one.mine && !one.draft && !one.merged && !one.closed && !one.head.is_empty()
            })
            .map(|one| (one.key.clone(), one.head.clone(), one.base.clone()))
            .collect();
        let ctx = &mut Ctx::of(round);
        for (key, head, base) in heads {
            let Ok(pr) = key.parse::<PrKey>() else {
                continue;
            };
            let Some(repo) = settings.repo(pr.repo()) else {
                continue;
            };
            let old = match Self::due(ctx, &key, &head) {
                Ok(Some(old)) => old,
                Ok(None) => continue,
                Err(why) => {
                    log::action(&why.line);
                    continue;
                }
            };
            let looked = Self::look(
                ctx,
                &git,
                &repo,
                pr.number(),
                Heads {
                    key: &key,
                    base: &base,
                    old: &old,
                    new: &head,
                },
            );
            if let Err(why) = looked {
                log::action(&format!("{key}: no carry of its private review: {why}"));
            }
        }
    }

    /// After `Push::run` pushed a rebased branch to `new` from `folder`: carry the private review over right away,
    /// before the push job ends and Reviews sees the new head.
    pub(crate) fn after_push(
        ctx: &mut Ctx,
        git: &Git,
        folder: &Path,
        key: &str,
        base: &str,
        new: &str,
    ) {
        if base.is_empty() || new.is_empty() {
            return;
        }
        let old = match Self::due(ctx, key, new) {
            Ok(Some(old)) => old,
            Ok(None) => return,
            Err(why) => {
                log::action(&why.line);
                return;
            }
        };
        let heads = Heads {
            key,
            base,
            old: &old,
            new,
        };
        if let Err(why) = Self::check_in(ctx, git, folder, heads) {
            log::action(&format!("{key}: no carry of its private review: {why}"));
        }
    }

    /// The head the private review read, when `head` is yet to be looked at: the review read another head, no pass is
    /// coming and this head was not tried.
    fn due(ctx: &Ctx, key: &str, head: &str) -> Result<Option<String>, Failure> {
        let read = keep::Keep::on(ctx.conn)
            .note_get(PRIVATE, key)?
            .unwrap_or_default();
        let tried = keep::Keep::on(ctx.conn).note_get(CARRY_TRIED, key)?;
        if read.is_empty()
            || read == head
            || tried.as_deref() == Some(head)
            || pass_active(ctx.conn, key)?
        {
            return Ok(None);
        }
        Ok(Some(read))
    }

    /// Fetch what git needs, compare the heads and carry the review.
    fn look(
        ctx: &mut Ctx,
        git: &Git,
        repo: &prw_core::settings::Repo,
        number: u64,
        heads: Heads<'_>,
    ) -> Result<(), Error> {
        let checkouts = Checkouts::new(ctx.state_dir);
        let clone = checkouts
            .clone_fetch(git, repo, &[heads.base])
            .and_then(|_| checkouts.clone_fetch_pr(git, repo, number))?;
        Self::check_in(ctx, git, &clone, heads)
    }

    /// Compare `heads.old` and `heads.new` in `folder` and carry the review when no patch changed. A move that is a
    /// plain push (the new head comes after the old) is left to the pass. Marks `new` tried once git was reached, whatever
    /// it answered: a head git cannot compare is not fetched and logged again at every check.
    fn check_in(ctx: &mut Ctx, git: &Git, folder: &Path, heads: Heads<'_>) -> Result<(), Error> {
        let (key, new) = (heads.key, heads.new);
        let carried = Self::compare_in(ctx, git, folder, heads);
        keep::Keep::on(ctx.conn).note_put(CARRY_TRIED, key, new)?;
        carried
    }

    /// The git calls of `check_in`: fetch what is missing, compare the spans, carry the review.
    fn compare_in(ctx: &mut Ctx, git: &Git, folder: &Path, heads: Heads<'_>) -> Result<(), Error> {
        let Heads {
            key,
            base,
            old,
            new,
        } = heads;
        if git
            .run(folder, &["cat-file", "-e", &format!("{old}^{{commit}}")])
            .is_err()
        {
            let _ = git.run(folder, &["fetch", "--quiet", "origin", old]);
        }
        if git
            .run(folder, &["merge-base", "--is-ancestor", old, new])
            .is_ok()
        {
            return Ok(());
        }
        let main = format!("refs/remotes/origin/{base}");
        if git
            .run(folder, &["rev-parse", "--verify", "-q", &main])
            .is_err()
        {
            let _ = git.run(folder, &["fetch", "--quiet", "origin", base]);
        }
        let bases = |head: &str| {
            git.run(folder, &["merge-base", head, &main])
                .map_err(|why| Error::Git(said(why)))
        };
        let (old_base, new_base) = (bases(old)?, bases(new)?);
        let carry = Carry {
            git,
            folder,
            key,
            base,
            old: Span {
                base: &old_base,
                head: old,
            },
            new: Span {
                base: &new_base,
                head: new,
            },
        };
        let compared = carry.compared();
        carry.review(ctx, &compared)?;
        Ok(())
    }
}
