use prw_core::notify::Notice;
use prw_types::clock::{span, when};
use prw_types::settings::Repo;
use serde_json::{json, Value};

use super::ci::secs;
use super::BRANCH;

fn settled(ci: &Value, was: Option<&str>) -> Option<String> {
    let state = ci["state"]
        .as_str()
        .filter(|state| ["red", "green"].contains(state));
    state
        .filter(|_| ci["error"].is_null())
        .or(was)
        .map(String::from)
}

fn kept(ci: &Value, before: Option<&Value>, at: &str) -> Value {
    let now = settled(ci, before.and_then(|kept| kept["settled"].as_str()));
    if now.as_deref() != Some("red") {
        return json!({"settled": now, "redSince": null});
    }
    let since = [
        &ci["redSince"],
        &before.map_or(Value::Null, |kept| kept["redSince"].clone()),
    ]
    .into_iter()
    .find(|since| !since.is_null())
    .cloned()
    .unwrap_or_else(|| json!(at));
    json!({"settled": now, "redSince": since})
}

fn told(said: &str) -> String {
    if said.contains(':') && !said.contains(' ') {
        format!("at {said}")
    } else if said.starts_with("yesterday") || said.starts_with("tomorrow") {
        said.to_string()
    } else {
        format!("on {said}")
    }
}

pub(super) struct Turn<'a> {
    repo: &'a Repo,
    at: &'a str,
}

impl<'a> Turn<'a> {
    pub fn at(repo: &'a Repo, at: &'a str) -> Turn<'a> {
        Turn { repo, at }
    }

    fn went_red(&self, ci: &Value) -> Notice {
        let (repo, at) = (self.repo, self.at);
        let first = &ci["failing"][0];
        let check = first["name"].as_str().unwrap_or("a check");
        let moment = first["at"]
            .as_str()
            .map(|failed| format!(" {}", told(&when(secs(failed), secs(at)))))
            .unwrap_or_default();
        Notice {
            subtitle: format!("{}: main went red", repo.name),
            message: format!("{check} failed on main{moment}"),
            url: first["url"].as_str().unwrap_or_default().to_string(),
            group: self.group(),
            card: String::new(),
        }
    }

    fn green_again(&self, red_since: Option<&str>) -> Notice {
        let (repo, at) = (self.repo, self.at);
        let host = if repo.host.is_empty() {
            "github.com"
        } else {
            &repo.host
        };
        Notice {
            subtitle: format!("{}: main is green again", repo.name),
            message: red_since.map_or("its checks passed".to_string(), |since| {
                format!("red for {}", span(secs(at) - secs(since)))
            }),
            url: format!("https://{host}/{}/commits/{BRANCH}", repo.repo),
            group: self.group(),
            card: String::new(),
        }
    }

    fn group(&self) -> String {
        format!("pr-watch-main-{}", self.repo.name)
    }

    pub fn of(&self, ci: &Value, before: Option<&Value>) -> (Option<Notice>, Value) {
        let keep = kept(ci, before, self.at);
        let was = before.and_then(|kept| kept["settled"].as_str());
        let now = keep["settled"].as_str();
        let notice = match (before, now, was) {
            (None, ..) => None,
            (_, now, was) if now == was => None,
            (_, Some("red"), _) => Some(self.went_red(ci)),
            (Some(old), _, Some("red")) => Some(self.green_again(old["redSince"].as_str())),
            _ => None,
        };
        (notice, keep)
    }
}

#[cfg(test)]
#[path = "tests/turn.rs"]
mod tests;
