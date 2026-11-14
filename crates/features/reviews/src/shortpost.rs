//! What a short pass leaves on GitHub: one comment on the PR, and the one it left before gone. Nothing is posted unless
//! gh posts as you.

use prw_core::github::Github;
use prw_core::keep;
use prw_core::pass::PassEvent;
use prw_core::prkey::PrKey;
use prw_core::settings::Repo;
use prw_core::statedir::StateDir;
use prw_core::table::Who;
use prw_core::wire::{refused, Failure};
use prw_pr::engine::Ctx;

use crate::hung::Hung;
use crate::pass::ReviewPass;
use crate::short;
use crate::view::View;

/// The note of the comment a kind left on a PR (key: `<kind key>/<PR>`).
const COMMENT: &str = "short-comment";

/// Where a short session writes its file (the session's own folder).
pub fn file_of(state_dir: &StateDir, session: &str, name: &str) -> std::path::PathBuf {
    state_dir.join("jobs").join(session).join(name)
}

/// The short pass of kind `kind` runs on `key`, or why this word refuses.
pub fn running(ctx: &Ctx, kind: &short::Kind, key: &str) -> Result<(), Failure> {
    match short::of(ctx.conn, key) {
        Some((found, _)) if found.key == kind.key => Ok(()),
        _ => Err(refused(format!(
            "no {} runs on {key}: this word is for the session of one",
            kind.noun
        ))),
    }
}

/// `body` is posted as a comment of the PR; the comment this kind left before is deleted after. Returns a line.
pub fn replace(
    ctx: &mut Ctx,
    state_dir: &StateDir,
    (repo, pr): (&Repo, &PrKey),
    (kind, body): (&short::Kind, &str),
) -> Result<String, Failure> {
    if !prw_errors::login::confirmed(state_dir, repo) {
        return Err(refused(
            "not posted: gh does not post as you on this host".to_string(),
        ));
    }
    let key = pr.to_string();
    let at = format!("{}/{key}", kind.key);
    let earlier = keep::note_get(ctx.conn, COMMENT, &at)?;
    let github = Github::find().map_err(|why| refused(format!("not posted: {why}")))?;
    let id = github
        .pr(repo, pr.number())
        .note(body)
        .landed()
        .map_err(|why| refused(format!("not posted: {why}")))?;
    keep::note_put(ctx.conn, COMMENT, &at, &id)?;
    let mut said = format!("{key}: the {} posted as one PR comment ({id})", kind.noun);
    if let Some(old) = earlier {
        match github.delete_comment(repo, &old).landed() {
            Ok(_) => said.push_str(", the earlier one deleted"),
            Err(why) => prw_core::log::action(&format!(
                "{key}: the earlier {} comment was not deleted: {why}",
                kind.noun
            )),
        }
    }
    prw_core::log::action(&said);
    Ok(format!("{said}\n"))
}

/// The short pass has said its end word (or nothing to post): it is over at once. Its pass is Ended (a short pass keeps no run), its
/// worker is free, no head is marked read and its session stays as it is.
pub fn finish(
    ctx: &mut Ctx,
    state_dir: &StateDir,
    key: &str,
    session: &str,
) -> Result<(), Failure> {
    let pass = ReviewPass::of(key);
    if pass.state(ctx)?.as_deref() != Some("running") {
        return Ok(());
    }
    let head = Hung::ended_head(ctx, key)?;
    pass.advance(ctx, PassEvent::Done, Who::Session(session))?;
    pass.ended_on(ctx, &head)?;
    View::write(ctx, state_dir)
}
