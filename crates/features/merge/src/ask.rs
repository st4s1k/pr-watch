use prw_core::githost::GitHost;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

use prw_core::config::Settings;
use prw_core::githost::Wrote;
use prw_core::log;
use prw_errors::Report;
use prw_pr::engine::{Ctx, ASKED, REBASED_SAME};
use prw_pr::picture::{Picture, Review};
use prw_store::keep;
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::settings::Repo;

use crate::Error;
use prw_pr::request::PullRequest;

const AGAIN: &str = "asked-again";
const GROUP_ASKED: &str = "asked-group";
const TURN: &str = "review-turn";
const DAYS: i64 = 30;
const GIVEN: [&str; 4] = ["APPROVED", "CHANGES_REQUESTED", "DISMISSED", "COMMENTED"];

pub(crate) struct Ask<'a> {
    repo: &'a Repo,
    picture: &'a Picture,
    writes: &'a dyn GitHost,
    reads: &'a dyn GitHost,
}

fn person(login: &str, me: Option<&prw_types::GitLogin>) -> bool {
    !login.is_empty()
        && !login.ends_with("[bot]")
        && me.is_none_or(|me| !login.eq_ignore_ascii_case(me.as_str()))
}

fn in_turn(logins: Vec<String>, last: &str) -> Vec<String> {
    let at = logins
        .iter()
        .position(|login| login.to_lowercase() > last.to_lowercase())
        .unwrap_or(0);
    let mut order = logins;
    order.rotate_left(at);
    order
}

fn last_reviews<'a>(reviews: &'a [Review], me: Option<&prw_types::GitLogin>) -> Vec<&'a Review> {
    let mut last: Vec<&Review> = Vec::new();
    for review in reviews.iter().filter(|review| {
        GIVEN.contains(&review.state.as_str()) && person(&review.by, me) && !review.mine
    }) {
        last.retain(|one| one.by != review.by);
        last.push(review);
    }
    last
}

