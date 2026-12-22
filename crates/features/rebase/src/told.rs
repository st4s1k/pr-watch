use prw_core::cli::provider::Provider;
use prw_core::git::Git;
use prw_core::log;
use prw_pr::engine::Ctx;
use prw_pr::picture::Picture;
use prw_sessions::listed::Listed;
use prw_sessions::once::Once;
use prw_sessions::owner::{Looked, Owner};
use prw_types::statedir::StateDir;

pub(crate) struct Told<'a> {
    pub state_dir: &'a StateDir,
    pub key: &'a str,
    pub picture: &'a Picture,
    pub git: Option<&'a dyn Git>,
    pub claude: &'a dyn Provider,
    pub looked: &'a Looked,
}

impl Told<'_> {
    pub(crate) fn conflict(&self, ctx: &mut Ctx) -> bool {
        let Some(one) = self.holder(ctx) else {
            return false;
        };
        let picture = self.picture;
        let tip = picture
            .tip
            .as_ref()
            .map_or(picture.base.as_str(), prw_types::CommitSha::as_str);
        let key = self.key;
        let (repo, number) = self.pr();
        let (base, branch) = (&picture.base, &picture.branch);
        let text = format!(
            "{key} conflicts with {base} at {tip}. Your session holds it, so PR Watch starts no rebase. Rebase \
             `{branch}` onto origin/{base}, solve each file, run the tests, `git add` your fixes, then run \
             `ticket-workflow fixes-staged {repo} {number} --folder <your folder>`. PR Watch pushes it with a lease on \
             origin's head."
        );
        let said = format!("told of the conflict with {base} {tip}");
        self.once(ctx, &one, format!("conflict-{tip}"), &text, &said)
    }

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
        Owner::of(self.key, picture.ticket.as_ref(), &picture.branch, self.git)
            .holder_in(self.looked, ctx.conn, self.state_dir)
            .unwrap_or_else(|why| {
                log::action(&format!(
                    "{}: your session was not told: {}",
                    self.key, why.line
                ));
                None
            })
    }

    fn pr(&self) -> (&str, &str) {
        let key = self.key;
        (
            key.split('#').next().unwrap_or(key),
            key.rsplit('#').next().unwrap_or_default(),
        )
    }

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
            link: self.claude,
        }
        .send(ctx, text);
        if sent {
            log::action(&format!("{key}: {} {said}", one.name));
        }
        sent
    }
}
