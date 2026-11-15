//! The old app's sweep after an update, once per repo, at the first check: the Stale-main guard left pr-watch, so a
//! change request of it that still stands on a teammate's PR is dismissed ("released: the Stale-main guard left
//! pr-watch"), and what of PR Watch's own no longer holds (a released hold or lock, an old note of the guard) is folded
//! away. Only the guard's own words, by their exact format: never a finding, never another reviewer's, never a hold on
//! top of your own change request (dismissing it would lift that finding), never one under a running review (it waits
//! for the next check). The old app's code: `tidy` in bin/prwatch.py.
use std::collections::HashSet;

use prw_core::check::Round;
use prw_core::github::Github;
use prw_core::log;
use prw_core::prkey::PrKey;
use prw_core::settings::Repo;
use prw_core::statedir::StateDir;
use prw_errors::Report;
use prw_pr::lockline;
use prw_pr::pictures::Pictures;
use serde_json::Value;

use crate::Error;

const GONE: &str = "the Stale-main guard left pr-watch";
const SOURCE: &str = "guard";

/// The sweep of the Stale-main guard's leftovers.
pub(crate) struct OldGuard;

impl OldGuard {
    fn file(state_dir: &StateDir) -> std::path::PathBuf {
        state_dir.config().with_file_name("tidied-repos.json")
    }

