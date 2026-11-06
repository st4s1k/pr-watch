//! Main turning red, or green again, in one repo between two checks, and the words of its notification. Only a settled
//! state counts, red or green: running, no checks, never read and a read that failed keep the last one. So a run again
//! that fails again is no turn, and neither is main's first sight.
use prw_core::settings::Repo;
use prw_core::when::{span, when};
use serde_json::{json, Value};

use crate::ci::secs;
use crate::BRANCH;

/// One notification: `subtitle` under the title, `message`, the `url` a click opens, and the `group` it shares with
/// the repo's other one (the newer replaces the older).
pub struct Notice {
    pub subtitle: String,
    pub message: String,
    pub url: String,
    pub group: String,
}

/// Main's CI as settled now, red or green, from the cards' `mainCi`; `was`: as settled at the last check.
fn settled(ci: &Value, was: Option<&str>) -> Option<String> {
    let state = ci["state"]
        .as_str()
        .filter(|state| ["red", "green"].contains(state));
    state
        .filter(|_| ci["error"].is_null())
        .or(was)
        .map(String::from)
}

/// What to keep of a repo's main for the next check: `settled` and `redSince` (when it went red: `mainCi`'s own, kept
/// across checks, else the check's time). `before`: what was kept (None: main's first sight).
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

/// The words after "failed on main": "at 14:02", "yesterday 23:50", "on Sat 14:41".
fn told(said: &str) -> String {
    if said.contains(':') && !said.contains(' ') {
        format!("at {said}")
    } else if said.starts_with("yesterday") || said.starts_with("tomorrow") {
        said.to_string()
    } else {
        format!("on {said}")
    }
}

/// Main gone red: the failing check, when it failed (as said at `at`), a click opens its page.
fn went_red(repo: &Repo, ci: &Value, at: &str) -> Notice {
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
        group: group(repo),
    }
}

/// Main green again after red: how long it was red; a click opens the repo's main on GitHub.
fn green_again(repo: &Repo, red_since: Option<&str>, at: &str) -> Notice {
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
        group: group(repo),
    }
}

fn group(repo: &Repo) -> String {
    format!("pr-watch-main-{}", repo.name)
}

/// (the notification of one repo's main, or None; what to keep of it). `ci`: main's CI now; `before`: what was kept at
/// the last check (None: main's first sight, no notification); `at`: this check's stamp.
pub fn turn(repo: &Repo, ci: &Value, before: Option<&Value>, at: &str) -> (Option<Notice>, Value) {
    let keep = kept(ci, before, at);
    let was = before.and_then(|kept| kept["settled"].as_str());
    let now = keep["settled"].as_str();
    let notice = match (before, now, was) {
        (None, ..) => None,
        (_, now, was) if now == was => None,
        (_, Some("red"), _) => Some(went_red(repo, ci, at)),
        (Some(old), _, Some("red")) => Some(green_again(repo, old["redSince"].as_str(), at)),
        _ => None,
    };
    (notice, keep)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AT: &str = "2026-11-02T10:00:00Z";

    fn repo() -> Repo {
        Repo {
            repo: "acme/orders".into(),
            name: "orders".into(),
            host: String::new(),
            me: String::new(),
            folder: String::new(),
        }
    }

    fn red() -> Value {
        json!({"state": "red", "error": null, "redSince": "2026-11-02T09:22:00Z",
            "failing": [{"name": "build", "url": "https://x/1", "at": "2026-11-02T09:22:00Z"}]})
    }

    fn state(name: &str) -> Value {
        json!({"state": name, "error": null, "failing": [], "redSince": null})
    }

    #[test]
    fn only_a_settled_change_is_a_turn() {
        let settled = |s: &str| json!({"settled": s, "redSince": "2026-11-02T09:22:00Z"});
        let told = |ci: &Value, before: Option<&Value>| {
            turn(&repo(), ci, before, AT).0.map(|n| n.subtitle)
        };
        // The first sight tells nothing, red or green.
        assert!(told(&red(), None).is_none() && told(&state("green"), None).is_none());
        // Green to red and red to green are told; the same again is not.
        assert_eq!(
            told(&red(), Some(&settled("green"))).as_deref(),
            Some("orders: main went red")
        );
        assert_eq!(
            told(&state("green"), Some(&settled("red"))).as_deref(),
            Some("orders: main is green again")
        );
        assert!(told(&red(), Some(&settled("red"))).is_none());
        assert!(told(&state("green"), Some(&settled("green"))).is_none());
        // Running, no checks and a failed read keep what was settled.
        let failed = json!({"state": "green", "error": "HTTP 502"});
        for ci in [state("running"), state("none"), state("unknown"), failed] {
            let (notice, kept) = turn(&repo(), &ci, Some(&settled("red")), AT);
            assert!(notice.is_none() && kept["settled"] == "red", "{ci}");
        }
    }

    #[test]
    fn red_since_is_kept_until_green() {
        let (_, kept) = turn(
            &repo(),
            &state("green"),
            Some(&json!({"settled": "red", "redSince": "x"})),
            AT,
        );
        assert!(kept["redSince"].is_null());
        let mut without = red();
        without["redSince"] = Value::Null;
        let (_, kept) = turn(
            &repo(),
            &without,
            Some(&json!({"settled": "red", "redSince": "2026-11-02T08:00:00Z"})),
            AT,
        );
        assert_eq!(kept["redSince"], "2026-11-02T08:00:00Z");
        let (_, kept) = turn(&repo(), &without, None, AT);
        assert_eq!(kept["redSince"], AT);
    }

    #[test]
    fn the_words_say_the_check_and_how_long() {
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
        let red = went_red(&repo(), &red(), AT);
        assert_eq!(red.message, "build failed on main at 09:22");
        assert_eq!(red.url, "https://x/1");
        let green = green_again(&repo(), Some("2026-11-02T09:22:00Z"), AT);
        assert_eq!(green.message, "red for 38 min");
        assert_eq!(green.url, "https://github.com/acme/orders/commits/main");
        assert_eq!(green_again(&repo(), None, AT).message, "its checks passed");
        assert_eq!(told("yesterday 23:50"), "yesterday 23:50");
        assert_eq!(told("Sat 14:41"), "on Sat 14:41");
        std::env::remove_var("PRW_ZONE_OFFSET_MINUTES");
    }
}
