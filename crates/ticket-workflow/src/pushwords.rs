use prw_action::action::{Button, Parsed};
use prw_action::wire::{self, Args};
use prw_fix::press::Press as FixPress;
use prw_push::checkout::{Checkout, Press};
use prw_push::fixes::Stage;
use prw_push::note::PushNote;
use prw_push::predit::{self, Ask};
use prw_push::reply::ReplyDraft;
use prw_reviews::CommentEdit;
use prw_settings::prauto::PrAuto;
use prw_store::caller::Caller;
use prw_store::keep;
use prw_types::failure::{refused, usage, Reply};
use prw_types::prkey::PrKey;
use serde_json::json;

use crate::app::App;
use crate::buttonwords::ButtonWords;

const SWITCHES: [&str; 5] = [
    "auto_push",
    "auto_fix",
    "auto_rebase",
    "auto_merge",
    "solve_conflicts",
];

pub struct PushWords<'a> {
    pub(crate) app: &'a App,
    pub(crate) args: &'a Args,
}

impl PushWords<'_> {
    pub fn checkout(&self, pr: Parsed<PrKey>) -> Reply {
        let mut conn = self.app.open()?;
        let ctx = self.app.ctx(&mut conn);
        let pr = pr?;
        let adapters = self.app.adapters();
        let git = adapters.git_or().map_err(refused)?;
        let branches = adapters.host_or().map_err(refused)?;
        let folder = Checkout::of(self.app.state_dir(), git, branches).run(&ctx, &pr)?;
        Ok(format!("{}\n", folder.display()))
    }

    pub fn checkout_press(&self, pr: Parsed<PrKey>, how: Press) -> Reply {
        let mut conn = self.app.open()?;
        let ctx = self.app.ctx(&mut conn);
        let pr = pr?;
        let adapters = self.app.adapters();
        let git = adapters.git_or().map_err(usage)?;
        let branches = adapters.host_or().map_err(usage)?;
        let checkout = Checkout::of(self.app.state_dir(), git, branches);
        let folder = checkout.press(&ctx, &pr, how)?;
        Ok(format!("{}\n", folder.display()))
    }

    pub fn fixes_staged(&self, pr: Parsed<PrKey>) -> Reply {
        let args = self.args;
        let note = args.flag("--note").map(PushNote::read).transpose()?;
        let mut conn = self.app.open()?;
        let mut ctx = self.app.ctx(&mut conn);
        let state_dir = self.app.state_dir();
        let pr = pr?;
        let adapters = self.app.adapters();
        let git = adapters.git_or().map_err(usage)?;
        let writes = adapters.host_or().map_err(usage)?;
        let reads = adapters.host_or().map_err(usage)?;
        let branches = adapters.host_or().map_err(usage)?;
        let board = adapters.board();
        let private_review_on = PrAuto::of(ctx.conn, state_dir, &pr.to_string(), "", true).on;
        let staged = Stage::of(
            git,
            writes,
            reads,
            branches,
            adapters.sessions(),
            adapters.programs(),
            board.signed_in().then_some(board),
        )
        .with_account(adapters.host())
        .run(
            &mut ctx,
            state_dir,
            &pr,
            args.flag("--folder"),
            note.as_deref(),
            private_review_on,
        )?;
        Ok(if args.json() {
            let mut body = staged.answer.json();
            body["outcome"] = json!(staged.outcome);
            wire::json(body)
        } else {
            let said = match (staged.outcome, &staged.held) {
                (_, Some(why)) => format!("fixes staged, the push waits: {why}"),
                ("staged", _) => {
                    "fixes staged: the review reads them first, or Auto-push is off".to_string()
                }
                ("no_push", _) => {
                    "your fix is no commit, nothing is pushed: the item is done and the replies you wrote are posted".to_string()
                }
                ("lease_lost", _) => {
                    "fixes staged, someone pushed meanwhile: nothing pushed".to_string()
                }
                _ => "fixes staged and pushed".to_string(),
            };
            format!("{}: {said}\n", staged.answer.key)
        })
    }

    pub fn reply(&self, pr: Parsed<PrKey>, id: &str, text: &str) -> Reply {
        if ["--folder", "--diff", "--description"]
            .iter()
            .any(|flag| self.args.has(flag))
        {
            return Err(refused(prw_fix::items::GONE));
        }
        let mut conn = self.app.open()?;
        let mut ctx = self.app.ctx(&mut conn);
        let on = pr?;
        prw_fix::taken::Taken(&on).refuse_yours(&ctx)?;
        id.split(',')
            .map(|id| prw_fix::items::Items::reply(&mut ctx, &on, id, text))
            .collect()
    }

    pub fn pr_edit(&self, pr: Parsed<PrKey>) -> Reply {
        let pr = self.as_watched(pr?);
        let (edit, reviewers) = predit::asked(self.args)?;
        let mut conn = self.app.open()?;
        let caller = Caller::of(&conn);
        let mut ctx = self.app.ctx(&mut conn);
        let adapters = self.app.adapters();
        let done = Ask {
            ctx: &mut ctx,
            state_dir: self.app.state_dir(),
            pr: &pr,
            caller: &caller,
            branches: adapters.host_or().map_err(usage)?,
            writes: adapters.host_or().map_err(usage)?,
            reads: adapters.host_or().map_err(usage)?,
            git: adapters.git(),
            account: adapters.host(),
        }
        .run(&edit, &reviewers)?;
        for changed in done.changes {
            changed.show(&mut conn, self.app.state_dir(), &caller)?;
        }
        done.said
    }

    pub fn pr_comment(&self, pr: Parsed<PrKey>, id: Option<&str>) -> Reply {
        let pr = self.as_watched(pr?);
        let Some(id) = id else {
            let file = self.args.flag("--body-file").ok_or_else(|| {
                usage("usage: ticket-workflow pr-comment <repo#number> --body-file <file>")
            })?;
            let body = std::fs::read_to_string(file)
                .map_err(|why| refused(format!("--body-file cannot be read: {why}")))?;
            if body.trim().is_empty() {
                return Err(refused("--body-file is empty: a comment needs words"));
            }
            let mut conn = self.app.open()?;
            let caller = Caller::of(&conn);
            let ctx = self.app.ctx(&mut conn);
            predit::SessionPr {
                ctx: &ctx,
                state_dir: self.app.state_dir(),
            }
            .check(&caller, &pr.to_string())?;
            let repo = self.app.watched(pr.repo())?;
            let comment_id = self
                .app
                .adapters()
                .host_or()
                .map_err(usage)?
                .comment(&repo, pr.number(), &body)
                .landed()
                .map_err(|why| refused(why.to_string()))?;
            return Ok(format!("{pr}: comment {comment_id} posted\n"));
        };
        let file = self.args.flag("--body-file").ok_or_else(|| {
            usage("usage: ticket-workflow pr-comment <repo#number> <id> --body-file <file>")
        })?;
        let body = std::fs::read_to_string(file)
            .map_err(|why| refused(format!("--body-file cannot be read: {why}")))?;
        let repo = self.app.watched(pr.repo())?;
        let mut conn = self.app.open()?;
        let caller = Caller::of(&conn);
        let adapters = self.app.adapters();
        let done = CommentEdit {
            conn: &mut conn,
            repo: &repo,
            pr: &pr,
            id,
            reads: adapters.host_or().map_err(usage)?,
            writes: adapters.host_or().map_err(usage)?,
        }
        .edit(&body)?;
        done.show(&mut conn, self.app.state_dir(), &caller)
    }

    pub fn pr_create(&self, repo_name: &str) -> Reply {
        let how = || {
            usage(
                "usage: ticket-workflow pr-create <repo> --head <h> --base <b> --title <t> --body-file <f> [--draft]",
            )
        };
        let head = self.args.flag("--head").ok_or_else(how)?;
        let base = self.args.flag("--base").ok_or_else(how)?;
        let title = self.args.flag("--title").ok_or_else(how)?;
        let body_file = self.args.flag("--body-file").ok_or_else(how)?;
        let draft = self.args.has("--draft");
        let repo = self.app.watched(repo_name)?;
        let url = self
            .app
            .adapters()
            .host_or()
            .map_err(usage)?
            .create_pr(
                &repo,
                head,
                base,
                title,
                std::path::Path::new(body_file),
                draft,
            )
            .landed()
            .map_err(|why| refused(why.to_string()))?;
        Ok(format!("{url}\n"))
    }

    pub fn pr_base(&self, pr: Parsed<PrKey>, base: &str) -> Reply {
        let base = base.trim();
        if base.is_empty() {
            return Err(usage(
                "usage: ticket-workflow pr-base <repo#number> <branch>",
            ));
        }
        let conn = self.app.open()?;
        if matches!(Caller::of(&conn), Caller::Session(_)) {
            return Err(refused("a session PR Watch started does not run pr-base"));
        }
        let pr = self.as_watched(pr?);
        let repo = self.app.watched(pr.repo())?;
        self.app
            .adapters()
            .host_or()
            .map_err(usage)?
            .set_base(&repo, pr.number(), base)
            .landed()
            .map_err(|why| refused(why.to_string()))?;
        Ok(format!("{pr}: base set to {base}\n"))
    }

    pub fn comment_edit(&self, repo_name: &str, id: &str) -> Reply {
        let file = self.args.flag("--body-file").ok_or_else(|| {
            usage("usage: ticket-workflow comment-edit <repo> <id> --body-file <file> [--inline]")
        })?;
        let body = std::fs::read_to_string(file)
            .map_err(|why| refused(format!("--body-file cannot be read: {why}")))?;
        if body.trim().is_empty() {
            return Err(refused("--body-file is empty: a comment needs words"));
        }
        let repo = self.app.watched(repo_name)?;
        let writes = self.app.adapters().host_or().map_err(usage)?;
        let wrote = if self.args.has("--inline") {
            writes.edit_inline(&repo, id, &body)
        } else {
            writes.edit_comment(&repo, id, &body)
        };
        wrote.landed().map_err(|why| refused(why.to_string()))?;
        Ok(format!("{repo_name}: comment {id} edited\n"))
    }

    pub fn comment_delete(&self, repo_name: &str, id: &str) -> Reply {
        let repo = self.app.watched(repo_name)?;
        self.app
            .adapters()
            .host_or()
            .map_err(usage)?
            .delete_comment(&repo, id)
            .landed()
            .map_err(|why| refused(why.to_string()))?;
        Ok(format!("{repo_name}: comment {id} deleted\n"))
    }

    fn as_watched(&self, pr: PrKey) -> PrKey {
        match self.app.watched(pr.repo()) {
            Ok(repo) => PrKey::new(repo.name, pr.number()),
            Err(_) => pr,
        }
    }

    pub fn reply_drop(&self, pr: Parsed<PrKey>, id: &str, text: &[&str]) -> Reply {
        if !text.is_empty() {
            return Err(usage(
                "say --drop alone: it takes back the draft, it writes none",
            ));
        }
        let mut conn = self.app.open()?;
        let mut ctx = self.app.ctx(&mut conn);
        ReplyDraft::discard(&mut ctx, &pr?, id)
    }

    pub fn switch(&self, key: &str, name: &str, value: &str) -> Reply {
        if !SWITCHES.contains(&name) {
            return Err(refused(format!(
                "{name} is not a switch: {}",
                SWITCHES.join(", ")
            )));
        }
        let on =
            match value {
                "on" => true,
                "off" => false,
                _ => return Err(usage(
                    "usage: ticket-workflow switch <repo#pr> auto_push|auto_fix|auto_rebase|auto_merge|solve_conflicts on|off",
                )),
            };
        let pr = key.parse::<PrKey>()?;
        let mut conn = self.app.open()?;
        let card = FixPress::card_switch(&self.app.ctx(&mut conn), &pr, name, on)?;
        if let Some(button) = card {
            let (app, args) = (self.app, self.args);
            return ButtonWords { app, args }.run(Ok(Button::Fix(button)));
        }
        keep::Keep::on(&conn).put_switch(key, name, on)?;
        Ok(format!("{key}: {name} {value}\n"))
    }
}
