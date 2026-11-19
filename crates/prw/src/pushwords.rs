//! The words of what prw does to a PR's branch: `prw checkout`, `prw fixes-staged`, `prw reply`, `prw pr-edit`, `prw switch`. The
//! PR is parsed in prw-core; here they print the answer; what they do is in prw-push. A number that is none is said
//! where each word read it before: after the db opens, and for `pr-edit` after the session is known.
use prw_core::action::Parsed;
use prw_core::github::Edit;
use prw_core::keep;
use prw_core::prkey::PrKey;
use prw_core::wire::{self, refused, usage, Args, Reply};
use prw_push::checkout::{Checkout, Press};
use prw_push::fixes::Staged;
use prw_push::note::PushNote;
use prw_push::predit::Ask;
use prw_push::reply::ReplyDraft;
use serde_json::json;

use crate::app::App;

/// The switches a card keeps.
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
        let folder = Checkout::run(&ctx, self.app.state_dir(), &pr?)?;
        Ok(format!("{}\n", folder.display()))
    }

    /// `prw checkout-keep` and `prw checkout-throw`: the unsaved changes of a PR's checkout that no session works in.
    pub fn checkout_press(&self, pr: Parsed<PrKey>, how: Press) -> Reply {
        let mut conn = self.app.open()?;
        let ctx = self.app.ctx(&mut conn);
        let folder = Checkout::press(&ctx, self.app.state_dir(), &pr?, how)?;
        Ok(format!("{}\n", folder.display()))
    }

    pub fn fixes_staged(&self, pr: Parsed<PrKey>) -> Reply {
        let args = self.args;
        let note = args.flag("--note").map(PushNote::read).transpose()?;
        let mut conn = self.app.open()?;
        let mut ctx = self.app.ctx(&mut conn);
        let state_dir = self.app.state_dir();
        let pr = pr?;
        let staged = Staged::run(
            &mut ctx,
            state_dir,
            &pr,
            args.flag("--folder"),
            note.as_deref(),
            prw_reviews::Rules::private_review_on(state_dir, pr.repo()),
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
        // the ids of one answer, comma between: each gets it
        id.split(',')
            .map(|id| prw_fix::items::Items::reply(&mut ctx, &on, (id, text)))
            .collect()
    }

    /// `prw pr-edit <repo#number> [--title <text>] [--body-file <file>] [--base <branch>]`: a session asks PR Watch to edit
    /// its PR: one PR Watch started, or from a plain shell the session of yours that holds the PR.
    pub fn pr_edit(&self, pr: Parsed<PrKey>) -> Reply {
        let args = self.args;
        let session = std::env::var("PR_WATCH_BACKGROUND").ok();
        // the key as PR Watch stores it, `<short name>#<number>`, whichever way the repo was typed
        let pr = pr?;
        let pr = match self.app.watched(pr.repo()) {
            Ok(repo) => PrKey::new(repo.name, pr.number()),
            Err(_) => pr,
        };
        for flag in ["--title", "--body-file", "--base"] {
            if args.has(flag) && args.flag(flag).is_none() {
                return Err(usage(format!("{flag} needs a value")));
            }
        }
        let mut conn = self.app.open()?;
        let mut ctx = self.app.ctx(&mut conn);
        Ask {
            ctx: &mut ctx,
            state_dir: self.app.state_dir(),
            pr: &pr,
            session: session.as_deref(),
        }
        .run(&Edit {
            title: args.flag("--title"),
            body_file: args.flag("--body-file"),
            base: args.flag("--base"),
        })
    }

    /// `prw reply <repo> <pr> <id> --drop`: the reply drafted for a teammate's comment is taken back.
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
                    "usage: prw switch <repo#pr> auto_push|auto_fix|auto_rebase|auto_merge|solve_conflicts on|off",
                )),
            };
        key.parse::<PrKey>()?;
        keep::Keep::on(&self.app.open()?).put_switch(key, name, on)?;
        Ok(format!("{key}: {name} {value}\n"))
    }
}
