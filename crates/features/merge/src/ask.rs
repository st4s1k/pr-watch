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
use prw_pr::pictures::open_keys;
use serde_json::Value;

const ASKED: &str = "asked";
const AGAIN: &str = "asked-again";
const TURN: &str = "review-turn";
const DAYS: i64 = 30;
const SEARCH: &str = "query($q: String!) { search(query: $q, type: ISSUE, first: 50) { nodes { ... on PullRequest { \
    author { login } reviews(last: 30) { nodes { author { __typename login } } } } } } }";
/// The verdicts and comments a push can leave behind.
const GIVEN: [&str; 4] = ["APPROVED", "CHANGES_REQUESTED", "DISMISSED", "COMMENTED"];

pub fn run(ctx: &mut Ctx) -> Result<(), Failure> {
    let settings = Settings::of(ctx.state_dir);
    let (first_on, again_on) = (
        settings.ask_reviewers(),
        // asking a person again is a request to them: only inside the working hours
        settings.ask_again() && settings.working_at(ctx.now),
    );
    let mut keys = open_keys(ctx)?;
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
        if first_on {
            first(ctx, &settings, &repo, &picture)?;
        }
        if again_on {
            again(ctx, &repo, &picture)?;
        }
    }
    Ok(())
}

fn person(login: &str, me: &str) -> bool {
    !login.is_empty() && !login.ends_with("[bot]") && !login.eq_ignore_ascii_case(me)
}

fn source(key: &str) -> String {
    format!("reviewers:{key}")
}

/// A reviewer GitHub refused or did not answer to: a line in the log and one record in Errors, tried again at the next
/// check; once one is asked, the record closes.
fn not_asked(state_dir: &StateDir, key: &str, why: &str) {
    let message = format!("{key}: no reviewer asked: {why}");
    log::action(&message);
    let mut error = Report::new(&source(key), "warning", &message);
    error.fix_hint = Some("The next check tries again.".into());
    error.recovers = true;
    prw_errors::report(state_dir, &error);
}

/// The login asked to review: true when asked, false when GitHub refused the request, or why not when it gave no answer.
fn request(repo: &Repo, number: u64, login: &str) -> Result<bool, String> {
    match Github::find()
        .map_err(|e| e.to_string())?
        .pr(repo, number)
        .request_reviewers(&[login])
    {
        Wrote::Done(_) | Wrote::Already => Ok(true),
        Wrote::Unsure(why) | Wrote::Unreached(why) => Err(why.to_string()),
        Wrote::Refused(_) => Ok(false),
    }
}

/// The people who reviewed the repo's PRs merged since `since`, by login: not you, not a bot, nobody on their own PR.
fn reviewers(repo: &Repo, since: &str) -> Result<Vec<String>, String> {
    let query = format!("query={SEARCH}");
    let filter = format!("q=repo:{} is:pr is:merged merged:>={since}", repo.repo);
    let out = Github::find()
        .map_err(|e| e.to_string())?
        .read(repo, &["api", "graphql", "-f", &query, "-f", &filter])
        .map_err(|e| e.to_string())?;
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

fn number(key: &str) -> u64 {
    key.parse::<PrKey>().map_or(0, |pr| pr.number())
}

/// A PR prw sees with nobody asked: one reviewer, once. One GitHub asked, or a person reviewed, is asked already.
fn first(
    ctx: &mut Ctx,
    settings: &Settings,
    repo: &Repo,
    picture: &Picture,
) -> Result<(), Failure> {
    let key = picture.key.as_str();
    if keep::note_get(ctx.conn, ASKED, key)?.is_some() {
        return Ok(());
    }
    // a PR you opened yourself asks nobody: only the PR of a ticket PR Watch's session worked on
    if picture.ticket.is_empty()
        || prw_sessions::record::of_ticket(ctx.conn, &picture.ticket)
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
        return keep::note_put(ctx.conn, ASKED, key, "seen");
    }
    if let Some((group, logins)) = settings.reviewer_group(&repo.name) {
        return ask_group(ctx, repo, key, (&group, logins));
    }
    let since = clock::stamp(ctx.now - DAYS * clock::DAY);
    let names = match reviewers(repo, &since[..10]) {
        Ok(names) => names,
        Err(why) => {
            not_asked(ctx.state_dir, key, &why);
            return Ok(());
        }
    };
    let last = keep::note_get(ctx.conn, TURN, &repo.name)?.unwrap_or_default();
    for login in in_turn(names, &last) {
        let asked = match request(repo, number(key), &login) {
            Ok(asked) => asked,
            Err(why) => {
                not_asked(ctx.state_dir, key, &why);
                return Ok(());
            }
        };
        prw_errors::recovered(ctx.state_dir, &source(key));
        keep::note_put(ctx.conn, TURN, &repo.name, &login)?;
        if asked {
            keep::note_put(ctx.conn, ASKED, key, &login)?;
            log::action(&format!("{key}: asked {login} to review"));
            return Ok(());
        }
    }
    keep::note_put(ctx.conn, ASKED, key, "nobody")
}

/// The whole reviewer group, once: every login in it but you and a bot. A login GitHub refuses counts as asked.
fn ask_group(
    ctx: &mut Ctx,
    repo: &Repo,
    key: &str,
    (group, logins): (&str, Vec<String>),
) -> Result<(), Failure> {
    let mut asked = Vec::new();
    for login in logins.into_iter().filter(|login| person(login, &repo.me)) {
        match request(repo, number(key), &login) {
            Ok(true) => asked.push(login),
            Ok(false) => {}
            Err(why) => {
                not_asked(ctx.state_dir, key, &why);
                return Ok(());
            }
        }
    }
    prw_errors::recovered(ctx.state_dir, &source(key));
    keep::note_put(ctx.conn, ASKED, key, group)?;
    let people = asked.len();
    log::action(&format!(
        "{key}: asked the group {group}, {people} {}",
        if people == 1 { "person" } else { "people" }
    ));
    Ok(())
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

/// The logins to ask again now: their review is of an earlier head, which the push did not only rebase (`same`: the
/// earlier heads the head is the same as, unless GitHub dismissed the review), and none of their comments waits for an
/// answer, unless the head is one PR Watch's own rebase made (`same` is not empty): the old app asked right after the
/// push, before it read the comments again.
fn lost(picture: &Picture, me: &str, same: &str) -> Vec<String> {
    let waiting: Vec<String> = picture
        .threads
        .iter()
        .filter(|thread| same.is_empty() && !thread.answered)
        .map(|thread| thread.by.to_lowercase())
        .collect();
    last_reviews(&picture.reviews, me)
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
fn again(ctx: &mut Ctx, repo: &Repo, picture: &Picture) -> Result<(), Failure> {
    let key = picture.key.as_str();
    let kept = keep::note_get(ctx.conn, AGAIN, key)?.unwrap_or_default();
    let (head, done) = kept.split_once('|').unwrap_or(("", ""));
    let mut asked: Vec<String> = if head == picture.head {
        done.split(',')
            .filter(|login| !login.is_empty())
            .map(String::from)
            .collect()
    } else {
        Vec::new()
    };
    let same = keep::note_get(ctx.conn, REBASED_SAME, &format!("{key}/{}", picture.head))?
        .unwrap_or_default();
    let due: Vec<String> = lost(picture, &repo.me, &same)
        .into_iter()
        .filter(|login| !asked.contains(login))
        .collect();
    for login in due {
        match request(repo, number(key), &login) {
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
        keep::note_put(
            ctx.conn,
            AGAIN,
            key,
            &format!("{}|{}", picture.head, asked.join(",")),
        )?;
    }
    Ok(())
}
