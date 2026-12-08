use prw_core::github::Page;
use serde::de::Error as _;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

pub const AUTHOR: &str = "author { login __typename ... on User { name } }";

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
    #[serde(deserialize_with = "Option::deserialize")]
    pub author: Option<Author>,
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
    #[serde(deserialize_with = "Option::deserialize")]
    pub author: Option<Author>,
    #[serde(deserialize_with = "Option::deserialize")]
    pub commit: Option<Commit>,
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
    pub body: String,
    pub url: String,
    pub created_at: String,
    #[serde(default)]
    pub pull_request_review: Option<ReviewOf>,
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

#[derive(Deserialize)]
struct Answer {
    data: Data,
}

#[derive(Deserialize)]
struct Data {
    repository: Batch,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Batch {
    #[serde(deserialize_with = "Option::deserialize")]
    default_branch_ref: Option<Branch>,
    #[serde(flatten)]
    pulls: serde_json::Map<String, Value>,
}

impl Batch {
    pub fn read(answer: &str) -> Result<Batch, serde_json::Error> {
        serde_json::from_str::<Answer>(answer).map(|answer| answer.data.repository)
    }

    pub fn main(&self) -> &str {
        self.default_branch_ref
            .as_ref()
            .map_or("", |branch| &branch.name)
    }

    pub fn node(&self, number: prw_types::PrNumber) -> Option<&Value> {
        self.pulls.get(&format!("pr{number}"))
    }
}

#[derive(Debug, Deserialize)]
pub struct Rollup {
    pub contexts: Page<Context>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Checked {
    #[serde(deserialize_with = "Option::deserialize")]
    pub status_check_rollup: Option<Rollup>,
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
pub struct Pull {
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
    pub head_ref: Option<Branch>,
    pub closed: bool,
    pub mergeable: String,
    pub merge_state_status: String,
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

impl Pull {
    pub fn read(node: &Value) -> Result<Pull, serde_json::Error> {
        let pull = Pull::deserialize(node)?;
        if pull.head_ref_oid.is_empty() {
            return Err(serde_json::Error::custom("no head"));
        }
        pull.talk.check()?;
        pull.review_requests.check(20)?;
        pull.review_threads.check(100)?;
        for thread in &pull.review_threads.nodes {
            thread.comments.check(1)?;
            thread.last.check(3)?;
        }
        pull.commits.check(1)?;
        if let Some(rollup) = pull.rollup() {
            rollup.contexts.check(100)?;
        }
        Ok(pull)
    }

    fn rollup(&self) -> Option<&Rollup> {
        let head = self.commits.nodes.first()?;
        head.commit.status_check_rollup.as_ref()
    }

    pub fn contexts(&self) -> &[Context] {
        self.rollup()
            .map_or(&[], |rollup| rollup.contexts.nodes.as_slice())
    }
}
