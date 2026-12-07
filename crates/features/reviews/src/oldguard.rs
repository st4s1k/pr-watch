use std::collections::HashSet;

use prw_core::check::Round;
use prw_core::log;
use prw_core::prreads::PrReads;
use prw_core::prwrites::PrWrites;
use prw_errors::Report;
use prw_pr::lockline;
use prw_pr::pictures::Pictures;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::Error;

const GONE: &str = "the Stale-main guard left pr-watch";
const SOURCE: &str = "guard";

pub(crate) struct OldGuard<'a> {
    reads: &'a dyn PrReads,
    writes: &'a dyn PrWrites,
}

impl<'a> OldGuard<'a> {
    pub(crate) fn of(reads: &'a dyn PrReads, writes: &'a dyn PrWrites) -> Self {
        Self { reads, writes }
    }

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

    fn at_sha(word: &str, end: &str) -> bool {
        word.strip_suffix(end)
            .and_then(|rest| rest.len().checked_sub(8).map(|at| rest.split_at(at)))
            .is_some_and(|(name, sha)| {
                !name.is_empty() && sha.starts_with('@') && Self::hex7(&sha[1..])
            })
    }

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

    fn decisive<'v>(
        reviews: &'v [Value],
        me: &str,
        keep: impl Fn(&Value) -> bool,
    ) -> Vec<&'v Value> {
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

    fn is_note(body: &str) -> bool {
        body.split("<!-- pr-watch:stale-main ").skip(1).any(|rest| {
            rest.get(..40)
                .is_some_and(|sha| sha.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
                && rest[40..].starts_with(" -->")
        })
    }

    fn stale<'v>(found: &'v Value, me: &str) -> Vec<(&'v str, &'static str)> {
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

    fn tidy(&self, repo: &Repo, number: prw_types::PrNumber) -> Result<bool, Error> {
        let at = format!("{} PR {number}", repo.name);
        let (released, waits) = Self::holds(
            &self.reads.reviews(repo, number)?,
            repo.me.as_ref().map_or("", prw_types::GitLogin::as_str),
        );
        if !released.is_empty() {
            for id in &released {
                self.writes
                    .dismiss(repo, number, &id.to_string(), &format!("released: {GONE}"))
                    .landed()?;
            }
            let ids: Vec<String> = released.iter().map(u64::to_string).collect();
            log::action(&format!(
                "{at}: released from the update ({GONE}): {}",
                ids.join(", ")
            ));
        }
        let found = self.reads.nodes(repo, number)?;
        let folds = Self::stale(
            &found,
            repo.me.as_ref().map_or("", prw_types::GitLogin::as_str),
        );
        for (id, _) in &folds {
            self.writes.minimize(repo, id).landed()?;
        }
        if !folds.is_empty() {
            let kinds: Vec<&str> = folds.iter().map(|(_, kind)| *kind).collect();
            log::action(&format!("{at}: folded away {}", Self::counted(&kinds)));
        }
        Ok(waits)
    }

    pub(crate) fn sweep(&self, round: &mut Round) {
        let (state_dir, repos) = (round.state_dir, round.read_well());
        let found = Pictures::found(round.found);
        let mut swept = Self::done(state_dir);
        let before = swept.len();
        let todo: Vec<&Repo> = repos
            .into_iter()
            .filter(|repo| !swept.contains(repo.name.as_str()))
            .collect();
        for repo in todo {
            let mut numbers: Vec<prw_types::PrNumber> = found
                .iter()
                .filter(|one| !one.mine && !one.merged && !one.closed)
                .filter(|one| one.reviews.iter().any(|review| review.mine))
                .filter_map(|one| PrKey::number_in(&one.key, &repo.name))
                .collect();
            numbers.sort_unstable();
            let mut clean = true;
            for number in numbers {
                match self.tidy(repo, number) {
                    Ok(waits) => clean &= !waits,
                    Err(why) => {
                        clean = false;
                        let mut error = Report::new(
                    SOURCE,
                    "warning",
                    &format!("{} PR {number}: the old Stale-main guard's messages not released or folded away: {why}", repo.name),
                );
                        error.repo = Some(repo.name.to_string());
                        error.pr = i64::try_from(number.get()).ok();
                        error.link =
                            Some(format!("https://{}/{}/pull/{number}", repo.host, repo.repo));
                        error.fix_hint = Some(
                            "It blocks nothing once released; it is tried again at the next check."
                                .into(),
                        );
                        error.send(state_dir);
                    }
                }
            }
            if clean {
                swept.insert(repo.name.to_string());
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

#[cfg(test)]
#[path = "tests/oldguard.rs"]
mod tests;
