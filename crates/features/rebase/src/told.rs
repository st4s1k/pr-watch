//! A conflict, or a fall Behind main, on a PR that a session of yours holds is told to that session once, and PR Watch
//! starts no rebase and no conflict session there. For a conflict the session rebases and runs `prw fixes-staged`;
//! PR Watch pushes with a lease. For a fall Behind main it rebases and pushes.
use prw_core::log;
use prw_core::statedir::StateDir;
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_sessions::listed::Listed;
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
    pub(crate) fn conflict(&self, ctx: &mut Ctx) -> bool {
        let Some(one) = self.holder(ctx) else {
            return false;
        };
        let picture = self.picture;
        let tip = if picture.tip.is_empty() {
            &picture.base
        } else {
            &picture.tip
        };
        let key = self.key;
        let (repo, number) = self.pr();
        let (base, branch) = (&picture.base, &picture.branch);
        let text = format!(
            "{key} conflicts with {base} at {tip}. Your session holds it, so PR Watch starts no rebase. Rebase \
             `{branch}` onto origin/{base}, solve each file, run the tests, `git add` your fixes, then run \
             `prw fixes-staged {repo} {number} --folder <your folder>`. PR Watch pushes it with a lease on \
             origin's head."
        );
        let said = format!("told of the conflict with {base} {tip}");
        self.once(ctx, &one, format!("conflict-{tip}"), &text, &said)
    }

    /// Tell the session of yours that holds the PR of its fall Behind main, once per stay (`stay` is when the stay
    /// began). A session at a prompt is not told: the first check after the prompt does.
    pub(crate) fn behind(&self, ctx: &mut Ctx, stay: i64) -> bool {
        let Some(one) = self.holder(ctx) else {
            return false;
        };
        if one.waiting {
            return false;
        }
        let key = self.key;
        let (base, branch) = (&self.picture.base, &self.picture.branch);
        let text = format!(
            "{key} is Behind main: origin/{base} moved on. Your session holds it, so PR Watch does not rebase it. \
             Rebase `{branch}` onto origin/{base} and push it."
        );
        self.once(
            ctx,
            &one,
            format!("behind-{stay}"),
            &text,
            "told it is Behind main",
        )
    }

    fn holder(&self, ctx: &Ctx) -> Option<Listed> {
        let picture = self.picture;
        Owner::of(self.key, &picture.ticket, &picture.branch).holder(ctx.conn, self.state_dir)
    }

    fn pr(&self) -> (&str, &str) {
        let key = self.key;
        (
            key.split('#').next().unwrap_or(key),
            key.rsplit('#').next().unwrap_or_default(),
        )
    }

    /// Send `text` under `id` unless it was told before. True when it was told now or before.
    fn once(&self, ctx: &mut Ctx, one: &Listed, id: String, text: &str, said: &str) -> bool {
        let key = self.key;
        if Once::at(ctx.conn, key, &id).is_some() {
            return true;
        }
        let ids = [id];
        let sent = Once {
            state_dir: self.state_dir,
            key,
            ids: &ids,
            one,
        }
        .send(ctx, text);
        if sent {
            log::action(&format!("{key}: {} {said}", one.name));
        }
        sent
    }
}
