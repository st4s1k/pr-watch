//! Ask for reviewers. Once per PR PR Watch's own session opened on a ticket, when prw first sees it with nobody asked:
//! the repo's reviewer group (`reviewer_group`, else `default_reviewer_group`), all at once; with no group, one
//! person who reviewed the repo's PRs merged in the last 30 days, in turn by login (the switch `Ask for reviewers`). Again after a push: whoever's review the push left behind, once per push, once each of their comments
//! is answered, inside the working hours (the switch `Ask again after fixes`); a push that only rebased leaves nobody
//! behind. Never a bot, you or a draft. A request GitHub refuses (no
//! collaborator, someone gone) counts as asked: the next in turn is tried.
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;

use prw_core::clock;
use prw_core::config::Settings;
use prw_core::github::{Github, Wrote};
use prw_core::settings::Repo;
use prw_core::wire::Failure;
use prw_core::{keep, log};
use prw_errors::Report;
use prw_pr::engine::{Ctx, REBASED_SAME};
use prw_pr::picture::{Picture, Review};
use serde_json::Value;

use crate::Error;
use prw_pr::request::PullRequest;

const ASKED: &str = "asked";
const AGAIN: &str = "asked-again";
const TURN: &str = "review-turn";
const DAYS: i64 = 30;
const SEARCH: &str = "query($q: String!) { search(query: $q, type: ISSUE, first: 50) { nodes { ... on PullRequest { \
    author { login } reviews(last: 30) { nodes { author { __typename login } } } } } } }";
/// The verdicts and comments a push can leave behind.
const GIVEN: [&str; 4] = ["APPROVED", "CHANGES_REQUESTED", "DISMISSED", "COMMENTED"];

/// The reviewers one PR gets asked for: the PR's picture, in the repo it belongs to.
pub(crate) struct Ask<'a> {
    repo: &'a Repo,
    picture: &'a Picture,
}

fn person(login: &str, me: &str) -> bool {
    !login.is_empty() && !login.ends_with("[bot]") && !login.eq_ignore_ascii_case(me)
}

/// The logins in the order they take turns: the first after `last` by login (case ignored), round again.
fn in_turn(logins: Vec<String>, last: &str) -> Vec<String> {
    let at = logins
        .iter()
        .position(|login| login.to_lowercase() > last.to_lowercase())
        .unwrap_or(0);
    let mut order = logins;
    order.rotate_left(at);
    order
}

/// Each person's last review: a verdict or a comment, in the order GitHub gave them.
fn last_reviews<'a>(reviews: &'a [Review], me: &str) -> Vec<&'a Review> {
    let mut last: Vec<&Review> = Vec::new();
    for review in reviews.iter().filter(|review| {
        GIVEN.contains(&review.state.as_str()) && person(&review.by, me) && !review.mine
    }) {
        last.retain(|one| one.by != review.by);
        last.push(review);
    }
    last
}

