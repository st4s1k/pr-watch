use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_core::hosterror::HostError;
use prw_core::log;
use prw_errors::Report;
use prw_pr::engine::{Ctx, PR};
use prw_pr::picture::Picture;
use prw_store::keep::{self, LOOK_COMMENT};
use prw_store::shell::{Shell, ShellError};
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

use crate::rules::shortclear::{KeptComment, ShortClearRule, HIDE_REFUSED_SEEN};
use crate::short::{Kind, Left, KINDS};

const OUT_OF_DATE: &str = "<!-- pr-watch:out-of-date -->";

struct Stale<'a> {
    kind: &'a Kind,
    id: &'a str,
}

impl Stale<'_> {
    fn take_down(
        &self,
        writes: &dyn GitHost,
        repo: &Repo,
        picture: &Picture,
        state_dir: &StateDir,
    ) -> bool {
        let (kind, id) = (self.kind, self.id);
        let Err(refused) = writes.delete_comment(repo, id).landed() else {
            return true;
        };
        let line = (kind.out_of_date)(picture.head_str());
        let edited = writes
            .edit_comment(repo, id, &format!("{OUT_OF_DATE}\n{line}"))
            .landed();
        let Err(not_edited) = edited else {
            return true;
        };
        if matches!(not_edited, HostError::Gone(_)) {
            return true;
        }
        let pr = &picture.key;
        let number = PrKey::parts_of(pr).1;
        let said = format!(
            "{pr}: the {} comment {id} was not taken down: {refused}; not edited: {not_edited}",
            kind.noun
        );
        log::action(&said);
        let mut error = Report::new(
            "short comment",
            "warning",
            &format!("the {} comment of {pr} could not be taken down", kind.noun),
        );
        error.detail = Some(format!("delete: {refused}\nedit: {not_edited}"));
        error.link = Some(format!(
            "https://{}/{}/pull/{}#issuecomment-{id}",
            repo.host_or_default(),
            repo.repo,
            number
        ));
        error.repo = Some(repo.name.to_string());
        error.pr = i64::try_from(number.get()).ok();
        error.send(state_dir);
        false
    }
}

pub struct Clear<'a> {
    writes: Option<&'a dyn GitHost>,
}

impl<'a> Clear<'a> {
    pub fn of(writes: Option<&'a dyn GitHost>) -> Self {
        Self { writes }
    }

    pub fn run(&self, ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
        let settings = Settings::of(state_dir);
        for key in keep::Keep::on(ctx.conn).picture_keys(PR)? {
            match self.look_at(ctx, state_dir, &settings, &key) {
                Err(why) if why.store => return Err(why),
                Err(why) => log::action(&format!(
                    "{key}: its old notes were not looked at: {}",
                    why.line
                )),
                Ok(()) => {}
            }
        }
        Ok(())
    }

    fn look_at(
        &self,
        ctx: &mut Ctx,
        state_dir: &StateDir,
        settings: &Settings,
        key: &str,
    ) -> Result<(), Failure> {
        let Some(repo) = key
            .parse::<PrKey>()
            .ok()
            .and_then(|pr| pr.repo_name())
            .and_then(|name| settings.repo(&name))
        else {
            return Ok(());
        };
        let picture = ctx.shared_picture(key)?;
        Self::report_hide_refused(ctx, state_dir, &repo, &picture)?;
        if picture.mine {
            return Ok(());
        }
        for kind in &KINDS {
            self.clear(ctx, state_dir, &repo, kind, &picture)?;
        }
        Ok(())
    }

    fn report_hide_refused(
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repo: &Repo,
        picture: &Picture,
    ) -> Result<(), Failure> {
        let pr = &picture.key;
        let at = keep::Keep::on(ctx.conn).picture_at(PR, pr)?.unwrap_or(0);
        let seen = keep::Keep::on(ctx.conn).note_get(HIDE_REFUSED_SEEN, pr)?;
        let Some((decision, why)) = ShortClearRule::decide_hide_refused_report(
            pr,
            picture.hide_refused.first().map(String::as_str),
            at,
            seen.as_deref(),
        ) else {
            return Ok(());
        };
        let mut error = Report::new(
            "old notes",
            "warning",
            &format!("an old note of PR Watch on {pr} could not be hidden"),
        );
        error.detail = Some(why);
        error.repo = Some(repo.name.to_string());
        error.pr = i64::try_from(PrKey::parts_of(pr).1.get()).ok();
        error.send(state_dir);
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &decision.changes)
        .map(|_| ())
        .map_err(ShellError::into_failure)
    }

    fn clear(
        &self,
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repo: &Repo,
        kind: &Kind,
        picture: &Picture,
    ) -> Result<(), Failure> {
        if !ShortClearRule::should_clear(picture.merged, picture.closed, (kind.gone)(picture)) {
            return Ok(());
        }
        let at = kind.slot(&picture.key);
        let kept = keep::Keep::on(ctx.conn)
            .note_get(LOOK_COMMENT, &at)?
            .map(|raw| Left::read(&raw).id);
        let kept_refs: Vec<KeptComment<'_>> = picture
            .kept_comments
            .iter()
            .map(|(id, marker)| KeptComment { id, marker })
            .collect();
        let ids = ShortClearRule::collect_ids(kept.as_deref(), &kept_refs, kind.marker);
        if ids.is_empty() {
            return Ok(());
        }
        let Some(writes) = self.writes else {
            return Ok(());
        };
        let (down, still_up): (Vec<String>, Vec<String>) = ids
            .into_iter()
            .partition(|id| Stale { kind, id }.take_down(writes, repo, picture, state_dir));
        if !down.is_empty() {
            Picture::comments_down(ctx, &picture.key, &down)?;
        }
        let decision = ShortClearRule::decide_clear_note(
            LOOK_COMMENT,
            &at,
            kept.is_some(),
            still_up.is_empty(),
        );
        if decision.changes.is_empty() {
            return Ok(());
        }
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &decision.changes)
        .map(|_| ())
        .map_err(ShellError::into_failure)
    }
}

#[cfg(test)]
#[path = "tests/shortclear.rs"]
mod tests;
