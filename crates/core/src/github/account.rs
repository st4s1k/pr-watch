//! What GitHub says of an account and its repos on one host: who `gh` posts as, whether it can read a repo, where you
//! worked, and every repo you can see. The reasons are cut to one short line, for a settings screen.
use super::wrote::said;
use super::Github;
use crate::reach::Reach;

/// The longest reason these reads give.
const REASON: usize = 160;

/// `why` cut to `REASON` characters.
fn brief(why: String) -> String {
    why.chars().take(REASON).collect()
}

/// A failed account read: its short reason, and how far the call got.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unread {
    pub why: String,
    pub reach: Reach,
}

impl Github {
    /// `gh <args>` on `host`: its stdout, or the reason with how far the call got, read before the words are flattened
    /// (a call killed at its limit got no answer).
    fn asked(&self, host: &str, args: &[&str]) -> Result<String, Unread> {
        self.run(host, args, "").map_err(|failed| Unread {
            reach: failed.reach(),
            why: brief(said(&failed)),
        })
    }

    /// The account `gh` posts as on `host`.
    pub fn login(&self, host: &str) -> Result<String, Unread> {
        self.asked(host, &["api", "user", "--jq", ".login"])
            .map(|out| out.trim().to_string())
    }

    /// None when `gh` can read `repo` (owner/repo) on `host`, else why not.
    pub fn unreadable(&self, host: &str, repo: &str) -> Option<Unread> {
        self.asked(
            host,
            &["api", &format!("repos/{repo}"), "--jq", "{n: .full_name}"],
        )
        .err()
    }

    /// The PRs a search finds, one line each: `<repository_url>\t<date>`, `date` being the field to give (`created_at`
    /// or `updated_at`).
    pub fn searched(&self, host: &str, query: &str, date: &str) -> Result<String, String> {
        self.read_on(
            host,
            &[
                "api",
                "search/issues",
                "--paginate",
                "-X",
                "GET",
                "-f",
                &format!("q={query}"),
                "-f",
                "per_page=100",
                "--jq",
                &format!(".items[] | [.repository_url, .{date}] | @tsv"),
            ],
        )
        .map_err(brief)
    }

    /// Every repo you can see on `host`, archived ones left out, one line each: `<owner/repo>\t<true if private>`.
    pub fn visible(&self, host: &str) -> Result<String, String> {
        self.read_on(
            host,
            &[
                "api",
                "user/repos?per_page=100&sort=pushed&affiliation=owner,collaborator,organization_member",
                "--paginate",
                "--jq",
                r#".[] | select(.archived | not) | [.full_name, (.private | tostring)] | @tsv"#,
            ],
        )
        .map_err(brief)
    }

    /// Whether `gh` is signed in on `host`.
    pub fn signed_in(&self, host: &str) -> bool {
        self.read_on(host, &["auth", "status"]).is_ok()
    }

    /// True when `host` does not answer for lack of a network: a timeout, DNS, a refused or reset connection.
    pub fn unreachable(&self, host: &str) -> bool {
        self.look(host, &["api", "rate_limit"])
            .is_err_and(|failed| failed.is_network())
    }
}
