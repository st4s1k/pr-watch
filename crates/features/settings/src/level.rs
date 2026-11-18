//! What a review of a PR may do: its level (Full review, Comments only, Only when you ask, Not reviewed) and whether it
//! approves by itself. The most specific rule that sets a key wins (a repo and a login, a repo and a group, a login, a
//! group, a repo), then the repo's own entry, then Everyone's setting; the later of two of a rank wins. Nothing set:
//! Comments only and no approval, so an approval needs a rule someone wrote.
use prw_core::statedir::StateDir;

use crate::effective;
use crate::file::ConfigFile;
use serde_json::Value;

pub const LEVELS: [&str; 4] = ["full", "comments", "ask", "none"];

pub struct Level {
    pub level: &'static str,
    pub auto_approve: bool,
    /// The conflict pass suggests how to resolve a conflict of the PR (`suggest_conflicts`).
    pub suggest_conflicts: bool,
    /// The failing-check pass looks into the PR's failing required checks (`investigate_checks`).
    pub investigate_checks: bool,
    /// What decided the level, as the card's tooltip says it: a rule ("bob", "orders · Other team"), the repo, or
    /// "global".
    pub why: String,
    /// A rule decided the level.
    pub by_rule: bool,
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().trim().to_lowercase()
}

/// How specific a rule is: a repo 1, a group 2, a login 3, a repo and a group 4, a repo and a login 5; 0 applies to no one.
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

fn in_group(config: &Value, group: &str, login: &str) -> bool {
    config["groups"]
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(name, _)| name.trim().to_lowercase() == group)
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
    let who_ok = if !group.is_empty() {
        in_group(config, &group, login)
    } else {
        author.is_empty() || author == login
    };
    rank(rule) > 0 && repo_ok && who_ok
}

impl Level {
    /// The level of a PR by `repo` and `author`.
    pub fn of(state_dir: &StateDir, repo: &str, author: &str) -> Level {
        Self::resolve(state_dir, repo, author, false)
    }

    /// The level that decides whether Automatic review takes the PR: as `of`, but a repo whose own Auto review is off
    /// answers Only when you ask, the lowest rule: a rule on that repo wins over it.
    pub fn for_auto(state_dir: &StateDir, repo: &str, author: &str) -> &'static str {
        Self::resolve(state_dir, repo, author, true).level
    }

    fn resolve(state_dir: &StateDir, repo: &str, author: &str, switch_asks: bool) -> Level {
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
            if switch_asks && off && entry["review_level"].as_str() != Some("none") {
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
                    .find(|name| source["review_level"].as_str() == Some(name))
                    .map(|name| (*name, at))
            })
            .unwrap_or(("comments", sources.len() - 1));
        let by_rule = decider < rules.len();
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
        // A rule's switch and the repo's own are a plain true or false. Everyone's is `{"on": true}`, as Settings saves it.
        let switch = |key: &str, default: bool| {
            sources
                .iter()
                .find_map(|source| source[key].as_bool())
                .unwrap_or_else(|| effective::on(&config, key, default))
        };
        Level {
            level,
            auto_approve: switch("auto_approve", false),
            suggest_conflicts: switch("suggest_conflicts", true),
            investigate_checks: switch("investigate_checks", true),
            why,
            by_rule,
        }
    }

    /// The level a Review now runs at: Only when you ask runs a Full review where a rule says so, else Comments only.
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

    /// What `start-pass` tells the session a pass at this level may end with.
    pub fn verdict_line(&self) -> &'static str {
        if self.comments_only() {
            "Comments only: end with end-pass --verdict comment; never an approval or a change request"
        } else if self.auto_approve {
            "nothing outstanding: end-pass --verdict approve; findings stand: --verdict request"
        } else {
            "Approve by itself is off: nothing outstanding: end-pass --verdict comment (ready for approval); findings stand: --verdict request"
        }
    }

    /// Why a pass at this level ends without an approval, in the words of its "Reviewed" line; none when it may approve.
    pub fn no_approval(&self) -> Option<&'static str> {
        if self.comments_only() {
            Some("Comments only: no approval")
        } else if !self.auto_approve {
            Some("Approve by itself is off: ready for approval")
        } else {
            None
        }
    }

    /// Whether end-pass may end with `verdict`; else why not, in one line.
    pub fn refuses(&self, verdict: &str) -> Option<String> {
        match verdict {
            "comment" | "none" => None,
            "approve" | "request" if self.comments_only() => Some(format!(
                "this PR is reviewed at Comments only: --verdict {verdict} is refused, end with --verdict comment"
            )),
            "approve" if !self.auto_approve => Some(
                "Approve by itself is off for this PR: end with --verdict comment, you approve from the card"
                    .into(),
            ),
            "approve" | "request" => None,
            other => Some(format!("{other} is not a verdict: approve, request, comment or none")),
        }
    }
}
