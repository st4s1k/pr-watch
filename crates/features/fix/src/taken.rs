//! Once PR Watch's fix session takes a PR from your session, the words your session still says on it (`prw ack`,
//! `settled`, `reply`, `claim`) are refused: two sessions would fix the same review. The fix session's own words pass.
use prw_core::prkey::PrKey;
use prw_core::session::Kind;
use prw_core::wire::{refused, Failure};
use prw_pr::engine::Ctx;
use prw_pr::request::PullRequest;
use prw_sessions::record::Record;

/// The PR the words are said on.
pub struct Taken<'a>(pub &'a PrKey);

impl Taken<'_> {
    /// Refuses the word of a session that is not PR Watch's fix session when the fix session holds the PR now.
    pub fn refuse_yours(&self, ctx: &Ctx) -> Result<(), Failure> {
        let pr = self.0;
        let key = pr.to_string();
        let Some(row) = PullRequest::read(ctx, &key)? else {
            return Ok(());
        };
        if !ctx.fix_took(&key, row.kept().since) || self.by_the_fix_session(ctx) {
            return Ok(());
        }
        Err(refused(format!(
            "{} #{} is taken: PR Watch's own session fixes it now",
            pr.repo(),
            pr.number()
        )))
    }

    /// Whether the word comes from a session PR Watch started for fixing.
    fn by_the_fix_session(&self, ctx: &Ctx) -> bool {
        std::env::var("PR_WATCH_BACKGROUND")
            .ok()
            .and_then(|id| Record::get(ctx.conn, &id).ok().flatten())
            .is_some_and(|one| one.kind == Kind::Fix)
    }
}
