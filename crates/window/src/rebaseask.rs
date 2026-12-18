use crate::ask::Ask;
use crate::minepress::MinePress;
use crate::myprs::null_default;
use crate::pending::{Control, Pending};
use crate::prw::{CardAction, Prw};
use crate::reading::Reading as PollReading;
use crate::said::{Press, Said};
use serde::Deserialize;
use std::sync::mpsc::Receiver;

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct Follow {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub branch: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct RebasePr {
    #[serde(deserialize_with = "null_default")]
    pub key: String,
    #[serde(deserialize_with = "null_default")]
    pub branch: String,
    #[serde(deserialize_with = "null_default")]
    pub base: String,
    #[serde(deserialize_with = "null_default")]
    pub behind: u64,
    #[serde(deserialize_with = "null_default")]
    pub approvals: Vec<String>,
    #[serde(deserialize_with = "null_default")]
    pub follow: Vec<Follow>,
}

impl RebasePr {
    fn named(&self) -> String {
        self.key.replacen('#', " #", 1)
    }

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

    fn line(&self) -> String {
        let drops = if self.approvals.is_empty() {
            String::new()
        } else {
            format!(" · drops {}", self.approvals.join(", "))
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

    pub fn refusal_of(&self, key: &str) -> String {
        let own = format!("{}: ", key.replacen('#', " #", 1));
        self.refused
            .iter()
            .find(|line| line.starts_with(&own))
            .or(self.refused.first())
            .cloned()
            .unwrap_or_else(|| "Nothing to rebase".into())
    }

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
        lines.push("Your branch moves onto main. Nobody's commits are lost; CI runs again.".into());
        if !self.refused.is_empty() {
            lines.push(format!("Left alone: {}", self.refused.join("; ")));
        }
        Some((title, lines.join("\n"), words))
    }
}

type Reading = Receiver<Result<RebaseFacts, String>>;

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

    pub fn poll(&mut self, asking: &mut Option<Ask>) -> Option<Vec<(String, String)>> {
        let (_, receiver) = self.reading.as_ref()?;
        let outcome = PollReading::<Result<RebaseFacts, String>>::recv_raw(receiver)?;
        let result = outcome.unwrap_or_else(|| Err("Not rebased: no answer".into()));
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
                        number: number.parse().unwrap_or_default(),
                        press: MinePress::Rebase { keys },
                    };
                    *asking = Some(Ask::calm(&title, &sub, words, action));
                    None
                }
            },
        }
    }

    pub fn follow(
        &mut self,
        wanted: &mut Option<Vec<String>>,
        pending: &mut Pending,
        asking: &mut Option<Ask>,
        prw: &dyn Prw,
        said: &mut Said,
    ) {
        if let Some(keys) = wanted.take() {
            pending.clear_reasons(&Control::Rebase, &keys);
            self.ask(prw, keys);
        }
        if let Some(refused) = self.poll(asking) {
            let mut msg: Vec<String> = Vec::new();
            for (key, why) in refused {
                pending.fail(&[(Control::Rebase, key)], &why);
                if !why.is_empty() && !msg.contains(&why) {
                    msg.push(why);
                }
            }
            let result = if msg.is_empty() {
                Ok(String::new())
            } else {
                Err(msg.join("; "))
            };
            said.answer(Press::Rebase, result);
        }
    }
}
