use prw_core::account::Account;
use prw_core::config::Settings;
use prw_core::programs::{Fix, Programs};
use prw_types::statedir::StateDir;
use std::fmt::Write as _;

use crate::release::Release;
use crate::skills::Skills;

#[derive(Debug, PartialEq)]
pub enum State {
    Ok,
    Missing,
    Optional,
}

pub struct Item {
    pub key: &'static str,
    pub state: State,
    pub text: String,
    pub fix: Option<Fix>,
    pub host: Option<String>,
}

impl Item {
    fn tool(
        programs: &dyn Programs,
        key: &'static str,
        name: &str,
        why: &str,
        needed: bool,
    ) -> Item {
        match programs.find(key) {
            Some(program) => {
                let version = programs.version(&program);
                Item {
                    key,
                    state: State::Ok,
                    text: format!("{name} {version} at {}", program.display()),
                    fix: None,
                    host: None,
                }
            }
            None => Item {
                key,
                state: if needed {
                    State::Missing
                } else {
                    State::Optional
                },
                text: format!("{name}{why}"),
                fix: Some(programs.fix(key)),
                host: None,
            },
        }
    }

    fn signed_in(account: Option<&dyn Account>, host: &str) -> Item {
        let ok = account.is_some_and(|account| account.signed_in(host));
        if ok {
            Item {
                key: "login",
                state: State::Ok,
                text: format!("gh is signed in to {host}"),
                fix: None,
                host: Some(host.to_string()),
            }
        } else {
            Item {
                key: "login",
                state: State::Missing,
                text: format!("gh is not signed in to {host}"),
                fix: None,
                host: Some(host.to_string()),
            }
        }
    }
}

pub struct Check<'a> {
    pub state_dir: &'a StateDir,
    programs: &'a dyn Programs,
    account: Option<&'a dyn Account>,
}

impl<'a> Check<'a> {
    pub fn new(
        state_dir: &'a StateDir,
        programs: &'a dyn Programs,
        account: Option<&'a dyn Account>,
    ) -> Check<'a> {
        Check {
            state_dir,
            programs,
            account,
        }
    }

    pub fn items(&self) -> Vec<Item> {
        let hosts = Settings::of(self.state_dir).hosts();
        self.items_for_hosts(&hosts)
    }

    pub fn needed(&self) -> Vec<Item> {
        let hosts = Settings::of(self.state_dir).hosts();
        self.needed_for_hosts(&hosts)
    }

    fn needed_for_hosts(&self, hosts: &[String]) -> Vec<Item> {
        let mut found = vec![
            Item::tool(self.programs, "git", "git", "", true),
            Item::tool(self.programs, "gh", "GitHub CLI", " (gh)", true),
        ];
        if found[1].state == State::Ok {
            for host in hosts {
                found.push(Item::signed_in(self.account, host));
            }
        }
        found
    }

    #[cfg(test)]
    fn needed_for(&self, host: &str) -> Vec<Item> {
        self.needed_for_hosts(&[host.to_string()])
    }

    fn items_for_hosts(&self, hosts: &[String]) -> Vec<Item> {
        let mut found = self.needed_for_hosts(hosts);
        found.push(if self.state_dir.config().is_file() {
            Item {
                key: "config",
                state: State::Ok,
                text: format!("config at {}", self.state_dir.config().display()),
                fix: None,
                host: None,
            }
        } else {
            Item {
                key: "config",
                state: State::Missing,
                text: "config.json".into(),
                fix: None,
                host: None,
            }
        });
        found.push(Item::tool(
            self.programs,
            "claude",
            "Claude Code",
            " (automatic reviews)",
            false,
        ));
        if prw_core::cli::providers::Providers::new(self.state_dir)
            .used_clis()
            .contains(&prw_core::cli::Cli::Agy)
        {
            found.push(Item::tool(
                self.programs,
                "agy",
                "Antigravity",
                " (automatic reviews)",
                false,
            ));
        }
        found.push(Item::tool(
            self.programs,
            "docker",
            "Docker",
            " (some reviews run extra checks in it)",
            false,
        ));
        found.push(self.skills_item());
        found
    }

    pub fn items_for(&self, host: &str) -> Vec<Item> {
        self.items_for_hosts(&[host.to_string()])
    }

    fn skills_item(&self) -> Item {
        let all = Release::folder()
            .map(|release| Skills::names(&release))
            .unwrap_or_default();
        let missing: Vec<&String> = all
            .iter()
            .filter(|name| {
                !crate::skills::OPTIONAL.contains(&name.as_str())
                    && !Skills::new(self.state_dir).installed(name)
            })
            .collect();
        if missing.is_empty() && !all.is_empty() {
            Item {
                key: "skills",
                state: State::Ok,
                text: "the review skills are installed".into(),
                fix: None,
                host: None,
            }
        } else {
            Item {
                key: "skills",
                state: State::Optional,
                text: "the review skills are not all installed".into(),
                fix: None,
                host: None,
            }
        }
    }

    pub fn report(&self) -> (String, bool) {
        let mut out = String::new();
        let mut missing = false;
        for item in self.items() {
            let word = match item.state {
                State::Ok => "OK",
                State::Missing => "MISSING",
                State::Optional => "optional",
            };
            missing |= item.state == State::Missing;
            let _ = writeln!(out, "  {word:<9} {}", item.text);
            let fix = item.fix.as_ref().map(Fix::text).or_else(|| match item.key {
                "login" => Some("gh auth login --web".into()),
                "config" => Some("prw install".into()),
                "skills" => Some("prw install --skills".into()),
                _ => None,
            });
            if let Some(fix) = fix.filter(|_| item.state != State::Ok) {
                let _ = writeln!(out, "            fix: {fix}");
            }
        }
        (out, missing)
    }
}

#[cfg(test)]
#[path = "tests/check.rs"]
mod tests;
