use std::path::Path;

use prw_core::branches::Branches;
use prw_core::check::Round;
use prw_core::config::Settings;
use prw_core::git::{said, Git};
use prw_core::log;
use prw_pr::engine::{pass_active, Ctx, CARRIED, PRIVATE};
use prw_pr::items::DETAIL;
use prw_pr::pictures::Pictures;
use prw_store::checkouts::Checkouts;
use prw_store::keep;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use serde_json::json;

use crate::linemap::LineMap;
use crate::rangediff::{Compared, Span};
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

    pub fn run(round: &mut Round, git: Option<&dyn Git>, branches: Option<&dyn Branches>) {
        if round.offline() {
            return;
        }
        let (Some(git), Some(branches)) = (git, branches) else {
            return;
        };
        let state_dir = round.state_dir;
        let checkouts = Checkouts::new(state_dir, git, branches);
        let settings = Settings::of(state_dir);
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
            let Ok(pr) = key.parse::<PrKey>() else {
                continue;
            };
            let Some(repo) = pr.repo_name().and_then(|name| settings.repo(&name)) else {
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

    pub(crate) fn after_push(
        ctx: &mut Ctx,
        git: &dyn Git,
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
        if let Err(why) = Self::check_in(ctx, git, folder, &heads) {
            log::action(&format!("{key}: no carry of its private review: {why}"));
        }
    }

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
        Self::check_in(ctx, git, &clone, heads)
    }

    fn check_in(
        ctx: &mut Ctx,
        git: &dyn Git,
        folder: &Path,
        heads: &Heads<'_>,
    ) -> Result<(), Error> {
        let (key, new) = (heads.key, heads.new);
        let carried = Self::compare_in(ctx, git, folder, heads);
        keep::Keep::on(ctx.conn).note_put(CARRY_TRIED, key, new)?;
        carried
    }

    fn compare_in(
        ctx: &mut Ctx,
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
            let _ = git.fetch(folder, &[old.to_string()]);
        }
        if git.is_ancestor(folder, old, new) {
            return Ok(());
        }
        let main = format!("refs/remotes/origin/{base}");
        if git.resolve(folder, &main).is_none() {
            let _ = git.fetch(folder, &[base.to_string()]);
        }
        let bases = |head: &str| {
            git.merge_base(folder, head, &main)
                .map_err(|why| Error::Git(said(why)))
        };
        let (old_base, new_base) = (bases(old)?, bases(new)?);
        let carry = Carry {
            git,
            folder,
            key,
            base,
            old: Span {
                base: old_base.as_str(),
                head: old,
            },
            new: Span {
                base: new_base.as_str(),
                head: new,
            },
        };
        let compared = carry.compared();
        carry.review(ctx, &compared)?;
        Ok(())
    }
}
