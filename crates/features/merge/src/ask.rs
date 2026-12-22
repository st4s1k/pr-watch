use prw_core::githost::GitHost;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

use prw_core::config::Settings;
use prw_core::githost::Wrote;
use prw_core::log;
use prw_errors::Report;
use prw_pr::engine::{Asked, Ctx, REBASED_SAME};
use prw_pr::picture::Picture;
use prw_pr::readat::ReadAt;
use prw_store::keep;
use prw_store::shell::{Shell, ShellError};
use prw_types::failure::Failure;
use prw_types::settings::Repo;

use crate::rules::ask::{AskFirstSnap, AskRule, ExistingReview, FirstOutcome, PendingAsk};
use crate::Error;
use prw_pr::request::PullRequest;

pub(crate) const AGAIN: &str = "asked-again";
pub(crate) const GROUP_ASKED: &str = "asked-group";
const TURN: &str = "review-turn";
pub(crate) const DAYS: i64 = 30;
pub(crate) const GIVEN: [&str; 4] = ["APPROVED", "CHANGES_REQUESTED", "DISMISSED", "COMMENTED"];

pub(crate) struct Ask<'a> {
    repo: &'a Repo,
    read: ReadAt<&'a Picture>,
    host: &'a dyn GitHost,
}

impl Ask<'_> {
    pub(crate) fn run(ctx: &mut Ctx, host: &dyn GitHost) -> Result<(), Failure> {
        let settings = Settings::of(ctx.state_dir);
        let watched = settings.watched_with_logins(Some(host));
        let (first_on, again_on) = (
            settings.ask_reviewers(),
            settings.ask_again() && settings.working_at(ctx.now),
        );
        if !first_on && !again_on {
            return Ok(());
        }
        let mut keys = PullRequest::free_keys(ctx)?;
        keys.sort();
        PullRequest::each(ctx, &keys, |ctx, key| {
            let Some(repo) = key
                .parse::<PrKey>()
                .ok()
                .and_then(|pr| pr.repo_name())
                .and_then(|name| watched.iter().find(|r| r.name == name).cloned())
            else {
                return Ok(());
            };
            let picture = ctx.shared_picture(key)?;
            if !picture.mine || picture.flags.draft {
                return Ok(());
            }
            let Some(read) = ReadAt::of(picture.head.clone(), 0, &*picture) else {
                return Ok(());
            };
            let ask = Ask {
                repo: &repo,
                read,
                host,
            };
            if first_on {
                ask.first(ctx, &settings)?;
            }
            if again_on {
                ask.again(ctx)?;
            }
            Ok(())
        })
    }

    fn source(&self) -> String {
        format!("reviewers:{}", self.read.value.key)
    }

    fn number(&self) -> prw_types::PrNumber {
        self.read
            .value
            .key
            .parse::<PrKey>()
            .map_or(prw_types::PrNumber::default(), |pr| pr.number())
    }

    fn not_asked(&self, state_dir: &StateDir, why: &str) {
        let message = format!("{}: no reviewer asked: {why}", self.read.value.key);
        log::action(&message);
        let mut error = Report::new(&self.source(), "warning", &message);
        error.fix_hint = Some("The next check tries again.".into());
        error.recovers = true;
        error.send(state_dir);
    }

    fn request(&self, login: &str) -> Result<bool, Error> {
        let Ok(parsed) = login.parse::<prw_types::GitLogin>() else {
            return Ok(false);
        };
        let logins = [parsed];
        match self
            .host
            .request_reviewers(self.repo, self.number(), &logins)
        {
            Wrote::Done(_) | Wrote::Already => Ok(true),
            Wrote::Unsure(why) | Wrote::Unreached(why) => Err(Error::NoAnswer(why.to_string())),
            Wrote::Refused(_) => Ok(false),
        }
    }

    fn reviewers(&self, since: &str) -> Result<Vec<String>, Error> {
        let merged = self.host.merged_reviews(self.repo, since)?;
        Ok(AskRule::reviewers_from(&merged, self.repo.me.as_ref()))
    }

    fn first(&self, ctx: &mut Ctx, settings: &Settings) -> Result<(), Failure> {
        let (repo, picture) = (self.repo, self.read.value);
        let key = picture.key.as_str();
        let has_session = match &picture.ticket {
            Some(ticket) => prw_sessions::record::Record::of_ticket(ctx.conn, ticket)
                .map_err(prw_types::failure::usage)?
                .is_some(),
            None => false,
        };
        let snap = ReadAt::of(
            Some(self.read.head.clone()),
            0,
            AskFirstSnap {
                key: key.to_string(),
                already_asked: Asked::get(ctx.conn, key)?.is_some(),
                has_session,
                group_started: keep::Keep::on(ctx.conn)
                    .note_get(GROUP_ASKED, key)?
                    .is_some(),
                existing: ExistingReview {
                    requested: !picture.requested.is_empty(),
                    by_person: AskRule::has_person_review(picture, repo.me.as_ref()),
                },
                group: settings.reviewer_group(&repo.name),
                now: ctx.now,
            },
        );
        let Some(snap) = snap else {
            return Ok(());
        };
        let since = match AskRule::decide_first(&snap) {
            FirstOutcome::Nothing => return Ok(()),
            FirstOutcome::MarkSeen(decision) => {
                Shell {
                    reg: ctx.reg,
                    now: ctx.now,
                }
                .apply_changes(ctx.conn, &decision.changes)
                .map_err(ShellError::into_failure)?;
                return Ok(());
            }
            FirstOutcome::Group { group, logins } => {
                let fresh = ctx.fresh_picture(key)?;
                if fresh.flags.draft || !fresh.requested.is_empty() {
                    return Ok(());
                }
                return self.group(ctx, &group, logins);
            }
            FirstOutcome::Rotate { since } => {
                let fresh = ctx.fresh_picture(key)?;
                if fresh.flags.draft || !fresh.requested.is_empty() {
                    return Ok(());
                }
                since
            }
        };
        let names = match self.reviewers(&since) {
            Ok(names) => names,
            Err(why) => {
                self.not_asked(ctx.state_dir, &why.to_string());
                return Ok(());
            }
        };
        let last = keep::Keep::on(ctx.conn)
            .note_get(TURN, repo.name.as_str())?
            .unwrap_or_default();
        for login in AskRule::in_turn(names, &last) {
            let asked = match self.request(&login) {
                Ok(asked) => asked,
                Err(why) => {
                    self.not_asked(ctx.state_dir, &why.to_string());
                    return Ok(());
                }
            };
            prw_errors::Record::recovered(ctx.state_dir, &self.source());
            keep::Keep::on(ctx.conn).note_put(TURN, repo.name.as_str(), &login)?;
            if asked {
                Asked::set(ctx.conn, key, &login)?;
                log::action(&format!("{key}: asked {login} to review"));
                return Ok(());
            }
        }
        Asked::set(ctx.conn, key, "nobody")
    }

    fn group(&self, ctx: &mut Ctx, group: &str, logins: Vec<String>) -> Result<(), Failure> {
        let key = self.read.value.key.as_str();
        let kept = keep::Keep::on(ctx.conn).note_get(GROUP_ASKED, key)?;
        let PendingAsk { mut asked, due } =
            AskRule::group_pending(kept.as_deref(), logins, self.repo.me.as_ref());
        for login in due {
            match self.request(&login) {
                Ok(true) => {
                    asked.push(login);
                    keep::Keep::on(ctx.conn).note_put(GROUP_ASKED, key, &asked.join(","))?;
                }
                Ok(false) => {}
                Err(why) => {
                    self.not_asked(ctx.state_dir, &why.to_string());
                    return Ok(());
                }
            }
        }
        prw_errors::Record::recovered(ctx.state_dir, &self.source());
        let decision = AskRule::decide_group_finish(key, group);
        Shell {
            reg: ctx.reg,
            now: ctx.now,
        }
        .apply_changes(ctx.conn, &decision.changes)
        .map_err(ShellError::into_failure)?;
        let people = asked.len();
        log::action(&format!(
            "{key}: asked the group {group}, {people} {}",
            if people == 1 { "person" } else { "people" }
        ));
        Ok(())
    }

    fn again(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        let picture = self.read.value;
        let key = picture.key.as_str();
        let pic_head = self.read.head_str();
        let kept = keep::Keep::on(ctx.conn).note_get(AGAIN, key)?;
        let same = keep::Keep::on(ctx.conn)
            .note_get(REBASED_SAME, &format!("{key}/{pic_head}"))?
            .unwrap_or_default();
        let PendingAsk { mut asked, due } =
            AskRule::decide_again(&self.read, self.repo.me.as_ref(), kept.as_deref(), &same);
        if due.is_empty() {
            return Ok(());
        }
        let fresh = ctx.fresh_picture(key)?;
        if fresh.flags.draft || fresh.head != self.read.value.head {
            return Ok(());
        }
        for login in due {
            match self.request(&login) {
                Ok(true) => log::action(&format!(
                    "{key}: asked {login} to review again: a push since their review"
                )),
                Ok(false) => {}
                Err(why) => {
                    log::action(&format!("{key}: no reviewer asked again: {why}"));
                    break;
                }
            }
            asked.push(login);
            let change = AskRule::again_note(key, pic_head, &asked);
            Shell {
                reg: ctx.reg,
                now: ctx.now,
            }
            .apply_changes(ctx.conn, &[change])
            .map_err(ShellError::into_failure)?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/ask.rs"]
mod tests;
