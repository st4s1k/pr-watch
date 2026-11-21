//! One PR on GitHub: its reads and writes, each asking only for what is new.

use serde_json::{json, Value};

use super::reviews::{ALREADY, NODES};
use super::threads::{thread, THREADS};
use super::{Edit, Facts, Github, Inline, PrState, Standing, Thread, Why, Wrote, REPLY};
use crate::footer::Footer;
use crate::settings::Repo;
use crate::GithubError as Error;

/// One PR on GitHub: its repo and number are held, so a method asks only for what is new.
pub struct GithubPr<'a> {
    pub(super) github: &'a Github,
    pub(super) repo: &'a Repo,
    pub(super) number: u64,
}

impl GithubPr<'_> {
    /// A comment on the PR's conversation with the `footer` on it: what PR Watch says in its own name.
    pub fn note(&self, body: &str) -> Wrote {
        self.comment(&Footer::Short.add(body))
    }

    /// One comment in the PR's conversation (`body` is posted as it is: the caller frames it, see `footer`).
    pub fn comment(&self, body: &str) -> Wrote {
        let path = format!("repos/{}/issues/{}/comments", self.repo.repo, self.number);
        self.github.write(
            self.repo,
            &["api", &path, "--jq", ".id", "-f", &format!("body={body}")],
        )
    }

    /// One reply in a review thread (`thread` is its node id); the `footer` goes on at the end.
    pub fn reply(&self, thread: &str, body: &str) -> Wrote {
        let body = Footer::Short.add(body);
        self.github.write(
            self.repo,
            &[
                "api",
                "graphql",
                "-f",
                &format!("query={REPLY}"),
                "-f",
                &format!("thread={thread}"),
                "-f",
                &format!("body={body}"),
            ],
        )
    }

    /// The commits of the PR (the first 100) as (GitHub login, author email) each: who made them. A commit GitHub
    /// cannot tie to an account has no login.
    pub fn commits(&self) -> Result<Vec<(String, String)>, Error> {
        let path = format!(
            "repos/{}/pulls/{}/commits?per_page=100",
            self.repo.repo, self.number
        );
        let listed: Value = serde_json::from_str(&self.github.read(self.repo, &["api", &path])?)
            .map_err(|why| Error::Json {
                step: "the commit list is not read",
                why,
            })?;
        let text = |commit: &Value, at: &[&str]| {
            at.iter()
                .fold(commit, |here, name| &here[*name])
                .as_str()
                .unwrap_or_default()
                .to_string()
        };
        Ok(listed
            .as_array()
            .into_iter()
            .flatten()
            .map(|commit| {
                (
                    text(commit, &["author", "login"]),
                    text(commit, &["commit", "author", "email"]),
                )
            })
            .collect())
    }

    /// `gh pr edit <number> [--title <text>] [--body-file <file>] [--base <branch>]`.
    pub fn edit(&self, edit: &Edit) -> Wrote {
        let number = self.number.to_string();
        let mut args = vec!["pr", "edit", &number, "-R", &self.repo.repo];
        for (flag, value) in [
            ("--title", edit.title),
            ("--body-file", edit.body_file),
            ("--base", edit.base),
        ] {
            if let Some(value) = value {
                args.extend([flag, value]);
            }
        }
        self.github.write(self.repo, &args)
    }

    /// The write that moves a stranded PR onto main.
    pub fn set_base(&self, base: &str) -> Wrote {
        self.edit(&Edit {
            base: Some(base),
            ..Edit::default()
        })
    }

    /// The PR as GitHub says it now, in one read: its state and who was asked to review. None when GitHub does not
    /// answer.
    pub(super) fn requests_now(&self) -> Option<Value> {
        self.view("state,mergeCommit,reviewRequests").ok()
    }

    /// True when the PR is merged or closed.
    pub(super) fn ended(&self) -> bool {
        matches!(self.state(), PrState::Merged { .. } | PrState::Closed)
    }

    /// A comment in the PR's conversation unless the PR is merged or closed: a note nobody reads any more.
    pub fn comment_open(&self, body: &str) -> Wrote {
        if self.ended() {
            return Wrote::Already;
        }
        self.comment(body)
    }

    /// `comment_open`, and not twice: a comment of yours with these very words in the last 100 is `Already`. For a note
    /// that names what it is about (the heads of a rebase) or one sent again after an answer was lost.
    pub fn comment_once(&self, body: &str) -> Wrote {
        if self.ended() || self.said_already(body) {
            return Wrote::Already;
        }
        self.comment(body)
    }

    /// True when a comment of yours in the last 100 has these words.
    fn said_already(&self, body: &str) -> bool {
        let found = self.nodes().unwrap_or(Value::Null);
        found["comments"]["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|one| {
                one["author"]["login"]
                    .as_str()
                    .is_some_and(|login| login.eq_ignore_ascii_case(&self.repo.me))
                    && one["body"]
                        .as_str()
                        .is_some_and(|text| text.trim() == body.trim())
            })
    }

    /// Your approval at `head`, unless GitHub shows one there already (`Already`). Refused when the PR is merged or
    /// closed, or its head is not `head`: an approval of code you did not read.
    pub fn approve(&self, head: &str) -> Wrote {
        if let Ok(facts) = self.facts() {
            if !facts.open {
                return refused("the PR is merged or closed");
            }
            if facts.head != head {
                return refused(&format!("the head moved to {}", facts.head));
            }
        }
        if self.approved_at(head) {
            return Wrote::Already;
        }
        self.review("APPROVE", head, "", &[])
    }

    /// True when the last review of yours that says anything is an approval at `head`.
    fn approved_at(&self, head: &str) -> bool {
        let Ok(reviews) = self.reviews() else {
            return false;
        };
        let mine = reviews.iter().rev().find(|one| {
            one["user"]["login"]
                .as_str()
                .is_some_and(|login| login.eq_ignore_ascii_case(&self.repo.me))
                && one["state"] != "PENDING"
        });
        mine.is_some_and(|one| one["state"] == "APPROVED" && one["commit_id"] == head)
    }

    /// The PR merged: fold away every note of PR Watch's kinds on it (one read of its comments).
    pub fn fold_notes_after_merge(&self) -> Result<(), Error> {
        let out = self.github.graphql(self.repo, COMMENTS, self.number)?;
        let data: Value = serde_json::from_str(&out).map_err(|why| Error::Garbled {
            what: "GitHub's comments".into(),
            why,
        })?;
        let nodes = data["data"]["repository"]["pullRequest"]["comments"]["nodes"].as_array();
        self.fold(outdated(
            nodes.map_or(&[], Vec::as_slice),
            &self.repo.me,
            true,
        ))
    }

    /// A pass started and its own lock (`lock`) is up: fold our earlier locks and change requests on the PR away. One
    /// read of its reviews; a fold GitHub refuses is an Err for the caller to log, and the pass goes on.
    pub fn fold_old_reviews(&self, lock: &str) -> Result<(), Error> {
        let out = self.github.graphql(self.repo, REVIEWS, self.number)?;
        let data: Value = serde_json::from_str(&out).map_err(|why| Error::Garbled {
            what: "GitHub's reviews".into(),
            why,
        })?;
        let nodes = data["data"]["repository"]["pullRequest"]["reviews"]["nodes"].as_array();
        self.fold(old_reviews(
            nodes.map_or(&[], Vec::as_slice),
            &self.repo.me,
            lock,
        ))
    }

    /// Fold each of these nodes away as outdated, stopping at the first GitHub refuses.
    fn fold(&self, ids: Vec<String>) -> Result<(), Error> {
        for id in ids {
            self.github.minimize(self.repo, &id).landed()?;
        }
        Ok(())
    }

    /// `gh pr ready <number> -R <repo>`: marks a draft PR ready for review. Checks `view("state,isDraft")` first:
    /// refuses a merged or closed PR, and returns `Already` when an open PR is already ready.
    pub fn ready(&self) -> Wrote {
        if let Ok(now) = self.view("state,isDraft") {
            match PrState::parse(&now) {
                PrState::Merged { .. } => {
                    return Wrote::Refused(Why("PR is already merged".into()));
                }
                PrState::Closed => {
                    return Wrote::Refused(Why("PR is closed".into()));
                }
                PrState::Open if now["isDraft"] == false => return Wrote::Already,
                PrState::Open | PrState::Unknown => {}
            }
        }
        let number = self.number.to_string();
        self.github
            .write(self.repo, &["pr", "ready", &number, "-R", &self.repo.repo])
    }

    /// `gh pr merge --<method> --match-head-commit <head>`: GitHub merges only the head that was read, never with
    /// `--admin` and never by its own auto-merge: the repo's rules decide.
    pub fn merge(&self, method: &str, head: &str) -> Wrote {
        let number = self.number.to_string();
        let how = format!("--{method}");
        self.github.write(
            self.repo,
            &[
                "pr",
                "merge",
                &number,
                "-R",
                &self.repo.repo,
                &how,
                "--match-head-commit",
                head,
            ],
        )
    }

    /// The logins asked to review the PR, in one request, unless GitHub shows no request is needed: the PR merged or
    /// closed, or has every one of them asked already (`Already`).
    pub fn request_reviewers(&self, logins: &[&str]) -> Wrote {
        if self
            .requests_now()
            .is_some_and(|now| needless(&now, logins))
        {
            return Wrote::Already;
        }
        self.post_reviewers(logins)
    }

    fn post_reviewers(&self, logins: &[&str]) -> Wrote {
        let path = format!(
            "repos/{}/pulls/{}/requested_reviewers",
            self.repo.repo, self.number
        );
        let fields: Vec<String> = logins
            .iter()
            .map(|login| format!("reviewers[]={login}"))
            .collect();
        let mut args = vec!["api", "-X", "POST", &path];
        for field in &fields {
            args.extend(["-f", field]);
        }
        self.github.write(self.repo, &args)
    }

    fn reviews_path(&self) -> String {
        format!("repos/{}/pulls/{}/reviews", self.repo.repo, self.number)
    }

    pub fn facts(&self) -> Result<Facts, Error> {
        let path = format!("repos/{}/pulls/{}", self.repo.repo, self.number);
        let jq = "[.state,.head.sha,.user.login,.base.ref,.base.repo.default_branch]|@tsv";
        let out = self.github.read(self.repo, &["api", &path, "--jq", jq])?;
        let mut parts = out.trim().split('\t').map(str::to_string);
        let mut next = || parts.next().unwrap_or_default();
        Ok(Facts {
            open: next() == "open",
            head: next(),
            author: next(),
            base: next(),
            default_branch: next(),
        })
    }

    /// A review: `event` (REQUEST_CHANGES, COMMENT or APPROVE) with a body and inline comments; `Done` holds the id
    /// GitHub gave it. The body goes up as JSON on stdin: gh's `-f comments[][path]` fields mix up the comments (and
    /// drop fields) when there is more than one.
    pub fn review(&self, event: &str, head: &str, body: &str, inline: &[Inline]) -> Wrote {
        let mut payload = json!({"event": event});
        if !head.is_empty() {
            payload["commit_id"] = head.into();
        }
        if !inline.is_empty() {
            payload["comments"] = inline
                .iter()
                .map(|one| {
                    let text = Footer::Inline.add(&one.body);
                    json!({"path": one.path, "line": one.line, "body": text})
                })
                .collect();
        }
        if !body.is_empty() {
            payload["body"] = Footer::Short.add(body).into();
        }
        let path = self.reviews_path();
        self.github.write_with_input(
            self.repo,
            &["api", &path, "--jq", ".id", "--input", "-"],
            &payload.to_string(),
        )
    }

    /// The body of a review of ours, replaced.
    pub fn edit_review(&self, id: &str, body: &str) -> Wrote {
        let path = format!("{}/{id}", self.reviews_path());
        let body = format!("body={}", Footer::Short.add(body));
        self.github
            .write(self.repo, &["api", &path, "-X", "PUT", "-f", &body])
    }

    /// The review as GitHub shows it: active, dismissed (by anyone) or gone.
    pub fn standing(&self, id: &str) -> Result<Standing, Error> {
        let path = format!("{}/{id}", self.reviews_path());
        match self
            .github
            .read(self.repo, &["api", &path, "--jq", ".state"])
        {
            Ok(state) if state.trim() == "DISMISSED" => Ok(Standing::Dismissed),
            Ok(_) => Ok(Standing::Active),
            Err(Error::Gone(_)) => Ok(Standing::Gone),
            Err(
                why @ (Error::NoGh
                | Error::GhTimedOut
                | Error::NoNode(_)
                | Error::NotModified(_)
                | Error::Gh(_)
                | Error::Garbled { .. }
                | Error::NotJson
                | Error::Json { .. }),
            ) => Err(why),
        }
    }

    /// True when the review needs no dismissal: it is dismissed (by anyone) or gone, or the PR is merged or closed.
    pub fn review_off(&self, id: &str) -> bool {
        matches!(self.standing(id), Ok(Standing::Dismissed | Standing::Gone))
            || self.facts().is_ok_and(|facts| !facts.open)
    }

    /// The review dismissed. One dismissed already, gone, or on a PR that merged or closed is `Already`: GitHub is asked
    /// first, and a refusal that says dismissed (a person did it between) counts the same.
    pub fn dismiss(&self, id: &str, message: &str) -> Wrote {
        if self.review_off(id) {
            return Wrote::Already;
        }
        let path = format!("{}/{id}/dismissals", self.reviews_path());
        let wrote = self.github.write(
            self.repo,
            &[
                "api",
                &path,
                "-X",
                "PUT",
                "-f",
                "event=DISMISS",
                "-f",
                &format!("message={message}"),
            ],
        );
        match wrote {
            Wrote::Refused(why) if why.0.contains(ALREADY) => Wrote::Already,
            other => other,
        }
    }

    /// Every review of the PR as the REST list gives it (the first 100).
    pub fn reviews(&self) -> Result<Vec<Value>, Error> {
        let path = format!("{}?per_page=100", self.reviews_path());
        let out = self.github.read(self.repo, &["api", &path])?;
        serde_json::from_str(&out).map_err(|why| Error::Garbled {
            what: "GitHub's reviews".into(),
            why,
        })
    }

    /// The last 100 reviews and comments of the PR as GraphQL gives them: `{"reviews": {"nodes"}, "comments": {"nodes"}}`.
    pub fn nodes(&self) -> Result<Value, Error> {
        let out = self.github.graphql(self.repo, NODES, self.number)?;
        let data: Value = serde_json::from_str(&out).map_err(|why| Error::Garbled {
            what: "GitHub's reviews".into(),
            why,
        })?;
        Ok(data["data"]["repository"]["pullRequest"].clone())
    }

    /// Fold a review of ours away (GitHub's "outdated" fold), by its REST id. A review that is gone is `Already`.
    pub fn hide_review(&self, id: &str) -> Wrote {
        let path = format!("{}/{id}", self.reviews_path());
        match self
            .github
            .read(self.repo, &["api", &path, "--jq", ".node_id"])
        {
            Ok(node) => self.github.minimize(self.repo, node.trim()),
            Err(Error::Gone(_)) => Wrote::Already,
            Err(other) => Wrote::Refused(Why(other.to_string())),
        }
    }

    /// How the head `to` stands to the head `from`, GitHub's word for it: "ahead" (only commits added), "identical",
    /// "diverged" (a rebase or a rewrite) or "behind".
    pub fn compare(&self, from: &str, to: &str) -> Result<String, Error> {
        let path = format!("repos/{}/compare/{from}...{to}?per_page=1", self.repo.repo);
        self.github
            .read(self.repo, &["api", &path, "--jq", ".status"])
            .map(|status| status.trim().to_string())
    }

    /// The PR's state; `Unknown` when GitHub does not answer.
    pub fn state(&self) -> PrState {
        self.view("state,mergeCommit")
            .map_or(PrState::Unknown, |pr| PrState::parse(&pr))
    }

    pub fn threads(&self) -> Result<Vec<Thread>, Error> {
        let out = self.github.graphql(self.repo, THREADS, self.number)?;
        let data: Value = serde_json::from_str(&out).map_err(|why| Error::Garbled {
            what: "GitHub's threads".into(),
            why,
        })?;
        let nodes = data["data"]["repository"]["pullRequest"]["reviewThreads"]["nodes"].as_array();
        Ok(nodes.into_iter().flatten().map(thread).collect())
    }

    /// `gh pr view --json <fields>`, parsed.
    pub fn view(&self, fields: &str) -> Result<Value, Error> {
        let number = self.number.to_string();
        let out = self.github.read(
            self.repo,
            &[
                "pr",
                "view",
                &number,
                "--repo",
                &self.repo.repo,
                "--json",
                fields,
            ],
        )?;
        serde_json::from_str(&out).map_err(|_| Error::NotJson)
    }

    /// The PR's whole diff.
    pub fn diff(&self) -> Result<String, Error> {
        let number = self.number.to_string();
        self.github.read(
            self.repo,
            &["pr", "diff", &number, "--repo", &self.repo.repo],
        )
    }

    /// The last 100 comments in the PR's conversation, as GitHub's list gives them.
    pub fn conversation(&self) -> Result<Vec<Value>, Error> {
        let path = format!(
            "repos/{}/issues/{}/comments?per_page=100",
            self.repo.repo, self.number
        );
        let out = self.github.read(self.repo, &["api", &path])?;
        serde_json::from_str(&out).map_err(|_| Error::NotJson)
    }

    /// The inline comments of the PR's review threads, as GitHub's list gives them.
    pub fn line_comments(&self) -> Result<Vec<Value>, Error> {
        let path = format!("repos/{}/pulls/{}/comments", self.repo.repo, self.number);
        let out = self.github.read(self.repo, &["api", &path])?;
        serde_json::from_str(&out).map_err(|_| Error::NotJson)
    }

    /// The name of each file the PR changes.
    pub fn files(&self) -> Result<Vec<String>, Error> {
        let path = format!("repos/{}/pulls/{}/files", self.repo.repo, self.number);
        let out = self
            .github
            .read(self.repo, &["api", &path, "--jq", ".[].filename"])?;
        Ok(out.lines().map(String::from).collect())
    }
}