impl<'a> Ask<'a> {
    pub(crate) fn run(ctx: &mut Ctx) -> Result<(), Failure> {
        let settings = Settings::of(ctx.state_dir);
        let (first_on, again_on) = (
            settings.ask_reviewers(),
            // asking a person again is a request to them: only inside the working hours
            settings.ask_again() && settings.working_at(ctx.now),
        );
        let mut keys = PullRequest::open_keys(ctx)?;
        keys.sort();
        for key in keys {
            let picture = ctx.picture(&key)?;
            let Some(repo) = key
                .parse::<PrKey>()
                .ok()
                .and_then(|pr| settings.repo(pr.repo()))
            else {
                continue;
            };
            if !picture.mine || picture.draft || picture.head.is_empty() {
                continue;
            }
            let ask = Ask {
                repo: &repo,
                picture: &picture,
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

    fn number(&self) -> u64 {
        self.picture
            .key
            .parse::<PrKey>()
            .map_or(0, |pr| pr.number())
    }

    /// A reviewer GitHub refused or did not answer to: a line in the log and one record in Errors, tried again at the
    /// next check; once one is asked, the record closes.
    fn not_asked(&self, state_dir: &StateDir, why: &str) {
        let message = format!("{}: no reviewer asked: {why}", self.picture.key);
        log::action(&message);
        let mut error = Report::new(&self.source(), "warning", &message);
        error.fix_hint = Some("The next check tries again.".into());
        error.recovers = true;
        error.send(state_dir);
    }

    /// The login asked to review: true when asked, false when GitHub refused the request, or why not when it gave no
    /// answer.
    fn request(&self, login: &str) -> Result<bool, Error> {
        match Github::find()?
            .pr(self.repo, self.number())
            .request_reviewers(&[login])
        {
            Wrote::Done(_) | Wrote::Already => Ok(true),
            Wrote::Unsure(why) | Wrote::Unreached(why) => Err(Error::NoAnswer(why.to_string())),
            Wrote::Refused(_) => Ok(false),
        }
    }

    /// The people who reviewed the repo's PRs merged since `since`, by login: not you, not a bot, nobody on their own
    /// PR.
    fn reviewers(&self, since: &str) -> Result<Vec<String>, Error> {
        let repo = self.repo;
        let query = format!("query={SEARCH}");
        let filter = format!("q=repo:{} is:pr is:merged merged:>={since}", repo.repo);
        let out = Github::find()?.read(repo, &["api", "graphql", "-f", &query, "-f", &filter])?;
        let found: Value = serde_json::from_str(&out).unwrap_or_default();
        let mut logins: Vec<String> = found["data"]["search"]["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|pr| {
                let author = pr["author"]["login"].as_str().unwrap_or_default();
                let reviews = pr["reviews"]["nodes"]
                    .as_array()
                    .cloned()
                    .unwrap_or_default();
                reviews
                    .into_iter()
                    .filter_map(|review| review["author"]["login"].as_str().map(String::from))
                    .filter(|login| person(login, &repo.me) && person(login, author))
                    .collect::<Vec<_>>()
            })
            .collect();
        logins.sort_by_key(|login| login.to_lowercase());
        logins.dedup();
        Ok(logins)
    }

    /// A PR prw sees with nobody asked: one reviewer, once. One GitHub asked, or a person reviewed, is asked already.
    fn first(&self, ctx: &mut Ctx, settings: &Settings) -> Result<(), Failure> {
        let (repo, picture) = (self.repo, self.picture);
        let key = picture.key.as_str();
        if keep::Keep::on(ctx.conn).note_get(ASKED, key)?.is_some() {
            return Ok(());
        }
        // a PR you opened yourself asks nobody: only the PR of a ticket PR Watch's session worked on
        if picture.ticket.is_empty()
            || prw_sessions::record::Record::of_ticket(ctx.conn, &picture.ticket)
                .map_err(prw_core::wire::usage)?
                .is_none()
        {
            return Ok(());
        }
        let reviewed = picture
            .reviews
            .iter()
            .any(|review| person(&review.by, &repo.me) && !review.mine);
        if !picture.requested.is_empty() || reviewed {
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
            .note_get(TURN, &repo.name)?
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
            keep::Keep::on(ctx.conn).note_put(TURN, &repo.name, &login)?;
            if asked {
                keep::Keep::on(ctx.conn).note_put(ASKED, key, &login)?;
                log::action(&format!("{key}: asked {login} to review"));
                return Ok(());
            }
        }
        keep::Keep::on(ctx.conn).note_put(ASKED, key, "nobody")
    }

    /// The whole reviewer group, once: every login in it but you and a bot. A login GitHub refuses counts as asked.
    fn group(&self, ctx: &mut Ctx, group: &str, logins: Vec<String>) -> Result<(), Failure> {
        let key = self.picture.key.as_str();
        let mut asked = Vec::new();
        for login in logins
            .into_iter()
            .filter(|login| person(login, &self.repo.me))
        {
            match self.request(&login) {
                Ok(true) => asked.push(login),
                Ok(false) => {}
                Err(why) => {
                    self.not_asked(ctx.state_dir, &why.to_string());
                    return Ok(());
                }
            }
        }
        prw_errors::Record::recovered(ctx.state_dir, &self.source());
        keep::Keep::on(ctx.conn).note_put(ASKED, key, group)?;
        let people = asked.len();
        log::action(&format!(
            "{key}: asked the group {group}, {people} {}",
            if people == 1 { "person" } else { "people" }
        ));
        Ok(())
    }

    /// The logins to ask again now: their review is of an earlier head, which the push did not only rebase (`same`:
    /// the earlier heads the head is the same as, unless GitHub dismissed the review), and none of their comments
    /// waits for an answer, unless the head is one PR Watch's own rebase made (`same` is not empty): the old app asked
    /// right after the push, before it read the comments again.
    fn lost(&self, same: &str) -> Vec<String> {
        let picture = self.picture;
        let waiting: Vec<String> = picture
            .threads
            .iter()
            .filter(|thread| same.is_empty() && !thread.answered)
            .map(|thread| thread.by.to_lowercase())
            .collect();
        last_reviews(&picture.reviews, &self.repo.me)
            .into_iter()
            .filter(|review| !review.head.is_empty() && review.head != picture.head)
            .filter(|review| {
                review.state == "DISMISSED" || !same.split(' ').any(|head| head == review.head)
            })
            .filter(|review| !waiting.contains(&review.by.to_lowercase()))
            .map(|review| review.by.clone())
            .collect()
    }

    /// After a push: whoever's review it left behind is asked, once per push.
    fn again(&self, ctx: &mut Ctx) -> Result<(), Failure> {
        let picture = self.picture;
        let key = picture.key.as_str();
        let kept = keep::Keep::on(ctx.conn)
            .note_get(AGAIN, key)?
            .unwrap_or_default();
        let (head, done) = kept.split_once('|').unwrap_or(("", ""));
        let mut asked: Vec<String> = if head == picture.head {
            done.split(',')
                .filter(|login| !login.is_empty())
                .map(String::from)
                .collect()
        } else {
            Vec::new()
        };
        let same = keep::Keep::on(ctx.conn)
            .note_get(REBASED_SAME, &format!("{key}/{}", picture.head))?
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
                &format!("{}|{}", picture.head, asked.join(",")),
            )?;
        }
        Ok(())
    }
}
