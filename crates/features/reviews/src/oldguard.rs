use std::collections::HashSet;

use prw_core::githost::GitHost;
use prw_core::githost::{HostReview, Post, Posted};
use prw_core::log;
use prw_core::log::OrLog;
use prw_errors::Report;
use prw_pr::lockline;
use prw_pr::pictures::Pictures;
use prw_store::check::Round;
use prw_types::prkey::PrKey;
use prw_types::settings::Repo;
use prw_types::statedir::StateDir;
use prw_types::GitLogin;

use crate::Error;

const GONE: &str = "the Stale-main guard left pr-watch";
const SOURCE: &str = "guard";

pub(crate) struct OldGuard<'a> {
    host: &'a dyn GitHost,
}

impl<'a> OldGuard<'a> {
    pub(crate) fn of(host: &'a dyn GitHost) -> Self {
        Self { host }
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
            .and_then(|rest| rest.split_at_checked(rest.len().checked_sub(8)?))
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

    fn is_lock(body: &str) -> bool {
        lockline::of(body.trim_start()).is_some()
    }

    fn mine(by: Option<&str>, me: Option<&GitLogin>) -> bool {
        by.zip(me).is_some_and(|(by, me)| me.is(by))
    }

    fn decisive<'v>(
        reviews: &'v [HostReview],
        me: Option<&GitLogin>,
        keep: impl Fn(&HostReview) -> bool,
    ) -> Vec<&'v HostReview> {
        let mut found: Vec<&HostReview> = reviews
            .iter()
            .filter(|one| {
                Self::mine(one.by.as_deref(), me)
                    && matches!(
                        one.state.as_str(),
                        "APPROVED" | "CHANGES_REQUESTED" | "DISMISSED"
                    )
                    && keep(one)
            })
            .collect();
        found.sort_by_key(|one| (one.submitted.clone(), one.id));
        found
    }

    fn holds(reviews: &[HostReview], me: Option<&GitLogin>) -> (Vec<u64>, bool) {
        let mine: Vec<&HostReview> = reviews
            .iter()
            .filter(|one| Self::mine(one.by.as_deref(), me) && one.state == "CHANGES_REQUESTED")
            .collect();
        let asks: Vec<&HostReview> = mine
            .iter()
            .copied()
            .filter(|one| Self::is_guard_ask(&one.body))
            .collect();
        if asks.is_empty() {
            return (Vec::new(), false);
        }
        if mine.iter().any(|one| Self::is_lock(&one.body)) {
            return (Vec::new(), true);
        }
        let standing = Self::decisive(reviews, me, |_| true)
            .last()
            .is_some_and(|last| {
                last.state == "CHANGES_REQUESTED" && Self::is_guard_ask(&last.body)
            });
        let finding = Self::decisive(reviews, me, |one| !Self::is_guard_ask(&one.body))
            .last()
            .is_some_and(|last| last.state == "CHANGES_REQUESTED" && !Self::is_lock(&last.body));
        if standing && finding {
            return (Vec::new(), false);
        }
        (asks.iter().map(|one| one.id).collect(), false)
    }

    fn is_note(body: &str) -> bool {
        body.split("<!-- pr-watch:stale-main ").skip(1).any(|rest| {
            rest.get(..40)
                .is_some_and(|sha| sha.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
                && rest[40..].starts_with(" -->")
        })
    }

    fn stale<'v>(found: &'v Posted, me: Option<&GitLogin>) -> Vec<(&'v str, &'static str)> {
        let ours = |one: &Post| Self::mine(one.by.as_deref(), me);
        let latest = found
            .reviews
            .iter()
            .filter(|one| ours(one) && lockline::finished(&one.body))
            .filter_map(|one| one.id)
            .max();
        let mut out = Vec::new();
        for one in &found.reviews {
            let shown = ours(one) && !one.hidden && one.state == "DISMISSED";
            if shown && one.id != latest {
                let kind = if Self::is_lock(&one.body) {
                    "lock"
                } else {
                    "hold"
                };
                if kind == "lock" || Self::is_guard_ask(&one.body) {
                    out.push((one.node.as_str(), kind));
                }
            }
        }
        for one in &found.comments {
            if ours(one) && !one.hidden && Self::is_note(&one.body) {
                out.push((one.node.as_str(), "note"));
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
        let (released, waits) = Self::holds(&self.host.reviews(repo, number)?, repo.me.as_ref());
        if !released.is_empty() {
            for id in &released {
                self.host
                    .dismiss(repo, number, &id.to_string(), &format!("released: {GONE}"))
                    .landed()?;
            }
            let ids: Vec<String> = released.iter().map(u64::to_string).collect();
            log::action(&format!(
                "{at}: released from the update ({GONE}): {}",
                ids.join(", ")
            ));
        }
        let found = self.host.posted(repo, number)?;
        let folds = Self::stale(&found, repo.me.as_ref());
        for (id, _) in &folds {
            self.host.minimize(repo, id).landed()?;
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
            prw_core::safefile::SafeFile::write(
                &Self::file(state_dir),
                serde_json::to_string(&swept).unwrap_or_default().as_bytes(),
            )
            .or_log("old guard");
        }
    }
}

#[cfg(test)]
#[path = "tests/oldguard.rs"]
mod tests;