// The read-first rule: a write reads its target as it is now, and writes nothing when what a person did by hand, or an
// earlier write of ours, already did the job (DECISIONS "No outbox"). A read that does not answer does not stop the
// write: the write meets the same trouble and says so, as `Unreached` or `Unsure`.
fn refused(why: &str) -> Wrote {
    Wrote::Refused(Why(why.into()))
}

/// True when the PR as GitHub says it now needs no request: it merged or closed, or every one of `logins` is asked
/// already. A draft is the owner's to skip: it reads the draft from its picture.
fn needless(now: &Value, logins: &[&str]) -> bool {
    let asked: Vec<&str> = now["reviewRequests"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|one| one["login"].as_str())
        .collect();
    let all_asked = logins
        .iter()
        .all(|login| asked.iter().any(|one| one.eq_ignore_ascii_case(login)));
    matches!(
        PrState::parse(now),
        PrState::Merged { .. } | PrState::Closed
    ) || all_asked
}

// Hiding PR Watch's own older notes on the maintainer's PRs as outdated. A note carries a hidden line that names its
// kind (`<!-- pr-watch:rebase -->`, `progress` or `lock`; PR Watch's rebase note and the ticket sessions' notes). Of
// each kind only the newest stays shown; when the PR merges, all of them go. A note with no marker is never hidden
// (a fix note, a reply, anything a person wrote), except an old rebase note from before the marker, which is known by
// the exact start of its words.
const KINDS: [&str; 3] = ["rebase", "progress", "lock"];
const COMMENTS: &str = "query($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { pullRequest(number: $number) { comments(last: 100) { nodes { id createdAt body isMinimized author { login } } } } } }";

