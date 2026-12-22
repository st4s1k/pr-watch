use crate::githost::{HeadRef, Page};
use serde::de::Error as _;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

#[derive(Default)]
enum MaybeName {
    #[default]
    Absent,
    Present(Option<String>),
}

fn present<'de, D: Deserializer<'de>>(given: D) -> Result<MaybeName, D::Error> {
    Option::<String>::deserialize(given).map(MaybeName::Present)
}

#[derive(Deserialize)]
struct AuthorAnswer {
    login: String,
    #[serde(rename = "__typename")]
    kind: String,
    #[serde(default, deserialize_with = "present")]
    name: MaybeName,
}

#[derive(Debug)]
pub struct Author {
    pub login: String,
    pub kind: String,
    pub name: Option<String>,
}

impl<'de> Deserialize<'de> for Author {
    fn deserialize<D: Deserializer<'de>>(given: D) -> Result<Author, D::Error> {
        let answer = AuthorAnswer::deserialize(given)?;
        let name = match answer.name {
            MaybeName::Present(name) => name,
            MaybeName::Absent if answer.kind == "User" => {
                return Err(D::Error::custom(format!(
                    "the user {} has no name key",
                    answer.login
                )));
            }
            MaybeName::Absent => None,
        };
        Ok(Author {
            login: answer.login,
            kind: answer.kind,
            name,
        })
    }
}

#[derive(Debug, Deserialize)]
pub struct Login {
    pub login: String,
}

#[derive(Debug, Deserialize)]
pub struct Commit {
    pub oid: String,
}

#[derive(Debug, Deserialize)]
pub struct Branch {
    pub name: String,
    #[serde(default)]
    pub target: Option<Commit>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "__typename")]
pub enum Reviewer {
    User {
        login: String,
    },
    Team {
        slug: String,
    },
    #[serde(other)]
    Other,
}

impl Reviewer {
    pub fn person_or_team(&self) -> Option<&str> {
        match self {
            Reviewer::User { login } => {
                (!login.is_empty() && !login.ends_with("[bot]")).then_some(login)
            }
            Reviewer::Team { slug } => (!slug.is_empty()).then_some(slug),
            Reviewer::Other => None,
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    #[serde(deserialize_with = "Option::deserialize")]
    pub requested_reviewer: Option<Reviewer>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "__typename", rename_all_fields = "camelCase")]
pub enum TimelineEvent {
    ReviewRequestedEvent {
        created_at: String,
        #[serde(deserialize_with = "Option::deserialize")]
        requested_reviewer: Option<Reviewer>,
    },
    ReviewRequestRemovedEvent {
        created_at: String,
        #[serde(deserialize_with = "Option::deserialize")]
        requested_reviewer: Option<Reviewer>,
    },
}

#[derive(Debug, Deserialize)]
pub struct Timeline {
    pub nodes: Vec<TimelineEvent>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "__typename", rename_all_fields = "camelCase")]
pub enum Context {
    CheckRun {
        name: String,
        #[serde(deserialize_with = "Option::deserialize")]
        details_url: Option<String>,
        #[serde(deserialize_with = "Option::deserialize")]
        started_at: Option<String>,
        #[serde(deserialize_with = "Option::deserialize")]
        completed_at: Option<String>,
        status: String,
        #[serde(deserialize_with = "Option::deserialize")]
        conclusion: Option<String>,
        is_required: bool,
    },
    StatusContext {
        context: String,
        #[serde(deserialize_with = "Option::deserialize")]
        target_url: Option<String>,
        #[serde(deserialize_with = "Option::deserialize")]
        description: Option<String>,
        #[serde(deserialize_with = "Option::deserialize")]
        created_at: Option<String>,
        state: String,
        is_required: bool,
    },
}

fn word(given: Option<&str>) -> &str {
    given.unwrap_or_default()
}

impl Context {
    pub fn name(&self) -> &str {
        match self {
            Context::CheckRun { name, .. } => name,
            Context::StatusContext { context, .. } => context,
        }
    }

    pub fn status(&self) -> &str {
        match self {
            Context::CheckRun { status, .. } => status,
            Context::StatusContext { .. } => "",
        }
    }

    pub fn conclusion(&self) -> &str {
        match self {
            Context::CheckRun { conclusion, .. } => word(conclusion.as_deref()),
            Context::StatusContext { .. } => "",
        }
    }

