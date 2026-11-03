//! A repo's old long name (`acme/orders#202`) is not a row's name any more: at the start of a check each such row
//! folds into the row under the repo's short name (`orders#202`), so one PR has one row.
use prw_core::door;
use prw_core::fold::fold;
use prw_core::settings::Repo;
use prw_core::wire::Failure;
use prw_pr::engine::{Ctx, PR};

/// Fold every row under a watched repo's long name into the short-name row.
pub fn fold_all(ctx: &mut Ctx, repos: &[Repo]) -> Result<(), Failure> {
    let kept = door::list(ctx.conn, ctx.reg, Some(PR))?;
    for repo in repos.iter().filter(|repo| repo.repo != repo.name) {
        let prefix = format!("{}#", repo.repo);
        for old in kept.iter().filter_map(|row| row.key.strip_prefix(&prefix)) {
            fold(
                ctx.conn,
                &format!("{prefix}{old}"),
                &format!("{}#{old}", repo.name),
            )?;
        }
    }
    Ok(())
}
