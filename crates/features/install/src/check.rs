use prw_core::account::Account;
use prw_core::config::Settings;
use prw_core::github::Github;
use prw_core::programs::{Fix, HostPrograms, Programs};
use prw_core::statedir::StateDir;

use crate::release::Release;
use crate::skills::Skills;

static HOST_PROGRAMS: HostPrograms = HostPrograms;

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
            },
        }
    }

    fn signed_in(host: &str) -> Item {
        let ok = Github::find().is_ok_and(|github| github.signed_in(host));
        if ok {
            Item {
                key: "login",
                state: State::Ok,
                text: format!("gh is signed in to {host}"),
                fix: None,
            }
        } else {
            Item {
                key: "login",
                state: State::Missing,
                text: format!("gh is not signed in to {host}"),
                fix: None,
            }
        }
    }
}

pub struct Check<'a> {
    pub state_dir: &'a StateDir,
    programs: &'a dyn Programs,
}

impl<'a> Check<'a> {
    pub fn new(state_dir: &'a StateDir) -> Check<'a> {
        Check {
            state_dir,
            programs: &HOST_PROGRAMS,
        }
    }

    pub fn with_programs(state_dir: &'a StateDir, programs: &'a dyn Programs) -> Check<'a> {
        Check {
            state_dir,
            programs,
        }
    }

    pub fn items(&self) -> Vec<Item> {
        self.items_for(&Settings::of(self.state_dir).github_host())
    }

    pub fn needed(&self) -> Vec<Item> {
        self.needed_for(&Settings::of(self.state_dir).github_host())
    }

    fn needed_for(&self, host: &str) -> Vec<Item> {
        let mut found = vec![
            Item::tool(self.programs, "git", "git", "", true),
            Item::tool(self.programs, "gh", "GitHub CLI", " (gh)", true),
        ];
        if found[1].state == State::Ok {
            found.push(Item::signed_in(host));
        }
        found
    }

    pub fn items_for(&self, host: &str) -> Vec<Item> {
        let mut found = self.needed_for(host);
        found.push(if self.state_dir.config().is_file() {
            Item {
                key: "config",
                state: State::Ok,
                text: format!("config at {}", self.state_dir.config().display()),
                fix: None,
            }
        } else {
            Item {
                key: "config",
                state: State::Missing,
                text: "config.json".into(),
                fix: None,
            }
        });
        found.push(Item::tool(
            self.programs,
            "claude",
            "Claude Code",
            " (automatic reviews)",
            false,
        ));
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
            }
        } else {
            Item {
                key: "skills",
                state: State::Optional,
                text: "the review skills are not all installed".into(),
                fix: None,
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
            out.push_str(&format!("  {word:<9} {}\n", item.text));
            let fix = item.fix.as_ref().map(Fix::text).or_else(|| match item.key {
                "login" => Some("gh auth login --web".into()),
                "config" => Some("prw install".into()),
                "skills" => Some("prw install --skills".into()),
                _ => None,
            });
            if let Some(fix) = fix.filter(|_| item.state != State::Ok) {
                out.push_str(&format!("            fix: {fix}\n"));
            }
        }
        (out, missing)
    }
}

#[cfg(test)]
#[path = "tests/check.rs"]
mod tests;
