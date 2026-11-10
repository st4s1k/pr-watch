//! `prw install --check`: every dependency, one line each, with the fix beside what is missing; nothing is changed.
//! The first run's screen 1 shows the same list.
use std::path::Path;
use std::time::Duration;

use prw_core::gh::Gh;
use prw_core::programs::{self, Fix};
use prw_core::{paths, settings};

use crate::skills;

#[derive(PartialEq)]
pub enum State {
    Ok,
    /// Needed: PR Watch cannot work without it.
    Missing,
    /// Wanted, not needed.
    Optional,
}

pub struct Item {
    pub key: &'static str,
    pub state: State,
    pub text: String,
    pub fix: Option<Fix>,
}

fn tool(key: &'static str, name: &str, why: &str, needed: bool) -> Item {
    match programs::find(key) {
        Some(program) => {
            let version = programs::version(&program);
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
            fix: Some(programs::fix(key)),
        },
    }
}

#[allow(clippy::disallowed_methods)] // stray until github-owner
fn signed_in(host: &str) -> Item {
    let ok = Gh::find().ok().is_some_and(|gh| {
        gh.call(
            host,
            &["auth".into(), "status".into()],
            Duration::from_secs(20),
        )
        .is_ok()
    });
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

/// Every dependency as an item, in the order the lines show.
pub fn items(state_dir: &Path) -> Vec<Item> {
    let host = settings::setting(state_dir, "github_host");
    let host = host
        .as_str()
        .filter(|host| !host.is_empty())
        .unwrap_or("github.com");
    items_for(state_dir, host)
}

/// The same, with the GitHub sign-in asked on `host` (the first run asks on the host it is given).
pub fn items_for(state_dir: &Path, host: &str) -> Vec<Item> {
    let mut found = vec![
        tool("git", "git", "", true),
        tool("gh", "GitHub CLI", " (gh)", true),
    ];
    if found[1].state == State::Ok {
        found.push(signed_in(host));
    }
    found.push(if paths::config(state_dir).is_file() {
        Item {
            key: "config",
            state: State::Ok,
            text: format!("config at {}", paths::config(state_dir).display()),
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
    found.push(tool("claude", "Claude Code", " (automatic reviews)", false));
    found.push(tool(
        "docker",
        "Docker",
        " (some reviews run extra checks in it)",
        false,
    ));
    found.push(skills_item(state_dir));
    found
}

fn skills_item(state_dir: &Path) -> Item {
    let all = crate::release::folder()
        .map(|release| skills::names(&release))
        .unwrap_or_default();
    let missing: Vec<&String> = all
        .iter()
        .filter(|name| {
            !skills::OPTIONAL.contains(&name.as_str()) && !skills::installed(state_dir, name)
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

/// The lines, and whether anything needed is missing.
pub fn report(state_dir: &Path) -> (String, bool) {
    let mut out = String::new();
    let mut missing = false;
    for item in items(state_dir) {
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