    fn done(state_dir: &StateDir) -> HashSet<String> {
        std::fs::read_to_string(Self::file(state_dir))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    fn hex7(word: &str) -> bool {
        word.len() == 7 && word.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    }

    /// `name@1a2b3c4` followed by `end`.
    fn at_sha(word: &str, end: &str) -> bool {
        word.strip_suffix(end)
            .and_then(|rest| rest.len().checked_sub(8).map(|at| rest.split_at(at)))
            .is_some_and(|(name, sha)| {
                !name.is_empty() && sha.starts_with('@') && Self::hex7(&sha[1..])
            })
    }

    /// A review body the old guard wrote, word for word up to the first full stop (three forms). A person's finding that
    /// only starts alike ("Checks ran against the old schema only.") is none of them.
    fn is_guard_ask(body: &str) -> bool {
        let w: Vec<&str> = body.split(' ').collect();
        let more = |at: usize| w.len() > at + 1;
        match w.as_slice() {
            ["Checks", "ran", "against", sha, _, "is", "now", now, ..] => {
                Self::at_sha(sha, ";") && now.strip_suffix('.').is_some_and(Self::hex7) && more(7)
            }
            ["The", "branch", "conflicts", "with", base, "(now", now, "so", "no", "checks", "have", "run", "on", head, ..] => {
                !base.is_empty()
                    && now.strip_suffix("),").is_some_and(Self::hex7)
                    && head.strip_suffix('.').is_some_and(Self::hex7)
                    && more(13)
            }
            ["Checks", "have", "not", "run", "on", head, "against", sha, "yet.", ..] => {
                Self::hex7(head) && Self::at_sha(sha, "") && more(8)
            }
            _ => false,
        }
    }

    fn text(review: &Value) -> &str {
        review["body"].as_str().unwrap_or_default()
    }

    fn is_lock(review: &Value) -> bool {
        lockline::of(Self::text(review).trim_start()).is_some()
    }

    /// GitHub counts only a reviewer's latest decisive review (an approval, a change request or a dismissal).
    fn decisive<'a>(
        reviews: &'a [Value],
        me: &str,
        keep: impl Fn(&Value) -> bool,
    ) -> Vec<&'a Value> {
        let mut found: Vec<&Value> = reviews
            .iter()
            .filter(|one| {
                one["user"]["login"].as_str() == Some(me)
                    && ["APPROVED", "CHANGES_REQUESTED", "DISMISSED"]
                        .contains(&one["state"].as_str().unwrap_or_default())
                    && keep(one)
            })
            .collect();
        found.sort_by_key(|one| {
            (
                one["submitted_at"].as_str().unwrap_or_default().to_string(),
                one["id"].as_u64().unwrap_or_default(),
            )
        });
        found
    }

    /// The ids of the guard's holds to release on a PR, from the REST list of its reviews, and whether a hold waits
    /// for a review that runs on the PR (it is released once the review ends).
    fn holds(reviews: &[Value], me: &str) -> (Vec<u64>, bool) {
        let mine: Vec<&Value> = reviews
            .iter()
            .filter(|one| {
                one["user"]["login"].as_str() == Some(me)
                    && one["state"].as_str() == Some("CHANGES_REQUESTED")
            })
            .collect();
        let asks: Vec<&Value> = mine
            .iter()
            .copied()
            .filter(|one| Self::is_guard_ask(Self::text(one)))
            .collect();
        if asks.is_empty() {
            return (Vec::new(), false);
        }
        if mine.iter().any(|one| Self::is_lock(one)) {
            return (Vec::new(), true);
        }
        let standing = Self::decisive(reviews, me, |_| true)
            .last()
            .is_some_and(|last| {
                last["state"] == "CHANGES_REQUESTED" && Self::is_guard_ask(Self::text(last))
            });
        let finding = Self::decisive(reviews, me, |one| !Self::is_guard_ask(Self::text(one)))
            .last()
            .is_some_and(|last| last["state"] == "CHANGES_REQUESTED" && !Self::is_lock(last));
        if standing && finding {
            return (Vec::new(), false);
        }
        (
            asks.iter().filter_map(|one| one["id"].as_u64()).collect(),
            false,
        )
    }

    /// A hidden line of the guard's plain note: `<!-- pr-watch:stale-main <40 hex> -->`.
    fn is_note(body: &str) -> bool {
        body.split("<!-- pr-watch:stale-main ").skip(1).any(|rest| {
            rest.get(..40)
                .is_some_and(|sha| sha.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
                && rest[40..].starts_with(" -->")
        })
    }

    /// What of ours on a PR no longer holds and is still shown: (node id, kind) of each released hold, released lock (all
    /// but the latest finished one, the record of what the last pass did) and old note of the guard.
    fn stale<'a>(found: &'a Value, me: &str) -> Vec<(&'a str, &'static str)> {
        let ours = |one: &Value| one["author"]["login"].as_str() == Some(me);
        let reviews = found["reviews"]["nodes"]
            .as_array()
            .map_or(&[][..], Vec::as_slice);
        let latest = reviews
            .iter()
            .filter(|one| ours(one) && lockline::finished(Self::text(one)))
            .filter_map(|one| one["databaseId"].as_u64())
            .max();
        let mut out = Vec::new();
        for one in reviews {
            let shown = ours(one) && one["isMinimized"] != true && one["state"] == "DISMISSED";
            if shown && one["databaseId"].as_u64() != latest {
                let kind = if Self::is_lock(one) { "lock" } else { "hold" };
                if kind == "lock" || Self::is_guard_ask(Self::text(one)) {
                    out.extend(one["id"].as_str().map(|id| (id, kind)));
                }
            }
        }
        let comments = found["comments"]["nodes"]
            .as_array()
            .map_or(&[][..], Vec::as_slice);
        for one in comments {
            if ours(one) && one["isMinimized"] != true && Self::is_note(Self::text(one)) {
                out.extend(one["id"].as_str().map(|id| (id, "note")));
            }
        }
        out
    }

    fn counted(kinds: &[&str]) -> String {
        let said: Vec<String> = [
            ("hold", "released hold"),
            ("lock", "released lock"),
            ("note", "old note"),
        ]
        .iter()
        .filter_map(|(kind, name)| {
            let n = kinds.iter().filter(|one| *one == kind).count();
            (n > 0).then(|| format!("{n} {name}{}", if n == 1 { "" } else { "s" }))
        })
        .collect();
        said.join(", ")
    }

    /// One PR: its holds released, then what no longer holds folded away. Whether a hold waits for a review that runs
    /// (the repo is swept again at the next check); Err: why it did not go through.
    fn tidy(repo: &Repo, number: u64) -> Result<bool, Error> {
        let at = format!("{} PR {number}", repo.name);
        let github = Github::find()?;
        let pr = github.pr(repo, number);
        let (released, waits) = Self::holds(&pr.reviews()?, &repo.me);
        if !released.is_empty() {
            for id in &released {
                pr.dismiss(&id.to_string(), &format!("released: {GONE}"))
                    .landed()?;
            }
            let ids: Vec<String> = released.iter().map(u64::to_string).collect();
            log::action(&format!(
                "{at}: released from the update ({GONE}): {}",
                ids.join(", ")
            ));
        }
        let found = pr.nodes()?;
        let folds = Self::stale(&found, &repo.me);
        for (id, _) in &folds {
            github.minimize(repo, id).landed()?;
        }
        if !folds.is_empty() {
            let kinds: Vec<&str> = folds.iter().map(|(_, kind)| *kind).collect();
            log::action(&format!("{at}: folded away {}", Self::counted(&kinds)));
        }
        Ok(waits)
    }

    /// Once the cards are written, over the repos the check read well: each repo not swept yet, every open PR of a
    /// teammate on which a review of yours stands is tidied; a repo is swept for good once none failed or waited.
    pub(crate) fn sweep(round: &mut Round) {
        let (state_dir, repos) = (round.state_dir, round.read_well());
        let found = Pictures::found(round.found);
        let mut swept = Self::done(state_dir);
        let before = swept.len();
        let todo: Vec<&Repo> = repos
            .into_iter()
            .filter(|repo| !swept.contains(&repo.name))
            .collect();
        for repo in todo {
            let mut numbers: Vec<u64> = found
                .iter()
                .filter(|one| !one.mine && !one.merged && !one.closed)
                .filter(|one| one.reviews.iter().any(|review| review.mine))
                .filter_map(|one| PrKey::number_in(&one.key, &repo.name))
                .collect();
            numbers.sort_unstable();
            let mut clean = true;
            for number in numbers {
                match Self::tidy(repo, number) {
                    Ok(waits) => clean &= !waits,
                    Err(why) => {
                        clean = false;
                        let mut error = Report::new(
                    SOURCE,
                    "warning",
                    &format!("{} PR {number}: the old Stale-main guard's messages not released or folded away: {why}", repo.name),
                );
                        error.repo = Some(repo.name.clone());
                        error.pr = i64::try_from(number).ok();
                        error.link =
                            Some(format!("https://{}/{}/pull/{number}", repo.host, repo.repo));
                        error.fix_hint = Some(
                            "It blocks nothing once released; it is tried again at the next check."
                                .into(),
                        );
                        prw_errors::report(state_dir, &error);
                    }
                }
            }
            if clean {
                swept.insert(repo.name.clone());
            }
        }
        if swept.len() != before {
            let _ = std::fs::write(
                Self::file(state_dir),
                serde_json::to_string(&swept).unwrap_or_default(),
            );
        }
    }
}
