use serde::Deserialize;
use serde_json::{json, Value};

use super::checkspage::ChecksPage;
use super::commentlist::CommentList;
use super::deadline::Deadline;
use super::linelist::LineList;
use super::postedanswer::PostedAnswer;
use super::reviewlist::ReviewList;
use super::reviews::{ReviewAnswer, ALREADY, NODES};
use super::state::StateAnswer;
use super::threads::{ThreadAnswer, THREADS};
use super::viewanswer::ViewAnswer;
use super::{GithubApi, LIMIT, REPLY};
use prw_core::githost::{
    Check, CommitAuthor, Detail, Edit, Facts, GitHost, HostComment, HostReview, Inline,
    LineComment, MergeMethod, Note, Outdated, Posted, PrState, ReviewEvent, Standing, Summary,
    Thread, Why, Wrote,
};
use prw_core::HostError as Error;
use prw_types::commitsha::CommitSha;
use prw_types::footer::Footer;
use prw_types::gitlogin::GitLogin;
use prw_types::prkey::PrNumber;
use prw_types::settings::Repo;

pub(super) struct GithubPr<'a> {
    pub(super) github: &'a GithubApi,
    pub(super) repo: &'a Repo,
    pub(super) number: PrNumber,
}

impl GithubPr<'_> {
    pub(super) fn note(&self, body: &str) -> Wrote {
        self.comment(&Footer::Short.add(body))
    }

    pub(super) fn comment(&self, body: &str) -> Wrote {
        if let Err(refused) = GithubApi::check_outward(self.repo, body) {
            return refused;
        }
        let path = format!("repos/{}/issues/{}/comments", self.repo.repo, self.number);
        match self
            .github
            .write_rest(self.repo, "POST", &path, Some(json!({"body": body})))
        {
            Wrote::Done(out) => Wrote::Done(GithubApi::json_id(&out)),
            other => other,
        }
    }

    pub(super) fn reply(&self, thread: &str, body: &str) -> Wrote {
        if let Err(refused) = GithubApi::check_outward(self.repo, body) {
            return refused;
        }
        let body = Footer::Short.add(body);
        self.github
            .write_graphql(self.repo, REPLY, &json!({"thread": thread, "body": body}))
    }

    fn pages(&self, path: &str) -> Result<Vec<Value>, Error> {
        let sep = if path.contains('?') { '&' } else { '?' };
        let paged = format!("{path}{sep}per_page=100");
        self.github
            .api
            .pages(&self.repo.host, &paged, LIMIT)
            .map_err(Error::from_failed)
    }

    pub(super) fn commits(&self) -> Result<Vec<CommitAuthor>, Error> {
        let path = format!("repos/{}/pulls/{}/commits", self.repo.repo, self.number);
        let listed = self.pages(&path)?;
        Ok(listed
            .iter()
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
        let mut payload = serde_json::Map::new();
        if let Some(title) = &edit.title {
            if let Err(refused) = GithubApi::check_outward(self.repo, title) {
                return refused;
            }
            payload.insert("title".into(), Value::String(title.clone()));
        }
        if let Some(body_file) = &edit.body_file {
            let body = match std::fs::read_to_string(body_file) {
                Ok(body) => body,
                Err(why) => return refused(&format!("cannot read {body_file}: {why}")),
            };
            if let Err(refused) = GithubApi::check_outward(self.repo, &body) {
                return refused;
            }
            payload.insert("body".into(), Value::String(body));
        }
        if let Some(base) = &edit.base {
            payload.insert("base".into(), Value::String(base.clone()));
        }
        let path = format!("repos/{}/pulls/{}", self.repo.repo, self.number);
        self.github
            .write_rest(self.repo, "PATCH", &path, Some(Value::Object(payload)))
    }

    pub(super) fn set_base(&self, base: &str) -> Wrote {
        self.edit(&Edit {
            base: Some(base.into()),
            ..Edit::default()
        })
    }

    pub(super) fn requests_now(&self) -> Option<Value> {
        self.view(ViewAnswer::REQUESTS).ok()
    }

    pub(super) fn ended(&self) -> Result<bool, Error> {
        let pr = self.view(ViewAnswer::STATE)?;
        Ok(matches!(
            StateAnswer::parse(&pr),
            PrState::Merged { .. } | PrState::Closed
        ))
    }

    pub(super) fn comment_once(&self, body: &str) -> Wrote {
        if let Err(refused) = GithubApi::check_outward(self.repo, body) {
            return refused;
        }
        match self.ended() {
            Ok(true) => return Wrote::Already,
            Ok(false) => {}
            Err(why) => return Wrote::Unreached(Why(why.to_string())),
        }
        match self.said_already(body) {
            Ok(true) => return Wrote::Already,
            Ok(false) => {}
            Err(why) => return Wrote::Unreached(Why(why.to_string())),
        }
        self.comment(body)
    }

    fn known_login(&self) -> Result<&GitLogin, Error> {
        self.repo.me.as_ref().ok_or(Error::LoginUnknown)
    }

    fn said_already(&self, body: &str) -> Result<bool, Error> {
        let me = self.known_login()?;
        let found = self.posted()?;
        Ok(found.comments.iter().any(|one| {
            one.by
                .as_deref()
                .and_then(|raw| raw.parse::<GitLogin>().ok())
                .is_some_and(|login| login.eq_ignore_ascii_case(me))
                && one.body.trim() == body.trim()
        }))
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
        match self.approved_at(head) {
            Ok(true) => Wrote::Already,
            Ok(false) => self.review(ReviewEvent::Approve, head, "", &[]),
            Err(garbled @ Error::Garbled { .. }) => refused(&garbled.to_string()),
            Err(why) => Wrote::Unreached(Why(format!(
                "your reviews on the PR could not be read: {why}"
            ))),
        }
    }

    fn approved_at(&self, head: &CommitSha) -> Result<bool, Error> {
        let me = self.known_login()?;
        let reviews = ReviewAnswer::read(&self.reviews_out()?)?;
        Ok(ReviewAnswer::approved_at(&reviews, me, head))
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
        let notes: Vec<Note<'_>> = nodes
            .into_iter()
            .flatten()
            .map(|node| Note {
                id: node["id"].as_str().unwrap_or_default(),
                by: node["author"]["login"].as_str().unwrap_or_default(),
                body: node["body"].as_str().unwrap_or_default(),
                hidden: node["isMinimized"] == true,
            })
            .collect();
        self.fold(Outdated::ids(&notes, me.as_str(), true))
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
        let query = format!(
            "query($owner: String!, $name: String!) {{ repository(owner: $owner, name: $name) {{ \
             again: pullRequest(number: {}) {{ id state mergeCommit {{ oid }} isDraft }} }} }}",
            self.number
        );
        let mut variables = serde_json::Map::new();
        variables.insert("owner".into(), self.repo.repo.owner().into());
        variables.insert("name".into(), self.repo.repo.name().into());
        let now =
            match self
                .github
                .api
                .graphql(&self.repo.host, &query, &Value::Object(variables), LIMIT)
            {
                Ok(out) => serde_json::from_str::<Value>(&out)
                    .ok()
                    .map(|mut body| body["data"]["repository"]["again"].take()),
                Err(failed) => return super::wrote::WriteAnswer::classify(&failed),
            };
        let Some(now) = now.filter(|node| !node.is_null()) else {
            return refused("GitHub's PR is not read");
        };
        match StateAnswer::parse(&now) {
            PrState::Merged { .. } => return refused("PR is already merged"),
            PrState::Closed => return refused("PR is closed"),
            PrState::Open if now["isDraft"] == false => return Wrote::Already,
            PrState::Open | PrState::Unknown => {}
        }
        let Some(id) = now["id"].as_str().filter(|id| !id.is_empty()) else {
            return refused("GitHub's PR has no id");
        };
        self.github
            .write_graphql(self.repo, READY, &json!({"id": id}))
    }

    pub(super) fn merge(&self, method: MergeMethod, head: &CommitSha) -> Wrote {
        let path = format!("repos/{}/pulls/{}/merge", self.repo.repo, self.number);
        self.github.write_rest(
            self.repo,
            "PUT",
            &path,
            Some(json!({"sha": head.as_str(), "merge_method": method.word()})),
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
        let wrote = self.reviewers("DELETE", logins);
        let Wrote::Done(body) = wrote else {
            return wrote;
        };
        let kept = kept_reviewers(&body, logins);
        if kept.is_empty() {
            Wrote::Done(body)
        } else {
            refused(&format!(
                "GitHub kept {} as a reviewer (CODEOWNERS or branch rules)",
                kept.join(", ")
            ))
        }
    }

    fn post_reviewers(&self, logins: &[GitLogin]) -> Wrote {
        self.reviewers("POST", logins)
    }

    fn reviewers(&self, method: &'static str, logins: &[GitLogin]) -> Wrote {
        let path = format!(
            "repos/{}/pulls/{}/requested_reviewers",
            self.repo.repo, self.number
        );
        let who: Vec<&str> = logins.iter().map(GitLogin::as_str).collect();
        self.github
            .write_rest(self.repo, method, &path, Some(json!({"reviewers": who})))
    }

    fn reviews_path(&self) -> String {
        format!("repos/{}/pulls/{}/reviews", self.repo.repo, self.number)
    }

    pub(super) fn facts(&self) -> Result<Facts, Error> {
        let path = format!("repos/{}/pulls/{}", self.repo.repo, self.number);
        let out = self.github.read(self.repo, &path)?;
        ReviewAnswer::facts(&out)
    }

    pub(super) fn review(
        &self,
        event: ReviewEvent,
        head: &CommitSha,
        body: &str,
        inline: &[Inline],
    ) -> Wrote {
        if let Err(refused) = GithubApi::check_outward(self.repo, body) {
            return refused;
        }
        for one in inline {
            if let Err(refused) = GithubApi::check_outward(self.repo, &one.body) {
                return refused;
            }
        }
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
        match self
            .github
            .write_rest(self.repo, "POST", &path, Some(payload))
        {
            Wrote::Done(out) => Wrote::Done(GithubApi::json_id(&out)),
            other => other,
        }
    }

    pub(super) fn edit_review(&self, id: &str, body: &str) -> Wrote {
        if let Err(refused) = GithubApi::check_outward(self.repo, body) {
            return refused;
        }
        let path = format!("{}/{id}", self.reviews_path());
        self.github.write_rest(
            self.repo,
            "PUT",
            &path,
            Some(json!({"body": Footer::Short.add(body)})),
        )
    }

    pub(super) fn standing(&self, id: &str) -> Result<Standing, Error> {
        let path = format!("{}/{id}", self.reviews_path());
        match self.github.read(self.repo, &path) {
            Ok(state) => ReviewAnswer::standing(&state),
            Err(Error::Gone(_)) => Ok(Standing::Gone),
            Err(
                why @ (Error::NoProgram
                | Error::LoginUnknown
                | Error::TimedOut
                | Error::Halted(_)
                | Error::Unreached { .. }
                | Error::NoNode(_)
                | Error::NotModified(_)
                | Error::Said(_)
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
        if let Err(refused) = GithubApi::check_outward(self.repo, message) {
            return refused;
        }
        if self.review_off(id) {
            return Wrote::Already;
        }
        let path = format!("{}/{id}/dismissals", self.reviews_path());
        let wrote = self.github.write_rest(
            self.repo,
            "PUT",
            &path,
            Some(json!({"event": "DISMISS", "message": message})),
        );
        match wrote {
            Wrote::Refused(why) if why.0.contains(ALREADY) => Wrote::Already,
            other => other,
        }
    }

    pub(super) fn reviews(&self) -> Result<Vec<HostReview>, Error> {
        ReviewList::read(&self.reviews_out()?).map_err(|why| Error::Garbled {
            what: "GitHub's reviews".into(),
            why,
        })
    }

    fn reviews_out(&self) -> Result<String, Error> {
        let listed = self.pages(&self.reviews_path())?;
        Ok(Value::Array(listed).to_string())
    }

    pub(super) fn posted(&self) -> Result<Posted, Error> {
        let out = self.github.graphql(self.repo, NODES, self.number)?;
        PostedAnswer::read(&out).map_err(|why| Error::Garbled {
            what: "GitHub's reviews".into(),
            why,
        })
    }

    pub(super) fn hide_review(&self, id: &str) -> Wrote {
        let path = format!("{}/{id}", self.reviews_path());
        match self.github.read(self.repo, &path) {
            Ok(out) => {
                let node = serde_json::from_str::<Value>(&out).ok().and_then(|body| {
                    body["node_id"]
                        .as_str()
                        .map(str::trim)
                        .filter(|node| !node.is_empty())
                        .map(String::from)
                });
                match node {
                    Some(node) => self.github.minimize(self.repo, &node),
                    None => refused("GitHub's review has no node_id"),
                }
            }
            Err(Error::Gone(_)) => Wrote::Already,
            Err(other) => Wrote::Refused(Why(other.to_string())),
        }
    }

    pub(super) fn compare(&self, from: &CommitSha, to: &CommitSha) -> Result<String, Error> {
        #[derive(Deserialize)]
        struct CompareStatus {
            status: String,
        }
        let path = format!("repos/{}/compare/{from}...{to}?per_page=1", self.repo.repo);
        let out = self.github.read(self.repo, &path)?;
        serde_json::from_str::<CompareStatus>(&out)
            .map(|compared| compared.status)
            .map_err(|why| Error::Garbled {
                what: "GitHub's compare".into(),
                why,
            })
    }

    pub(super) fn state(&self) -> PrState {
        self.view(ViewAnswer::STATE)
            .map_or(PrState::Unknown, |pr| StateAnswer::parse(&pr))
    }

    pub(super) fn threads(&self) -> Result<Vec<Thread>, Error> {
        ThreadAnswer::list(&self.github.graphql(self.repo, THREADS, self.number)?)
    }

    pub(super) fn view(&self, fields: &str) -> Result<Value, Error> {
        self.github.pr_fields(self.repo, self.number, fields)
    }

    pub(super) fn summary(&self) -> Result<Summary, Error> {
        Ok(ViewAnswer::summary(&self.view(ViewAnswer::SUMMARY)?))
    }

    pub(super) fn detail(&self) -> Result<Detail, Error> {
        let view = self.view(&ViewAnswer::detail_fields(self.number))?;
        let checks = self.every_check(&view)?;
        Ok(ViewAnswer::detail(&view, checks))
    }

    fn every_check(&self, view: &Value) -> Result<Vec<Check>, Error> {
        let Some(mut head) = ChecksPage::first(self.number, view)? else {
            return Ok(Vec::new());
        };
        self.github.batch(self.repo).owed_checks(
            self.number,
            &mut head,
            &Deadline::start(LIMIT),
        )?;
        Ok(head.contexts().iter().map(Check::from).collect())
    }

    pub(super) fn diff(&self) -> Result<String, Error> {
        let path = format!("repos/{}/pulls/{}", self.repo.repo, self.number);
        let answer = self
            .github
            .api
            .read_with(
                &self.repo.host,
                &path,
                &[("Accept", "application/vnd.github.v3.diff")],
                LIMIT,
            )
            .map_err(Error::from_failed)?;
        Ok(answer.body)
    }

    pub(super) fn conversation(&self) -> Result<Vec<HostComment>, Error> {
        let path = format!("repos/{}/issues/{}/comments", self.repo.repo, self.number);
        let out = Value::Array(self.pages(&path)?).to_string();
        CommentList::read(&out).map_err(|_| Error::NotJson)
    }

    pub(super) fn line_comments(&self) -> Result<Vec<LineComment>, Error> {
        let path = format!("repos/{}/pulls/{}/comments", self.repo.repo, self.number);
        let out = Value::Array(self.pages(&path)?).to_string();
        LineList::read(&out).map_err(|_| Error::NotJson)
    }

    pub(super) fn files(&self) -> Result<Vec<String>, Error> {
        let path = format!("repos/{}/pulls/{}/files", self.repo.repo, self.number);
        let listed = self.pages(&path)?;
        Ok(listed
            .iter()
            .filter_map(|one| one["filename"].as_str().map(String::from))
            .collect())
    }
}

fn refused(why: &str) -> Wrote {
    Wrote::Refused(Why(why.into()))
}

fn kept_reviewers<'a>(body: &str, logins: &'a [GitLogin]) -> Vec<&'a str> {
    let Ok(parsed) = serde_json::from_str::<Value>(body) else {
        return Vec::new();
    };
    let Some(remaining) = parsed["requested_reviewers"].as_array() else {
        return Vec::new();
    };
    let present: Vec<&str> = remaining
        .iter()
        .filter_map(|one| one["login"].as_str())
        .collect();
    logins
        .iter()
        .map(GitLogin::as_str)
        .filter(|login| present.iter().any(|one| one.eq_ignore_ascii_case(login)))
        .collect()
}

fn needless(now: &Value, logins: &[GitLogin]) -> bool {
    let asked: Vec<&str> = now["reviewRequests"]["nodes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|one| one["requestedReviewer"]["login"].as_str())
        .collect();
    let all_asked = logins.iter().all(|login| {
        asked
            .iter()
            .any(|one| one.eq_ignore_ascii_case(login.as_str()))
    });
    matches!(
        StateAnswer::parse(now),
        PrState::Merged { .. } | PrState::Closed
    ) || all_asked
}

const COMMENTS: &str = "query($owner: String!, $name: String!, $number: Int!) { repository(owner: $owner, name: $name) { pullRequest(number: $number) { comments(last: 100) { nodes { id createdAt body isMinimized author { login } } } } } }";

const READY: &str = "mutation($id: ID!) { markPullRequestReadyForReview(input: {pullRequestId: $id}) { pullRequest { isDraft } } }";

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
