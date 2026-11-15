//! A conflict on a PR that a session of yours holds is that session's: it is told once, and PR Watch starts no rebase
//! and no conflict session there. The session rebases and runs `prw fixes-staged`; PR Watch pushes with a lease.
use prw_core::log;
use prw_core::statedir::StateDir;
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_sessions::once::Once;
use prw_sessions::owner::Owner;

pub(crate) struct Told<'a> {
    pub state_dir: &'a StateDir,
    pub key: &'a str,
    pub picture: &'a Picture,
}

impl Told<'_> {
    /// Tell the session of yours that holds the PR of its conflict, once per base head (as an item of the holder's told notes). True when a session of yours
    /// is on the PR and was told now or before; false when none can be told (the check logs it left alone).
    pub(crate) fn tell(&self, ctx: &mut Ctx) -> bool {
        let Told {
            state_dir,
            key,
            picture,
        } = self;
        let Some(one) =
            Owner::of(key, &picture.ticket, &picture.branch).holder(ctx.conn, state_dir)
        else {
            return false;
        };
        let tip = if picture.tip.is_empty() {
            &picture.base
        } else {
            &picture.tip
        };
        let id = format!("conflict-{tip}");
        if Once::at(ctx.conn, key, &id).is_some() {
            return true;
        }
        let repo = key.split('#').next().unwrap_or(key);
        let number = key.rsplit('#').next().unwrap_or_default();
        let (base, branch) = (&picture.base, &picture.branch);
        let text = format!(
            "{key} conflicts with {base} at {tip}. Your session holds it, so PR Watch starts no rebase. Rebase \
             `{branch}` onto origin/{base}, solve each file, run the tests, `git add` your fixes, then run \
             `prw fixes-staged {repo} {number} --folder <your folder>`. PR Watch pushes it with a lease on \
             origin's head."
        );
        let ids = [id];
        let sent = Once {
            state_dir,
            key,
            ids: &ids,
            one: &one,
        }
        .send(ctx, &text);
        if sent {
            log::action(&format!(
                "{key}: {} told of the conflict with {base} {tip}",
                one.name
            ));
        }
        sent
    }
}
