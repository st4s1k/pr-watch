use prw_core::config::Settings;
use prw_core::githost::GitHost;
use prw_core::hosterror::HostError;
use prw_core::log;
use prw_errors::Report;
use prw_pr::engine::{Ctx, PR};
use prw_pr::picture::Picture;
use prw_store::keep;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;

use crate::short::{Kind, Left, COMMENT, KINDS};

const OUT_OF_DATE: &str = "<!-- pr-watch:out-of-date -->";
const HIDE_REFUSED_SEEN: &str = "hide-refused-seen";

struct Stale<'a> {
    kind: &'a Kind,
    id: String,
}

impl Stale<'_> {
    fn take_down(
        &self,
        writes: &dyn GitHost,
        repo: &Repo,
        picture: &Picture,
        state_dir: &StateDir,
    ) -> bool {
        let (kind, id) = (self.kind, self.id.as_str());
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
            let picture = ctx.picture(&key)?;
            let Some(repo) = key
                .parse::<PrKey>()
                .ok()
                .and_then(|pr| pr.repo_name())
                .and_then(|name| settings.repo(&name))
            else {
                continue;
            };
            Self::report_hide_refused(ctx, state_dir, &repo, &picture)?;
            if picture.mine {
                continue;
            }
            for kind in &KINDS {
                self.clear(ctx, state_dir, &repo, kind, &picture)?;
            }
        }
        Ok(())
    }

    fn report_hide_refused(
        ctx: &Ctx,
        state_dir: &StateDir,
        repo: &Repo,
        picture: &Picture,
    ) -> Result<(), Failure> {
        let Some(why) = picture.hide_refused.first() else {
            return Ok(());
        };
        let pr = &picture.key;
        let keep = keep::Keep::on(ctx.conn);
        let at = keep.picture_at(PR, pr)?.unwrap_or(0).to_string();
        if keep.note_get(HIDE_REFUSED_SEEN, pr)?.as_deref() == Some(at.as_str()) {
            return Ok(());
        }
        let mut error = Report::new(
            "old notes",
            "warning",
            &format!("an old note of PR Watch on {pr} could not be hidden"),
        );
        error.detail = Some(why.clone());
        error.repo = Some(repo.name.to_string());
        error.pr = i64::try_from(PrKey::parts_of(pr).1.get()).ok();
        error.send(state_dir);
        keep.note_put(HIDE_REFUSED_SEEN, pr, &at)
    }

    fn clear(
        &self,
        ctx: &mut Ctx,
        state_dir: &StateDir,
        repo: &Repo,
        kind: &Kind,
        picture: &Picture,
    ) -> Result<(), Failure> {
        if !(picture.merged || picture.closed || (kind.gone)(picture)) {
            return Ok(());
        }
        let at = format!("{}/{}", kind.key, picture.key);
        let kept = keep::Keep::on(ctx.conn)
            .note_get(COMMENT, &at)?
            .map(|raw| Left::read(&raw).id);
        let mut ids: Vec<String> = kept.iter().cloned().collect();
        for (id, marker) in &picture.kept_comments {
            if marker == kind.marker && !ids.contains(id) {
                ids.push(id.clone());
            }
        }
        if ids.is_empty() {
            return Ok(());
        }
        let Some(writes) = self.writes else {
            return Ok(());
        };
        let mut down = true;
        for id in ids {
            down &= Stale { kind, id }.take_down(writes, repo, picture, state_dir);
        }
        if down && kept.is_some() {
            keep::Keep::on(ctx.conn).note_del(COMMENT, &at)?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/shortclear.rs"]
mod tests;
