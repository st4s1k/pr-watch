use prw_core::checkouts;
use prw_core::git::said;
use prw_core::gitcli::GitCli;
use prw_core::github::{Facts, Github};
use prw_core::settings::Repo;
use prw_core::statedir::StateDir;
use prw_push::rangediff::{Compared, Span};
use std::fmt::Write as _;

pub(crate) struct RebaseLine;

impl RebaseLine {
    pub fn of(
        state_dir: &StateDir,
        repo: &Repo,
        number: u64,
        facts: &Facts,
        old: &str,
    ) -> Option<String> {
        let git = GitCli::find().ok()?;
        let github = Github::find().ok()?;
        let checkouts = checkouts::Checkouts::new(state_dir, &git, &github);
        let clone = match checkouts
            .clone_fetch(repo, &[&facts.base])
            .and_then(|_| checkouts.clone_fetch_pr(repo, number))
        {
            Ok(clone) => clone,
            Err(why) => return Some(Self::not_compared(&why.to_string())),
        };
        let new = facts.head.as_str();
        for head in [old, new] {
            let commit = format!("{head}^{{commit}}");
            if git.run(&clone, &["cat-file", "-e", &commit]).is_err() {
                let _ = git.run(&clone, &["fetch", "--quiet", "origin", head]);
            }
        }
        let before = |one: &str, other: &str| {
            git.run(&clone, &["merge-base", "--is-ancestor", one, other])
                .is_ok()
        };
        let pr_ref = format!("refs/remotes/pr/{number}");
        if let Ok(now) = git.run(&clone, &["rev-parse", "--verify", &pr_ref]) {
            if now != new && !before(&now, new) {
                return Some(Self::moved(repo, number, new, &now));
            }
        }
        if before(old, new) {
            return None;
        }
        let main = format!("refs/remotes/origin/{}", facts.base);
        let bases = |head: &str| git.run(&clone, &["merge-base", head, &main]);
        let pairs = match (bases(old), bases(new)) {
            (Ok(old_base), Ok(new_base)) => Compared::pairs(
                &git,
                &clone,
                Span {
                    base: &old_base,
                    head: old,
                },
                Span {
                    base: &new_base,
                    head: new,
                },
            ),
            (Err(why), _) | (_, Err(why)) => Err(why),
        };
        Some(match pairs {
            Err(why) => Self::not_compared(&said(why)),
            Ok(pairs) if pairs.is_empty() => Self::not_compared("no commits to compare"),
            Ok(pairs) if pairs.iter().all(|(mark, _)| *mark == '=') => {
                Self::lines("after the rebase: no patch changed", &pairs, |_| true)
            }
            Ok(pairs) => Self::lines("after the rebase: these patches changed", &pairs, |mark| {
                mark != '='
            }),
        })
    }

    fn lines(head: &str, pairs: &[(char, String)], show: impl Fn(char) -> bool) -> String {
        let mut out = format!("{head}\n");
        for (_, line) in pairs.iter().filter(|(mark, _)| show(*mark)) {
            let _ = writeln!(out, "  {line}");
        }
        out
    }

    fn moved(repo: &Repo, number: u64, locked: &str, now: &str) -> String {
        format!(
            "the head moved to {now}: stop reading and end this pass now with `prw review end-pass {} {number} \
             --head {locked} --no-mark`; the next pass reads the new head\n",
            repo.name
        )
    }

    fn not_compared(why: &str) -> String {
        format!("after the rebase: not compared ({why})\n")
    }
}