/// The kind of a note: the marker line it carries, or for a rebase note from before the marker, the start of its words.
fn kind(body: &str) -> Option<&'static str> {
    if let Some(found) = KINDS.iter().find(|kind| {
        let marker = format!("<!-- pr-watch:{kind} -->");
        body.lines().any(|line| line.trim() == marker)
    }) {
        return Some(found);
    }
    let merged = body
        .strip_prefix('#')
        .map(|rest| rest.trim_start_matches(|c: char| c.is_ascii_digit()))
        .is_some_and(|rest| rest.starts_with(" merged; rebased on "));
    (body.starts_with("Rebased on ") || body.starts_with("Rebased onto ") || merged)
        .then_some("rebase")
}

/// The node ids to fold away among a PR's comments (`comments` is GitHub's `nodes`, oldest first): the notes of `me`
/// that are still shown and are not the newest of their kind, or all of them when the PR `merged`.
pub fn outdated(comments: &[Value], me: &str, merged: bool) -> Vec<String> {
    let notes: Vec<(&Value, &str)> = comments
        .iter()
        .filter(|one| {
            one["author"]["login"]
                .as_str()
                .is_some_and(|login| login.eq_ignore_ascii_case(me))
        })
        .filter_map(|one| Some((one, kind(one["body"].as_str()?)?)))
        .collect();
    let newest = |of: &str| {
        notes
            .iter()
            .rev()
            .find(|(_, kind)| *kind == of)
            .map(|n| n.0)
    };
    notes
        .iter()
        .filter(|(one, of)| merged || !newest(of).is_some_and(|last| std::ptr::eq(last, *one)))
        .filter(|(one, _)| one["isMinimized"] != true)
        .filter_map(|(one, _)| one["id"].as_str().map(String::from))
        .collect()
}

const REVIEWS: &str = "query($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { pullRequest(number: $number) { reviews(last: 100) { nodes { id databaseId state body isMinimized author { login } } } } } }";

/// The node ids of our reviews that a new pass folds away (`reviews` is GitHub's `nodes`): ours (`me`), with the AI
/// footer, dismissed or a change request, not the new lock (`lock`, its REST id) and not folded yet. The new lock is our
/// newest review, so every older change request is one GitHub no longer counts. Approvals, finding reviews and a
/// person's review stay.
fn old_reviews(reviews: &[Value], me: &str, lock: &str) -> Vec<String> {
    reviews
        .iter()
        .filter(|one| {
            one["author"]["login"]
                .as_str()
                .is_some_and(|login| login.eq_ignore_ascii_case(me))
                && ["DISMISSED", "CHANGES_REQUESTED"].contains(&one["state"].as_str().unwrap_or(""))
                && one["body"]
                    .as_str()
                    .is_some_and(|body| body.trim_end().ends_with(Footer::Short.text()))
                && !one["databaseId"]
                    .as_u64()
                    .is_some_and(|id| id.to_string() == lock)
                && one["isMinimized"] != true
        })
        .filter_map(|one| one["id"].as_str().map(String::from))
        .collect()
}
