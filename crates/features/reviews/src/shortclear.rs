//! Taking down what a short pass left once its cause is gone (`short.rs` has the kinds): the conflict comment when the
//! PR has no conflict, the failing-checks comment when every required check is green at the head; both when the PR
//! merged or closed. A comment is deleted; GitHub's refusal edits it to one out-of-date line instead, and a refusal of
//! both is one Errors record (the same one at each check, so it is not recorded again).

use prw_core::config::Settings;
use prw_core::github::Github;
use prw_core::keep;
use prw_core::log;
use prw_core::prkey::PrKey;
use prw_core::settings::Repo;
use prw_core::statedir::StateDir;
use prw_core::wire::Failure;
use prw_errors::Report;
use prw_pr::engine::{Ctx, PR};
use prw_pr::picture::Picture;

use crate::short::{Kind, Left, COMMENT, KINDS};

/// The marker an out-of-date comment carries: no kind looks for it.
const OUT_OF_DATE: &str = "<!-- pr-watch:out-of-date -->";

/// One comment of a kind on a PR whose cause is gone.
struct Stale<'a> {
    kind: &'a Kind,
    id: String,
}

impl Stale<'_> {
    /// Deleted, or edited to the out-of-date line when GitHub refuses; true when it is down or out of date.
    fn take_down(
        &self,
        github: &Github,
        repo: &Repo,
        picture: &Picture,
        state_dir: &StateDir,
    ) -> bool {
        let (kind, id) = (self.kind, self.id.as_str());
        let Err(refused) = github.delete_comment(repo, id).landed() else {
            return true;
        };
        let line = (kind.out_of_date)(&picture.head);
        let edited = github
            .edit_comment(repo, id, &format!("{OUT_OF_DATE}\n{line}"))
            .landed();
        let Err(not_edited) = edited else {
            return true;
        };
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
        error.repo = Some(repo.name.clone());
        error.pr = i64::try_from(number).ok();
        error.send(state_dir);
        false
    }
}

/// What each check does to the comments of the short passes.
pub struct Clear;

impl Clear {
    /// Every PR of someone else with a comment of a kind whose cause is gone loses it.
    pub fn run(ctx: &mut Ctx, state_dir: &StateDir) -> Result<(), Failure> {
        let settings = Settings::of(state_dir);
        for key in keep::Keep::on(ctx.conn).picture_keys(PR)? {
            let picture = ctx.picture(&key)?;
            let Some(repo) = PrKey::repo_of(&key).and_then(|name| settings.repo(name)) else {
                continue;
            };
            Self::report_hide_refused(state_dir, &repo, &picture);
            if picture.mine {
                continue;
            }
            for kind in &KINDS {
                Self::clear(ctx, state_dir, &repo, kind, &picture)?;
            }
        }
        Ok(())
    }

    /// A refusal to hide an old note is one Errors record (the same one at each check).
    fn report_hide_refused(state_dir: &StateDir, repo: &Repo, picture: &Picture) {
        let Some(why) = picture.hide_refused.first() else {
            return;
        };
        let pr = &picture.key;
        let mut error = Report::new(
            "old notes",
            "warning",
            &format!("an old note of PR Watch on {pr} could not be hidden"),
        );
        error.detail = Some(why.clone());
        error.repo = Some(repo.name.clone());
        error.pr = i64::try_from(PrKey::parts_of(pr).1).ok();
        error.send(state_dir);
    }

    fn clear(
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
        let Ok(github) = Github::find() else {
            return Ok(());
        };
        let mut down = true;
        for id in ids {
            down &= Stale { kind, id }.take_down(&github, repo, picture, state_dir);
        }
        if down && kept.is_some() {
            keep::Keep::on(ctx.conn).note_del(COMMENT, &at)?;
        }
        Ok(())
    }
}
