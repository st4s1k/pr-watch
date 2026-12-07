use serde_json::{json, Value};

use super::reviews::{Review, ALREADY, NODES};
use super::threads::THREADS;
use super::{
    CommitAuthor, Edit, Facts, GhCli, Inline, MergeMethod, PrState, ReviewEvent, Standing, Thread,
    Why, Wrote, REPLY,
};
use crate::prwrites::PrWrites;
use crate::GithubError as Error;
use prw_types::commitsha::CommitSha;
use prw_types::footer::Footer;
use prw_types::gitlogin::GitLogin;
use prw_types::prkey::PrNumber;
use prw_types::settings::Repo;

pub(super) struct GithubPr<'a> {
    pub(super) github: &'a GhCli,
    pub(super) repo: &'a Repo,
    pub(super) number: PrNumber,
}

impl GithubPr<'_> {
    pub(super) fn note(&self, body: &str) -> Wrote {
        self.comment(&Footer::Short.add(body))
    }

    pub(super) fn comment(&self, body: &str) -> Wrote {
        let path = format!("repos/{}/issues/{}/comments", self.repo.repo, self.number);
        self.github.write(
            self.repo,
            &["api", &path, "--jq", ".id", "-f", &format!("body={body}")],
        )
    }

    pub(super) fn reply(&self, thread: &str, body: &str) -> Wrote {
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

    pub(super) fn commits(&self) -> Result<Vec<CommitAuthor>, Error> {
        let path = format!(
            "repos/{}/pulls/{}/commits?per_page=100",
            self.repo.repo, self.number
        );
        let listed: Value = serde_json::from_str(&self.github.read(self.repo, &["api", &path])?)
            .map_err(|why| Error::Json {
                step: "the commit list is not read",
                why,
            })?;
        Ok(listed
            .as_array()
            .into_iter()
            .flatten()
            .map(|commit| CommitAuthor {
                login: commit["author"]["login"]
                    .as_str()
                    .and_then(|raw| raw.parse().ok()),
                email: commit["commit"]["author"]["email"]
                    .as_str()
                    .unwrap_or_default()
                    .to_string(),
            })
            .collect())
    }

    pub(super) fn edit(&self, edit: &Edit) -> Wrote {
        let number = self.number.to_string();
        let mut args = vec!["pr", "edit", &number, "-R", self.repo.repo.as_str()];
        for (flag, value) in [
            ("--title", edit.title.as_deref()),
            ("--body-file", edit.body_file.as_deref()),
            ("--base", edit.base.as_deref()),
        ] {
            if let Some(value) = value {
                args.extend([flag, value]);
            }
        }
        self.github.write(self.repo, &args)
    }

    pub(super) fn set_base(&self, base: &str) -> Wrote {
        self.edit(&Edit {
            base: Some(base.into()),
            ..Edit::default()
        })
    }

    pub(super) fn requests_now(&self) -> Option<Value> {
        self.view("state,mergeCommit,reviewRequests").ok()
    }

    pub(super) fn ended(&self) -> bool {
        matches!(self.state(), PrState::Merged { .. } | PrState::Closed)
    }

    pub(super) fn comment_open(&self, body: &str) -> Wrote {
        if self.ended() {
            return Wrote::Already;
        }
        self.comment(body)
    }

    pub(super) fn comment_once(&self, body: &str) -> Wrote {
        if self.ended() || self.said_already(body) {
            return Wrote::Already;
        }
        self.comment(body)
    }

    fn said_already(&self, body: &str) -> bool {
        let Some(me) = self.repo.me.as_ref() else {
            return false;
        };
        let found = self.nodes().unwrap_or(Value::Null);
        found["comments"]["nodes"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|one| {
                one["author"]["login"]
                    .as_str()
                    .and_then(|raw| raw.parse::<GitLogin>().ok())
                    .is_some_and(|login| login.eq_ignore_ascii_case(me))
                    && one["body"]
                        .as_str()
                        .is_some_and(|text| text.trim() == body.trim())
            })
    }

    pub(super) fn approve(&self, head: &CommitSha) -> Wrote {
        match self.facts() {
            Ok(facts) if !facts.open => return refused("the PR is merged or closed"),
            Ok(facts) if facts.head != *head => {
                return refused(&format!("the head moved to {}", facts.head));
            }
            Err(garbled @ Error::Garbled { .. }) => return refused(&garbled.to_string()),
            Ok(_) | Err(_) => {}
        }
        if self.approved_at(head) {
            return Wrote::Already;
        }
        self.review(ReviewEvent::Approve, head, "", &[])
    }

    fn approved_at(&self, head: &CommitSha) -> bool {
        let Some(me) = self.repo.me.as_ref() else {
            return false;
        };
        self.reviews_out()
            .and_then(|out| Review::read(&out))
            .is_ok_and(|reviews| Review::approved_at(&reviews, me, head))
    }

    pub(super) fn fold_notes_after_merge(&self) -> Result<(), Error> {
        let Some(me) = self.repo.me.as_ref() else {
            return Ok(());
        };
        let out = self.github.graphql(self.repo, COMMENTS, self.number)?;
        let data: Value = serde_json::from_str(&out).map_err(|why| Error::Garbled {
            what: "GitHub's comments".into(),
            why,
        })?;
        let nodes = data["data"]["repository"]["pullRequest"]["comments"]["nodes"].as_array();
        self.fold(outdated(
            nodes.map_or(&[], Vec::as_slice),
            me.as_str(),
            true,
        ))
    }

    pub(super) fn fold_old_reviews(&self, lock: &str) -> Result<(), Error> {
        let Some(me) = self.repo.me.as_ref() else {
            return Ok(());
        };
        let out = self.github.graphql(self.repo, REVIEWS, self.number)?;
        let data: Value = serde_json::from_str(&out).map_err(|why| Error::Garbled {
            what: "GitHub's reviews".into(),
            why,
        })?;
        let nodes = data["data"]["repository"]["pullRequest"]["reviews"]["nodes"].as_array();
        self.fold(old_reviews(
            nodes.map_or(&[], Vec::as_slice),
            me.as_str(),
            lock,
        ))
    }

    fn fold(&self, ids: Vec<String>) -> Result<(), Error> {
        for id in ids {
            self.github.minimize(self.repo, &id).landed()?;
        }
        Ok(())
    }

    pub(super) fn ready(&self) -> Wrote {
        if let Ok(now) = self.view("state,isDraft,mergeCommit") {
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
        self.github.write(
            self.repo,
            &["pr", "ready", &number, "-R", self.repo.repo.as_str()],
        )
    }

    pub(super) fn merge(&self, method: MergeMethod, head: &CommitSha) -> Wrote {
        let number = self.number.to_string();
        let how = format!("--{}", method.word());
        self.github.write(
            self.repo,
            &[
                "pr",
                "merge",
                &number,
                "-R",
                self.repo.repo.as_str(),
                &how,
                "--match-head-commit",
                head.as_str(),
            ],
        )
    }

    pub(super) fn request_reviewers(&self, logins: &[GitLogin]) -> Wrote {
        if self
            .requests_now()
            .is_some_and(|now| needless(&now, logins))
        {
            return Wrote::Already;
        }
        self.post_reviewers(logins)
    }

    pub(super) fn remove_reviewers(&self, logins: &[GitLogin]) -> Wrote {
        self.reviewers("DELETE", logins)
    }

    fn post_reviewers(&self, logins: &[GitLogin]) -> Wrote {
        self.reviewers("POST", logins)
    }

    fn reviewers(&self, method: &str, logins: &[GitLogin]) -> Wrote {
        let path = format!(
            "repos/{}/pulls/{}/requested_reviewers",
            self.repo.repo, self.number
        );
        let fields: Vec<String> = logins
            .iter()
            .map(|login| format!("reviewers[]={login}"))
            .collect();
        let mut args = vec!["api", "-X", method, &path];
        for field in &fields {
            args.extend(["-f", field]);
        }
        self.github.write(self.repo, &args)
    }

    fn reviews_path(&self) -> String {
        format!("repos/{}/pulls/{}/reviews", self.repo.repo, self.number)
    }

    pub(super) fn facts(&self) -> Result<Facts, Error> {
        let path = format!("repos/{}/pulls/{}", self.repo.repo, self.number);
        let out = self
            .github
            .read(self.repo, &["api", &path, "--jq", Facts::JQ])?;
        Facts::read(&out)
    }

    pub(super) fn review(
        &self,
        event: ReviewEvent,
        head: &CommitSha,
        body: &str,
        inline: &[Inline],
    ) -> Wrote {
        let mut payload = json!({"event": event.word(), "commit_id": head.as_str()});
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

    pub(super) fn edit_review(&self, id: &str, body: &str) -> Wrote {
        let path = format!("{}/{id}", self.reviews_path());
        let body = format!("body={}", Footer::Short.add(body));
        self.github
            .write(self.repo, &["api", &path, "-X", "PUT", "-f", &body])
    }

    pub(super) fn standing(&self, id: &str) -> Result<Standing, Error> {
        let path = format!("{}/{id}", self.reviews_path());
        match self
            .github
            .read(self.repo, &["api", &path, "--jq", ".state"])
        {
            Ok(state) => Standing::read(&state),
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

    pub(super) fn review_off(&self, id: &str) -> bool {
        matches!(self.standing(id), Ok(Standing::Dismissed | Standing::Gone))
            || self.facts().is_ok_and(|facts| !facts.open)
    }

    pub(super) fn dismiss(&self, id: &str, message: &str) -> Wrote {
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

    pub(super) fn reviews(&self) -> Result<Vec<Value>, Error> {
        serde_json::from_str(&self.reviews_out()?).map_err(|why| Error::Garbled {
            what: "GitHub's reviews".into(),
            why,
        })
    }

    fn reviews_out(&self) -> Result<String, Error> {
        let path = format!("{}?per_page=100", self.reviews_path());
        self.github.read(self.repo, &["api", &path])
    }

    pub(super) fn nodes(&self) -> Result<Value, Error> {
        let out = self.github.graphql(self.repo, NODES, self.number)?;
        let data: Value = serde_json::from_str(&out).map_err(|why| Error::Garbled {
            what: "GitHub's reviews".into(),
            why,
        })?;
        Ok(data["data"]["repository"]["pullRequest"].clone())
    }

    pub(super) fn hide_review(&self, id: &str) -> Wrote {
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

    pub(super) fn compare(&self, from: &CommitSha, to: &CommitSha) -> Result<String, Error> {
        let path = format!("repos/{}/compare/{from}...{to}?per_page=1", self.repo.repo);
        self.github
            .read(self.repo, &["api", &path, "--jq", ".status"])
            .map(|status| status.trim().to_string())
    }

    pub(super) fn state(&self) -> PrState {
        self.view("state,mergeCommit")
            .map_or(PrState::Unknown, |pr| PrState::parse(&pr))
    }

    pub(super) fn threads(&self) -> Result<Vec<Thread>, Error> {
        Thread::list(&self.github.graphql(self.repo, THREADS, self.number)?)
    }

    pub(super) fn view(&self, fields: &str) -> Result<Value, Error> {
        let number = self.number.to_string();
        let out = self.github.read(
            self.repo,
            &[
                "pr",
                "view",
                &number,
                "--repo",
                self.repo.repo.as_str(),
                "--json",
                fields,
            ],
        )?;
        serde_json::from_str(&out).map_err(|_| Error::NotJson)
    }

    pub(super) fn diff(&self) -> Result<String, Error> {
        let number = self.number.to_string();
        self.github.read(
            self.repo,
            &["pr", "diff", &number, "--repo", self.repo.repo.as_str()],
        )
    }

    pub(super) fn conversation(&self) -> Result<Vec<Value>, Error> {
        let path = format!(
            "repos/{}/issues/{}/comments?per_page=100",
            self.repo.repo, self.number
        );
        let out = self.github.read(self.repo, &["api", &path])?;
        serde_json::from_str(&out).map_err(|_| Error::NotJson)
    }

    pub(super) fn line_comments(&self) -> Result<Vec<Value>, Error> {
        let path = format!("repos/{}/pulls/{}/comments", self.repo.repo, self.number);
        let out = self.github.read(self.repo, &["api", &path])?;
        serde_json::from_str(&out).map_err(|_| Error::NotJson)
    }

    pub(super) fn files(&self) -> Result<Vec<String>, Error> {
        let path = format!("repos/{}/pulls/{}/files", self.repo.repo, self.number);
        let out = self
            .github
            .read(self.repo, &["api", &path, "--jq", ".[].filename"])?;
        Ok(out.lines().map(String::from).collect())
    }
}

fn refused(why: &str) -> Wrote {
    Wrote::Refused(Why(why.into()))
}

fn needless(now: &Value, logins: &[GitLogin]) -> bool {
    let asked: Vec<&str> = now["reviewRequests"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|one| one["login"].as_str())
        .collect();
    let all_asked = logins.iter().all(|login| {
        asked
            .iter()
            .any(|one| one.eq_ignore_ascii_case(login.as_str()))
    });
    matches!(
        PrState::parse(now),
        PrState::Merged { .. } | PrState::Closed
    ) || all_asked
}

const KINDS: [&str; 3] = ["rebase", "progress", "lock"];
const COMMENTS: &str = "query($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { pullRequest(number: $number) { comments(last: 100) { nodes { id createdAt body isMinimized author { login } } } } } }";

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
                && one["databaseId"]
                    .as_u64()
                    .is_none_or(|id| id.to_string() != lock)
                && one["isMinimized"] != true
        })
        .filter_map(|one| one["id"].as_str().map(String::from))
        .collect()
}