impl Ask<'_> {
    pub(crate) fn run(
        ctx: &mut Ctx,
        writes: &dyn GitHost,
        reads: &dyn GitHost,
        account: Option<&dyn GitHost>,
    ) -> Result<(), Failure> {
        let settings = Settings::of(ctx.state_dir);
        let watched = settings.watched_with_logins(account);
        let (first_on, again_on) = (
            settings.ask_reviewers(),
            settings.ask_again() && settings.working_at(ctx.now),
        );
        let mut keys = PullRequest::open_keys(ctx)?;
        keys.sort();
        for key in keys {
            let picture = ctx.picture(&key)?;
            let Some(repo) = key
                .parse::<PrKey>()
                .ok()
                .and_then(|pr| pr.repo_name())
                .and_then(|name| watched.iter().find(|r| r.name == name).cloned())
            else {
                continue;
            };
            if !picture.mine || picture.flags.draft || picture.head.is_none() {
                continue;
            }
            let ask = Ask {
                repo: &repo,
                picture: &picture,
                writes,
                reads,
            };
            if first_on {
                ask.first(ctx, &settings)?;
            }
            if again_on {
                ask.again(ctx)?;
            }
        }
        Ok(())
    }

    fn source(&self) -> String {
        format!("reviewers:{}", self.picture.key)
    }

    fn number(&self) -> prw_types::PrNumber {
        self.picture
            .key
            .parse::<PrKey>()
            .map_or(prw_types::PrNumber::default(), |pr| pr.number())
    }

    fn not_asked(&self, state_dir: &StateDir, why: &str) {
        let message = format!("{}: no reviewer asked: {why}", self.picture.key);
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
            .writes
            .request_reviewers(self.repo, self.number(), &logins)
        {
            Wrote::Done(_) | Wrote::Already => Ok(true),
            Wrote::Unsure(why) | Wrote::Unreached(why) => Err(Error::NoAnswer(why.to_string())),
            Wrote::Refused(_) => Ok(false),
        }
    }

    fn reviewers(&self, since: &str) -> Result<Vec<String>, Error> {
        let repo = self.repo;
        let mut logins: Vec<String> = self
            .reads
            .merged_reviews(repo, since)?
            .into_iter()
            .flat_map(|pr| {
                let author = pr.author;
                pr.reviewers
                    .into_iter()
                    .filter(move |login| {
                        person(login.as_str(), repo.me.as_ref())
                            && person(login.as_str(), author.as_ref())
                    })
                    .map(|login| login.to_string())
            })
            .collect();
        logins.sort_by_key(|login| login.to_lowercase());
        logins.dedup();
        Ok(logins)
    }

    fn first(&self, ctx: &mut Ctx, settings: &Settings) -> Result<(), Failure> {
        let (repo, picture) = (self.repo, self.picture);
        let key = picture.key.as_str();
        if keep::Keep::on(ctx.conn).note_get(ASKED, key)?.is_some() {
            return Ok(());
        }
        let Some(ref ticket) = picture.ticket else {
            return Ok(());
        };
        if prw_sessions::record::Record::of_ticket(ctx.conn, ticket)
            .map_err(prw_types::failure::usage)?
            .is_none()
        {
            return Ok(());
        }
        let started = keep::Keep::on(ctx.conn)
            .note_get(GROUP_ASKED, key)?
            .is_some();
        let reviewed = picture
            .reviews
            .iter()
            .any(|review| person(&review.by, repo.me.as_ref()) && !review.mine);
        if !started && (!picture.requested.is_empty() || reviewed) {
            return keep::Keep::on(ctx.conn).note_put(ASKED, key, "seen");
        }
        if let Some((group, logins)) = settings.reviewer_group(&repo.name) {
            return self.group(ctx, &group, logins);
        }
        let since = clock::stamp(ctx.now - DAYS * clock::DAY);
        let names = match self.reviewers(&since[..10]) {
            Ok(names) => names,
            Err(why) => {
                self.not_asked(ctx.state_dir, &why.to_string());
                return Ok(());
            }
        };
        let last = keep::Keep::on(ctx.conn)
            .note_get(TURN, repo.name.as_str())?
            .unwrap_or_default();
        for login in in_turn(names, &last) {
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
                keep::Keep::on(ctx.conn).note_put(ASKED, key, &login)?;
                log::action(&format!("{key}: asked {login} to review"));
                return Ok(());
            }
        }
        keep::Keep::on(ctx.conn).note_put(ASKED, key, "nobody")
    }

    fn group(&self, ctx: &mut Ctx, group: &str, logins: Vec<String>) -> Result<(), Failure> {
        let key = self.picture.key.as_str();
        let kept = keep::Keep::on(ctx.conn)
            .note_get(GROUP_ASKED, key)?
            .unwrap_or_default();
        let mut asked: Vec<String> = kept
            .split(',')
            .filter(|login| !login.is_empty())
            .map(String::from)
            .collect();
        let due: Vec<String> = logins
            .into_iter()
            .filter(|login| person(login, self.repo.me.as_ref()))
            .filter(|login| !asked.iter().any(|done| done.eq_ignore_ascii_case(login)))
            .collect();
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
        keep::Keep::on(ctx.conn).note_put(ASKED, key, group)?;
        keep::Keep::on(ctx.conn).note_del(GROUP_ASKED, key)?;
        let people = asked.len();
        log::action(&format!(
            "{key}: asked the group {group}, {people} {}",
            if people == 1 { "person" } else { "people" }
        ));
        Ok(())
    }

    fn lost(&self, same: &str) -> Vec<String> {
        let picture = self.picture;
        let waiting: Vec<String> = picture
            .threads
            .iter()
            .filter(|thread| same.is_empty() && !thread.answered)
            .map(|thread| thread.by.to_lowercase())
            .collect();
        last_reviews(&picture.reviews, self.repo.me.as_ref())
            .into_iter()
            .filter(|review| review.head.is_some() && review.head != picture.head)
            .filter(|review| {
                review.state == "DISMISSED"
                    || !same.split(' ').any(|head| {
                        review.head.as_ref().map(prw_types::CommitSha::as_str) == Some(head)
                    })
            })
            .filter(|review| !waiting.contains(&review.by.to_lowercase()))
            .map(|review| review.by.clone())
            .collect()
    }

    fn again(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        let picture = self.picture;
        let key = picture.key.as_str();
        let pic_head = picture.head_str();
        let kept = keep::Keep::on(ctx.conn)
            .note_get(AGAIN, key)?
            .unwrap_or_default();
        let (head, done) = kept.split_once('|').unwrap_or(("", ""));
        let mut asked: Vec<String> = if head == pic_head {
            done.split(',')
                .filter(|login| !login.is_empty())
                .map(String::from)
                .collect()
        } else {
            Vec::new()
        };
        let same = keep::Keep::on(ctx.conn)
            .note_get(REBASED_SAME, &format!("{key}/{pic_head}"))?
            .unwrap_or_default();
        let due: Vec<String> = self
            .lost(&same)
            .into_iter()
            .filter(|login| !asked.contains(login))
            .collect();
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
            keep::Keep::on(ctx.conn).note_put(
                AGAIN,
                key,
                &format!("{pic_head}|{}", asked.join(",")),
            )?;
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests/ask.rs"]
mod tests;
