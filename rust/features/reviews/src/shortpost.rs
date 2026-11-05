//! What a short pass leaves on GitHub: one comment on the PR, and the one it left before gone. Nothing is posted unless
//! gh posts as you.
use std::path::Path;

use prw_core::keep;
use prw_core::settings::Repo;
use prw_core::wire::{refused, Failure};
use prw_pr::engine::Ctx;

use crate::{github, short};

/// The note of the comment a kind left on a PR (key: `<kind key>/<PR>`).
const COMMENT: &str = "short-comment";

/// Where a short session writes its file (the session's own folder).
pub fn file_of(state_dir: &Path, session: &str, name: &str) -> std::path::PathBuf {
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
    state_dir: &Path,
    (repo, number): (&Repo, u64),
    (kind, body): (&short::Kind, &str),
) -> Result<String, Failure> {
    if !prw_errors::login::confirmed(state_dir, repo) {
        return Err(refused(
            "not posted: gh does not post as you on this host".to_string(),
        ));
    }
    let key = format!("{}#{number}", repo.name);
    let at = format!("{}/{key}", kind.key);
    let earlier = keep::note_get(ctx.conn, COMMENT, &at)?;
    let id =
        github::note(repo, number, body).map_err(|why| refused(format!("not posted: {why}")))?;
    keep::note_put(ctx.conn, COMMENT, &at, &id)?;
    let mut said = format!("{key}: the {} posted as one PR comment ({id})", kind.noun);
    if let Some(old) = earlier {
        match github::delete_comment(repo, &old) {
            Ok(()) => said.push_str(", the earlier one deleted"),
            Err(why) => prw_core::log::action(&format!(
                "{key}: the earlier {} comment was not deleted: {why}",
                kind.noun
            )),
        }
    }
    prw_core::log::action(&said);
    Ok(format!("{said}\n"))
}
