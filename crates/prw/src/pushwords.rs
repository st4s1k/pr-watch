use prw_core::action::{Button, Parsed};
use prw_core::gitcli::GitCli;
use prw_core::github::{Edit, Github};
use prw_core::keep;
use prw_core::prkey::PrKey;
use prw_core::wire::{self, refused, usage, Args, Reply};
use prw_fix::press::Press as FixPress;
use prw_push::checkout::{Checkout, Press};
use prw_push::fixes::Stage;
use prw_push::note::PushNote;
use prw_push::predit::Ask;
use prw_push::reply::ReplyDraft;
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
        let git = GitCli::find().map_err(refused)?;
        let github = Github::find().map_err(refused)?;
        let folder = Checkout::of(self.app.state_dir(), &git, &github).run(&ctx, &pr)?;
        Ok(format!("{}\n", folder.display()))
    }

    pub fn checkout_press(&self, pr: Parsed<PrKey>, how: Press) -> Reply {
        let mut conn = self.app.open()?;
        let ctx = self.app.ctx(&mut conn);
        let pr = pr?;
        let git = GitCli::find().map_err(usage)?;
        let github = Github::find().map_err(usage)?;
        let checkout = Checkout::of(self.app.state_dir(), &git, &github);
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
        let git = GitCli::find().map_err(usage)?;
        let github = Github::find().map_err(usage)?;
        let staged = Stage::of(&git, &github).run(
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
        id.split(',')
            .map(|id| prw_fix::items::Items::reply(&mut ctx, &on, id, text))
            .collect()
    }

    pub fn pr_edit(&self, pr: Parsed<PrKey>) -> Reply {
        let args = self.args;
        let session = std::env::var("PR_WATCH_BACKGROUND").ok();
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
        let github = Github::find().map_err(usage)?;
        Ask {
            ctx: &mut ctx,
            state_dir: self.app.state_dir(),
            pr: &pr,
            session: session.as_deref(),
            branches: &github,
            writes: &github,
            reads: &github,
        }
        .run(&Edit {
            title: args.flag("--title").map(String::from),
            body_file: args.flag("--body-file").map(String::from),
            base: args.flag("--base").map(String::from),
        })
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
                    "usage: prw switch <repo#pr> auto_push|auto_fix|auto_rebase|auto_merge|solve_conflicts on|off",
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