    pub fn state(&self) -> &str {
        match self {
            Context::CheckRun { .. } => "",
            Context::StatusContext { state, .. } => state,
        }
    }

    pub fn url(&self) -> &str {
        match self {
            Context::CheckRun { details_url, .. } => word(details_url.as_deref()),
            Context::StatusContext { target_url, .. } => word(target_url.as_deref()),
        }
    }

    pub fn started(&self) -> &str {
        match self {
            Context::CheckRun { started_at, .. } => word(started_at.as_deref()),
            Context::StatusContext { .. } => "",
        }
    }

    pub fn at(&self) -> &str {
        match self {
            Context::CheckRun { completed_at, .. } => word(completed_at.as_deref()),
            Context::StatusContext { created_at, .. } => word(created_at.as_deref()),
        }
    }

    pub fn description(&self) -> &str {
        match self {
            Context::CheckRun { .. } => "",
            Context::StatusContext { description, .. } => word(description.as_deref()),
        }
    }

    pub fn required(&self) -> bool {
        match self {
            Context::CheckRun { is_required, .. } | Context::StatusContext { is_required, .. } => {
                *is_required
            }
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Comment {
    pub id: String,
    pub url: String,
    pub created_at: String,
    pub body: String,
    pub is_minimized: bool,
    #[serde(default)]
    pub author_association: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub author: Option<Author>,
}

pub fn sent_at<'a>(sent: Option<&'a str>, created: &'a str) -> &'a str {
    sent.filter(|at| !at.is_empty()).unwrap_or(created)
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewNode {
    pub id: String,
    pub url: String,
    pub state: String,
    pub body: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub submitted_at: Option<String>,
    pub created_at: String,
    #[serde(default)]
    pub author_association: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub author: Option<Author>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub commit: Option<Commit>,
}

impl ReviewNode {
    pub fn sent_at(&self) -> &str {
        sent_at(self.submitted_at.as_deref(), &self.created_at)
    }
}

#[derive(Debug, Deserialize)]
pub struct ReviewOf {
    pub id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Say {
    #[serde(deserialize_with = "Option::deserialize")]
    pub database_id: Option<u64>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub author: Option<Author>,
    #[serde(default)]
    pub author_association: String,
    pub body: String,
    pub url: String,
    pub created_at: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub published_at: Option<String>,
    #[serde(default)]
    pub pull_request_review: Option<ReviewOf>,
}

impl Say {
    pub fn sent_at(&self) -> &str {
        sent_at(self.published_at.as_deref(), &self.created_at)
    }
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ThreadNode {
    pub id: String,
    pub is_resolved: bool,
    pub is_outdated: bool,
    pub path: String,
    #[serde(deserialize_with = "Option::deserialize")]
    pub line: Option<u64>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub resolved_by: Option<Login>,
    pub comments: Page<Say>,
    pub last: Page<Say>,
}

#[derive(Debug, Deserialize)]
pub struct Talk {
    pub comments: Page<Comment>,
    pub reviews: Page<ReviewNode>,
}

impl Talk {
    pub fn read(node: &Value) -> Result<Talk, serde_json::Error> {
        let talk = Talk::deserialize(node)?;
        talk.check()?;
        Ok(talk)
    }

    fn check(&self) -> Result<(), serde_json::Error> {
        self.comments.check(100)?;
        self.reviews.check(100)
    }
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageInfo {
    pub has_next_page: bool,
    #[serde(deserialize_with = "Option::deserialize")]
    pub end_cursor: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Contexts {
    pub total_count: u64,
    pub nodes: Vec<Context>,
    #[serde(default)]
    pub page_info: PageInfo,
}

impl Contexts {
    pub fn next(&self) -> Option<&str> {
        let info = &self.page_info;
        info.end_cursor.as_deref().filter(|_| info.has_next_page)
    }

    fn check(&self) -> Result<(), serde_json::Error> {
        let held = self.nodes.len() as u64;
        let owed = held < self.total_count && self.next().is_some();
        if held != self.total_count && !owed {
            return Err(serde_json::Error::custom(format!(
                "{held} of {} checks",
                self.total_count
            )));
        }
        Ok(())
    }

    fn add(&mut self, page: Contexts) -> Result<(), serde_json::Error> {
        self.nodes.extend(page.nodes);
        self.total_count = page.total_count;
        self.page_info = page.page_info;
        self.check()
    }
}

#[derive(Debug, Deserialize)]
pub struct Rollup {
    pub contexts: Contexts,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Checked {
    #[serde(default)]
    pub oid: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub status_check_rollup: Option<Rollup>,
}

impl Checked {
    pub fn check(&self) -> Result<(), serde_json::Error> {
        self.status_check_rollup
            .as_ref()
            .map_or(Ok(()), |rollup| rollup.contexts.check())
    }

    pub fn contexts(&self) -> &[Context] {
        self.status_check_rollup
            .as_ref()
            .map_or(&[], |rollup| rollup.contexts.nodes.as_slice())
    }

    pub fn checks_owed(&self) -> Option<&str> {
        self.status_check_rollup.as_ref()?.contexts.next()
    }

    pub fn add_checks(&mut self, page: Checked) -> Result<(), serde_json::Error> {
        if page.oid != self.oid {
            return Err(serde_json::Error::custom(format!(
                "the head moved from {} to {} between pages of checks",
                self.oid.as_deref().unwrap_or_default(),
                page.oid.as_deref().unwrap_or_default()
            )));
        }
        match (self.status_check_rollup.as_mut(), page.status_check_rollup) {
            (Some(rollup), Some(more)) => rollup.contexts.add(more.contexts),
            _ => Err(serde_json::Error::custom("a page of checks with no checks")),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct HeadCommit {
    pub commit: Checked,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PullFlags {
    pub is_draft: bool,
    pub is_cross_repository: bool,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemotePr {
    pub number: prw_types::PrNumber,
    pub title: String,
    pub body: String,
    pub created_at: String,
    pub updated_at: String,
    pub head_ref_name: String,
    pub base_ref_name: String,
    pub head_ref_oid: String,
    #[serde(flatten)]
    pub flags: PullFlags,
    pub merged: bool,
    #[serde(deserialize_with = "Option::deserialize")]
    pub merged_at: Option<String>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub merge_commit: Option<Commit>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub merged_by: Option<Login>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub head_ref: Option<HeadRef>,
    pub closed: bool,
    pub mergeable: String,
    pub merge_state_status: String,
    #[serde(default)]
    pub review_decision: Option<String>,
    pub additions: u64,
    pub deletions: u64,
    #[serde(deserialize_with = "Option::deserialize")]
    pub author: Option<Author>,
    #[serde(flatten)]
    pub talk: Talk,
    pub review_requests: Page<Request>,
    pub timeline_items: Timeline,
    pub review_threads: Page<ThreadNode>,
    pub commits: Page<HeadCommit>,
}

impl RemotePr {
    pub fn read(node: &Value) -> Result<RemotePr, serde_json::Error> {
        let pull = RemotePr::deserialize(node)?;
        if pull.head_ref_oid.is_empty() {
            return Err(serde_json::Error::custom("no head"));
        }
        if let Some(head) = &pull.head_ref {
            head.check()?;
        }
        pull.talk.check()?;
        pull.review_requests.check(20)?;
        pull.review_threads.check(100)?;
        for thread in &pull.review_threads.nodes {
            thread.comments.check(1)?;
            thread.last.check(3)?;
        }
        pull.commits.check(1)?;
        if let Some(head) = pull.head_commit() {
            head.check()?;
        }
        Ok(pull)
    }

    fn head_commit(&self) -> Option<&Checked> {
        self.commits.nodes.first().map(|head| &head.commit)
    }

    pub fn head_commit_mut(&mut self) -> Option<&mut Checked> {
        self.commits.nodes.first_mut().map(|head| &mut head.commit)
    }

    pub fn contexts(&self) -> &[Context] {
        self.head_commit().map_or(&[], Checked::contexts)
    }

    pub fn checks_owed(&self) -> Option<&str> {
        self.head_commit()?.checks_owed()
    }

    pub fn add_checks(&mut self, page: Checked) -> Result<(), serde_json::Error> {
        self.head_commit_mut()
            .ok_or_else(|| serde_json::Error::custom("no head commit"))?
            .add_checks(page)
    }
}

#[cfg(test)]
#[path = "../tests/remotepr.rs"]
mod tests;
