// The question before Rebase now and Rebase all behind: `prw` reads from GitHub what the rebase would do (each PR's branch, how
// far behind it is, the approvals a push may drop, the PRs built on it) and the window asks with those words. A push may drop
// approvals, so the answer is a red Rebase, and Cancel sends nothing. The window sends the read when the control is pressed,
// and the question appears when `prw` has answered.
use crate::ask::Ask;
use crate::minepress::MinePress;
use crate::myprs::null_default;
use crate::prw::{CardAction, Prw};
use serde::Deserialize;
use std::sync::mpsc::{Receiver, TryRecvError};

/// A PR built on the one that is rebased: it follows onto the new head.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Follow {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub branch: String,
}

/// One PR the rebase would push.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct RebasePr {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub branch: String,
    /// What it is rebased on: `main`, or the branch of the PR it is built on.
    #[serde(deserialize_with = "null_default")]
    pub base: String,
    #[serde(deserialize_with = "null_default")]
    pub behind: u64,
    /// Whose approvals the push may dismiss.
    #[serde(deserialize_with = "null_default")]
    pub approvals: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub follow: Vec<Follow>,
}

impl RebasePr {
    /// "api #7": the key as people say it.
    fn named(&self) -> String {
        self.key.replacen('#', " #", 1)
    }

    /// The PRs built on it: " · api #8 follows".
    fn follows(&self) -> String {
        if self.follow.is_empty() {
            return String::new();
        }
        let names: Vec<String> = self
            .follow
            .iter()
            .map(|one| one.key.replacen('#', " #", 1))
            .collect();
        let verb = if names.len() == 1 {
            "follows"
        } else {
            "follow"
        };
        format!(" · {} {verb}", names.join(", "))
    }

    /// The question's line of this PR.
    fn line(&self) -> String {
        let drops = match self.approvals.is_empty() {
            true => String::new(),
            false => format!(" · drops {}", self.approvals.join(", ")),
        };
        format!(
            "{} · {} · behind {}{drops}{}",
            self.named(),
            self.branch,
            self.behind,
            self.follows()
        )
    }
}

/// `prw`'s answer to the ask: the PRs it would rebase, and those it leaves alone with why.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct RebaseFacts {
    #[serde(deserialize_with = "null_default")]
    pub prs: Vec<RebasePr>,
    #[serde(deserialize_with = "null_default")]
    pub refused: Vec<String>,
}

impl RebaseFacts {
    pub fn parse(body: &str) -> Result<RebaseFacts, serde_json::Error> {
        serde_json::from_str(body)
    }

    /// What was said of `key`'s refusal: its own line, else the first, else that there is nothing to rebase.
    pub fn refusal_of(&self, key: &str) -> String {
        let own = format!("{}: ", key.replacen('#', " #", 1));
        self.refused
            .iter()
            .find(|line| line.starts_with(&own))
            .or(self.refused.first())
            .cloned()
            .unwrap_or_else(|| "Nothing to rebase".into())
    }

    /// The question: its title, its lines and the red button's words. None when there is nothing to rebase.
    pub fn question(&self) -> Option<(String, String, &'static str)> {
        let first = self.prs.first()?;
        let (title, words) = match self.prs.len() {
            1 => (
                format!("Rebase {} on {}?", first.named(), first.base),
                "Rebase",
            ),
            count => (format!("Rebase {count} PRs on main?"), "Rebase all"),
        };
        let mut lines: Vec<String> = self.prs.iter().map(RebasePr::line).collect();
        lines.push("CI reruns; pushed with --force-with-lease".into());
        if !self.refused.is_empty() {
            lines.push(format!("Left alone: {}", self.refused.join("; ")));
        }
        Some((title, lines.join("\n"), words))
    }
}

type Reading = Receiver<Result<RebaseFacts, String>>;

/// The ask in flight: what was pressed, until `prw` has said what the rebase would do.
#[derive(Default)]
pub struct RebaseState {
    reading: Option<(Vec<String>, Reading)>,
}

impl RebaseState {
    pub fn ask(&mut self, prw: &dyn Prw, keys: Vec<String>) {
        if self.reading.is_none() {
            let receiver = prw.rebase_ask(keys.clone());
            self.reading = Some((keys, receiver));
        }
    }

    pub fn is_reading(&self) -> bool {
        self.reading.is_some()
    }

    pub fn is_reading_for(&self, key: &str) -> bool {
        self.reading
            .as_ref()
            .is_some_and(|(keys, _)| keys.iter().any(|one| one == key))
    }

    /// The answer when it has come and the ask is refused: each asked key with its own reason.
    pub fn poll(&mut self, asking: &mut Option<Ask>) -> Option<Vec<(String, String)>> {
        let (_, receiver) = self.reading.as_ref()?;
        let result = match receiver.try_recv() {
            Ok(result) => result,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Err("Not rebased: no answer".into()),
        };
        let (asked, _) = self.reading.take()?;
        match result {
            Err(why) => Some(asked.into_iter().map(|key| (key, why.clone())).collect()),
            Ok(facts) => match facts.question() {
                None => Some(
                    asked
                        .into_iter()
                        .map(|key| {
                            let why = facts.refusal_of(&key);
                            (key, why)
                        })
                        .collect(),
                ),
                Some((title, sub, words)) => {
                    let keys: Vec<String> = facts.prs.iter().map(|pr| pr.key.clone()).collect();
                    let (repo, number) = keys[0].split_once('#').unwrap_or((&keys[0], "0"));
                    let action = CardAction::Mine {
                        key: keys[0].clone(),
                        repo: repo.to_string(),
                        number: number.parse().unwrap_or(0),
                        press: MinePress::Rebase { keys },
                    };
                    *asking = Some(Ask::new(&title, &sub, words, action));
                    None
                }
            },
        }
    }
}
