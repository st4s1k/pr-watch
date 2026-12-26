use std::path::Path;

use prw_core::config::Settings;
use prw_core::git::{said, Git};
use prw_core::githost::GitHost;
use prw_core::log::{self, OrLog};
use prw_pr::engine::{Ctx, PrivateHead, CARRIED};
use prw_pr::items::PrItem;
use prw_pr::lane::{CtxLane, DirectCtx};
use prw_pr::pictures::Pictures;
use prw_pr::rangediff::{Compared, Span};
use prw_store::check::Round;
use prw_store::checkouts::Checkouts;
use prw_store::keep;
use prw_store::pass::Pass;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use serde_json::json;

use crate::linemap::LineMap;
use crate::Error;

const CARRY_TRIED: &str = "carry-tried";

struct Heads<'a> {
    key: &'a str,
    base: &'a str,
    old: &'a str,
    new: &'a str,
}

pub struct Carry<'a> {
    pub git: &'a dyn Git,
    pub folder: &'a Path,
    pub key: &'a str,
    pub base: &'a str,
    pub old: Span<'a>,
    pub new: Span<'a>,
}

impl Carry<'_> {
    pub fn compared(&self) -> Compared {
        Compared::compare(self.git, self.folder, self.old, self.new)
    }

    pub fn review(&self, ctx: &mut Ctx, compared: &Compared) -> Result<bool, Failure> {
        self.review_in(&DirectCtx::on(ctx), compared)
    }

    pub fn review_in(&self, lane: &impl CtxLane, compared: &Compared) -> Result<bool, Failure> {
        let (key, old, new) = (self.key, self.old.head, self.new.head);
        if compared.same != Some(true) {
            return Ok(false);
        }
        let found: Option<Vec<(String, serde_json::Value)>> = lane.read(|ctx| {
            if PrivateHead::get(ctx.conn, key)?.as_deref() != Some(old) {
                return Ok::<_, Failure>(None);
            }
            let mut details = Vec::new();
            for (item, kind) in keep::Keep::on(ctx.conn).items_of(key)? {
                if kind != "finding" {
                    continue;
                }
                if let Some(detail) = PrItem::of(key, &item)
                    .detail(ctx.conn)?
                    .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
                {
                    details.push((item, detail));
                }
            }
            Ok(Some(details))
        })??;
        let Some(details) = found else {
            return Ok(false);
        };
        let map = LineMap {
            git: self.git,
            folder: self.folder,
            old,
            new,
        };
        let updates: Vec<(String, String)> = details
            .into_iter()
            .filter_map(|(item, mut found)| {
                let file = found["file"].as_str().unwrap_or_default().to_string();
                let line = found["line"].as_u64().and_then(|l| u32::try_from(l).ok());
                if let (false, Some(line)) = (file.is_empty(), line) {
                    found["line"] = map.moved(&file, line).into();
                    Some((item, found.to_string()))
                } else {
                    None
                }
            })
            .collect();
        let (key_s, old_s, new_s) = (key.to_string(), old.to_string(), new.to_string());
        let new_base = self.new.base.to_string();
        let carried =
            json!({"from": old, "to": new, "base": self.base, "main": self.new.base}).to_string();
        let moved = lane.write(move |ctx| {
            if PrivateHead::get(ctx.conn, &key_s)?.as_deref() != Some(old_s.as_str()) {
                return Ok::<_, Failure>(false);
            }
            for (item, text) in &updates {
                PrItem::of(&key_s, item).set_detail(ctx.conn, text)?;
            }
            PrivateHead::set_on(ctx.conn, &key_s, &new_s, &new_base)?;
            keep::Keep::on(ctx.conn).note_put(CARRIED, &key_s, &carried)?;
            Ok(true)
        })??;
        if moved {
            log::action(&format!(
                "{key}: no patch changed: its private review moved to the new head"
            ));
        }
        Ok(moved)
    }

    pub fn run(round: &mut Round, git: Option<&dyn Git>, branches: Option<&dyn GitHost>) {
        let (Some(git), Some(branches)) = (git, branches) else {
            return;
        };
        let state_dir = round.state_dir;
        let checkouts = Checkouts::new(state_dir, git, branches);
        let settings = Settings::of(state_dir);
        let unread: std::collections::HashSet<String> = round.unread().into_iter().collect();
        let heads: Vec<(String, String, String)> = Pictures::found(round.found)
            .iter()
            .filter_map(|one| {
                let head = one.head.as_ref()?;
                (one.mine && !one.your_draft() && !one.merged && !one.closed)
                    .then(|| (one.key.clone(), head.to_string(), one.base.clone()))
            })
            .collect();
        let ctx = &mut Ctx::of(round);
        for (key, head, base) in heads {
            if ctx.reg.is_running(&key) {
                continue;
            }
            let Ok(pr) = key.parse::<PrKey>() else {
                continue;
            };
            let Some(repo_name) = pr.repo_name() else {
                continue;
            };
            if unread.contains(repo_name.as_str()) {
                continue;
            }
            let Some(repo) = settings.repo(&repo_name) else {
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
                &checkouts,
                git,
                &repo,
                pr.number(),
                &Heads {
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

    pub(crate) fn after_push_in(
        lane: &impl CtxLane,
        git: &dyn Git,
        folder: &Path,
        key: &str,
        base: &str,
        new: &str,
    ) {
        if base.is_empty() || new.is_empty() {
            return;
        }
        let old = match lane.read(|ctx| Self::due(ctx, key, new)) {
            Ok(Ok(Some(old))) => old,
            Ok(Ok(None)) => return,
            Ok(Err(why)) | Err(why) => {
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
        if let Err(why) = Self::check_on(lane, git, folder, &heads) {
            log::action(&format!("{key}: no carry of its private review: {why}"));
        }
    }

    fn due(ctx: &Ctx, key: &str, head: &str) -> Result<Option<String>, Failure> {
        let read = PrivateHead::get(ctx.conn, key)?.unwrap_or_default();
        let tried = keep::Keep::on(ctx.conn).note_get(CARRY_TRIED, key)?;
        if read.is_empty()
            || read == head
            || tried.as_deref() == Some(head)
            || Pass::is_active(ctx.conn, key)?
        {
            return Ok(None);
        }
        Ok(Some(read))
    }

    fn look(
        ctx: &mut Ctx,
        checkouts: &Checkouts,
        git: &dyn Git,
        repo: &prw_types::settings::Repo,
        number: prw_types::PrNumber,
        heads: &Heads<'_>,
    ) -> Result<(), Error> {
        let clone = checkouts
            .clone_fetch(repo, &[heads.base])
            .and_then(|_| checkouts.clone_fetch_pr(repo, number))?;
        Self::check_on(&DirectCtx::on(ctx), git, &clone, heads)
    }

    fn check_on(
        lane: &impl CtxLane,
        git: &dyn Git,
        folder: &Path,
        heads: &Heads<'_>,
    ) -> Result<(), Error> {
        let (key_s, new_s) = (heads.key.to_string(), heads.new.to_string());
        let carried = Self::compare_on(lane, git, folder, heads);
        lane.write(move |ctx| keep::Keep::on(ctx.conn).note_put(CARRY_TRIED, &key_s, &new_s))??;
        carried
    }

    fn compare_on(
        lane: &impl CtxLane,
        git: &dyn Git,
        folder: &Path,
        heads: &Heads<'_>,
    ) -> Result<(), Error> {
        let Heads {
            key,
            base,
            old,
            new,
        } = *heads;
        if !old.parse().is_ok_and(|sha| git.has_commit(folder, &sha)) {
            git.fetch(folder, &[old.to_string()])
                .or_log("fetch old commit");
        }
        if git.is_ancestor(folder, old, new) {
            return Ok(());
        }
        let main = format!("refs/remotes/origin/{base}");
        if git.resolve(folder, &main).is_none() {
            let base_ref = if base.starts_with("refs/") {
                base.to_string()
            } else {
                format!("refs/heads/{base}")
            };
            git.fetch(folder, &[base_ref]).or_log("fetch base commit");
        }
        let bases = |head: &str| {
            git.merge_base(folder, head, &main)
                .map_err(|why| Error::Git(said(why)))
        };
        let read_on = lane
            .read(|ctx| PrivateHead::on(ctx.conn, key))??
            .filter(|kept| git.is_ancestor(folder, kept, old));
        let old_base = match read_on {
            Some(kept) => kept,
            None => bases(old)?.to_string(),
        };
        let new_base = bases(new)?;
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
                base: new_base.as_str(),
                head: new,
            },
        };
        let compared = carry.compared();
        carry.review_in(lane, &compared)?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/carry.rs"]
mod tests;
