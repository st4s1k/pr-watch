use prw_core::config::Settings;
use prw_store::{keep, store};
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

use crate::effective;
use crate::file::ConfigFile;
use serde_json::Value;

pub const LEVELS: [&str; 4] = ["full", "comments", "ask", "none"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum RuleKind {
    Repo,
    Team,
    Author,
    #[default]
    Everyone,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Reading {
    Rules,
    SwitchAsks,
    SwitchOn,
}

pub struct LevelExtras {
    pub suggest_conflicts: bool,
    pub investigate_checks: bool,
}

pub struct Level {
    pub level: &'static str,
    pub auto_approve: bool,
    pub extras: LevelExtras,
    pub why: String,
    pub by_rule: bool,
    pub kind: RuleKind,
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().trim().to_lowercase()
}

fn rank(rule: &Value) -> u32 {
    let who = if !text(&rule["group"]).is_empty() {
        2
    } else if !text(&rule["author"]).is_empty() {
        3
    } else {
        0
    };
    let on_repo = !text(&rule["repo"]).is_empty();
    who + if on_repo && who > 0 {
        2
    } else {
        u32::from(on_repo)
    }
}

pub(crate) fn same_group_name(left: &str, right: &str) -> bool {
    left.trim().to_lowercase() == right.trim().to_lowercase()
}

fn in_group(config: &Value, group: &str, login: &str) -> bool {
    config["groups"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(name, _)| same_group_name(name, group))
        .flat_map(|(_, members)| members.as_array().into_iter().flatten())
        .any(|member| text(member) == login)
}

fn repo_matches(config: &Value, own: Option<&Value>, repo: &str, given: &str) -> bool {
    if given.is_empty() || given == repo || given.rsplit('/').next() == Some(repo) {
        return true;
    }
    let Some(entry) = own else {
        return false;
    };
    let full = text(&entry["repo"]);
    let host = [text(&entry["host"]), text(&config["github_host"])]
        .into_iter()
        .find(|h| !h.is_empty())
        .unwrap_or_else(|| "github.com".into());
    given == text(&entry["name"])
        || given == full
        || full.rsplit('/').next() == Some(given)
        || given == format!("{host}/{full}")
}

fn applies(config: &Value, own: Option<&Value>, rule: &Value, repo: &str, login: &str) -> bool {
    let (given, group, author) = (
        text(&rule["repo"]),
        text(&rule["group"]),
        text(&rule["author"]),
    );
    let repo_ok = repo_matches(config, own, repo, &given);
    let who_ok = if group.is_empty() {
        author.is_empty() || author == login
    } else {
        in_group(config, &group, login)
    };
    rank(rule) > 0 && repo_ok && who_ok
}

impl Level {
    pub fn of(state_dir: &StateDir, repo: &str, author: &str) -> Level {
        Self::resolve(state_dir, repo, author, Reading::Rules)
    }

    pub fn of_pr(conn: &store::Db, state_dir: &StateDir, key: &str, author: &str) -> Level {
        let repo = PrKey::repo_of(key).unwrap_or(key);
        let reading = match keep::Keep::on(conn).switch(key, keep::AUTO_REVIEW) {
            Ok(Some(true)) => Reading::SwitchOn,
            _ => Reading::Rules,
        };
        Self::resolve(state_dir, repo, author, reading)
    }

    pub fn auto_source(state_dir: &StateDir, repo: &str, author: &str) -> (bool, RuleKind) {
        if !Settings::of(state_dir).auto_review() {
            return (false, RuleKind::Everyone);
        }
        let level = Self::resolve(state_dir, repo, author, Reading::SwitchAsks);
        (matches!(level.level, "full" | "comments"), level.kind)
    }

    pub fn mine_on(state_dir: &StateDir) -> bool {
        Settings::of(state_dir).setting("auto_review")["mine"]["on"]
            .as_bool()
            .unwrap_or(true)
    }

    pub fn private_source(state_dir: &StateDir, repo: &str) -> (bool, RuleKind) {
        let settings = Settings::of(state_dir);
        if !settings.auto_review() || !Self::mine_on(state_dir) {
            return (false, RuleKind::Everyone);
        }
        let on = repo
            .parse()
            .is_ok_and(|name| settings.repo_review_on(&name));
        (on, RuleKind::Repo)
    }

    fn resolve(state_dir: &StateDir, repo: &str, author: &str, reading: Reading) -> Level {
        let config = ConfigFile::of(state_dir).read_or_empty();
        let (repo_key, login) = (repo.to_lowercase(), author.to_lowercase());
        let repo_entry = config["repos"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|entry| {
                text(&entry["name"]) == repo_key
                    || text(&entry["repo"]) == repo_key
                    || text(&entry["repo"]).rsplit('/').next() == Some(&repo_key)
            });
        let mut rules: Vec<(u32, usize, &Value)> = config["rules"]
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .filter(|(_, rule)| applies(&config, repo_entry, rule, &repo_key, &login))
            .map(|(at, rule)| (rank(rule), at, rule))
            .collect();
        rules.sort_by_key(|(rank, at, _)| (std::cmp::Reverse(*rank), std::cmp::Reverse(*at)));
        let switch_off = serde_json::json!({"review_level": "ask"});
        let own = repo_entry.map(|entry| {
            let off = entry["auto_review"].as_bool() == Some(false);
            if reading == Reading::SwitchAsks
                && off
                && entry["review_level"].as_str() != Some("none")
            {
                &switch_off
            } else {
                entry
            }
        });
        let sources: Vec<&Value> = rules
            .iter()
            .map(|(_, _, rule)| *rule)
            .chain(own)
            .chain(std::iter::once(&config))
            .collect();
        let (level, decider) = sources
            .iter()
            .enumerate()
            .find_map(|(at, source)| {
                LEVELS
                    .iter()
                    .find(|name| {
                        source["review_level"].as_str() == Some(name)
                            && !(reading == Reading::SwitchOn && **name == "none")
                    })
                    .map(|name| (*name, at))
            })
            .unwrap_or(("comments", sources.len() - 1));
        let by_rule = decider < rules.len();
        let kind = match rules.get(decider) {
            Some((_, _, rule)) if !text(&rule["group"]).is_empty() => RuleKind::Team,
            Some((_, _, rule)) if !text(&rule["author"]).is_empty() => RuleKind::Author,
            Some(_) => RuleKind::Repo,
            None if decider == rules.len() && repo_entry.is_some() => RuleKind::Repo,
            None => RuleKind::Everyone,
        };
        let why = if by_rule {
            let rule = rules[decider].2;
            let repo_name = repo_entry.map_or(repo, |entry| entry["name"].as_str().unwrap_or(repo));
            let who = ["group", "author"]
                .iter()
                .map(|key| rule[key].as_str().unwrap_or_default().trim())
                .find(|name| !name.is_empty())
                .unwrap_or_default();
            let on_repo = !text(&rule["repo"]).is_empty();
            [if on_repo { repo_name } else { "" }, who]
                .iter()
                .filter(|part| !part.is_empty())
                .copied()
                .collect::<Vec<_>>()
                .join(" · ")
        } else if decider == rules.len() && repo_entry.is_some() {
            repo_entry.map_or(String::new(), |entry| {
                entry["name"].as_str().unwrap_or(repo).to_string()
            })
        } else {
            "global".to_string()
        };
        let switch = |key: &str, default: bool| {
            sources
                .iter()
                .find_map(|source| source[key].as_bool())
                .unwrap_or_else(|| effective::on(&config, key, default))
        };
        Level {
            level,
            auto_approve: switch("auto_approve", false),
            extras: LevelExtras {
                suggest_conflicts: switch("suggest_conflicts", true),
                investigate_checks: switch("investigate_checks", true),
            },
            why,
            by_rule,
            kind,
        }
    }

    pub fn pass(&self) -> &'static str {
        match (self.level, self.by_rule) {
            ("ask", true) => "full",
            ("ask", false) => "comments",
            (level, _) => level,
        }
    }

    pub fn comments_only(&self) -> bool {
        matches!(self.level, "comments" | "none")
    }

    pub fn verdict_line(&self) -> &'static str {
        if self.comments_only() {
            "Comments only: end with end-pass --verdict comment; never an approval or a change request"
        } else if self.auto_approve {
            "nothing outstanding: end-pass --verdict approve; findings stand: --verdict request"
        } else {
            "Approve by itself is off: nothing outstanding: end-pass --verdict comment (ready for approval); findings stand: --verdict request"
        }
    }

    pub fn no_approval(&self) -> Option<&'static str> {
        if self.comments_only() {
            Some("Comments only: no approval")
        } else if !self.auto_approve {
            Some("Approve by itself is off: ready for approval")
        } else {
            None
        }
    }

    pub fn refuses(&self, verdict: &str) -> Option<String> {
        match verdict {
            "approve" | "request" if self.comments_only() => Some(format!(
                "this PR is reviewed at Comments only: --verdict {verdict} is refused, end with --verdict comment"
            )),
            "approve" if !self.auto_approve => Some(
                "Approve by itself is off for this PR: end with --verdict comment, you approve from the card"
                    .into(),
            ),
            "comment" | "none" | "approve" | "request" => None,
            other => Some(format!("{other} is not a verdict: approve, request, comment or none")),
        }
    }
}

#[cfg(test)]
#[path = "tests/level.rs"]
mod tests;
