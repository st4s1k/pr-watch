use serde_json::Value;

use super::{adf, Fail};
use prw_types::accountid::AccountId;
use prw_types::ticketkey::TicketKey;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TicketStatus {
    pub name: String,
    pub category: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct IssueType {
    pub name: String,
    pub subtask: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Person {
    pub account_id: Option<AccountId>,
    pub display_name: String,
    pub email: String,
    pub active: bool,
}

impl Person {
    pub fn from_rest(raw: &Value) -> Self {
        Self {
            account_id: raw["accountId"].as_str().and_then(|s| s.parse().ok()),
            display_name: raw["displayName"].as_str().unwrap_or("").to_string(),
            email: raw["emailAddress"].as_str().unwrap_or("").to_string(),
            active: raw["active"] != false,
        }
    }

    pub fn label(&self) -> &str {
        if !self.display_name.is_empty() {
            &self.display_name
        } else if !self.email.is_empty() {
            &self.email
        } else {
            "token works"
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TicketParent {
    pub key: TicketKey,
    pub summary: String,
}

impl TicketParent {
    pub fn from_rest(raw: &Value) -> Option<Self> {
        Some(Self {
            key: raw["key"].as_str()?.parse().ok()?,
            summary: raw["fields"]["summary"].as_str().unwrap_or("").to_string(),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Sprint {
    pub id: Option<i64>,
    pub name: String,
    pub state: String,
    pub start_date: Option<String>,
    pub end_date: Option<String>,
    pub complete_date: Option<String>,
}

impl Sprint {
    pub fn from_rest(raw: &Value) -> Self {
        let opt = |key: &str| raw[key].as_str().map(String::from);
        Self {
            id: raw["id"].as_i64(),
            name: raw["name"].as_str().unwrap_or("").to_string(),
            state: raw["state"].as_str().unwrap_or("").to_string(),
            start_date: opt("startDate"),
            end_date: opt("endDate"),
            complete_date: opt("completeDate"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Comment {
    pub id: String,
    pub parent_id: Option<String>,
    pub author: Person,
    pub created: String,
    pub updated: Option<String>,
    pub body: Value,
}

impl Comment {
    pub fn from_rest(raw: &Value) -> Self {
        let parent_id = match &raw["parentId"] {
            Value::String(id) if !id.is_empty() => Some(id.clone()),
            Value::Number(id) => Some(id.to_string()),
            _ => None,
        };
        Self {
            id: raw["id"].as_str().unwrap_or("").to_string(),
            parent_id,
            author: Person::from_rest(&raw["author"]),
            created: raw["created"].as_str().unwrap_or("").to_string(),
            updated: raw["updated"].as_str().map(String::from),
            body: raw["body"].clone(),
        }
    }

    pub fn text(&self) -> String {
        adf::plain(&self.body)
    }

    fn body_mentions(node: &Value, account: &AccountId) -> bool {
        (node["type"] == "mention" && node["attrs"]["id"] == account.as_str())
            || node["content"]
                .as_array()
                .is_some_and(|parts| parts.iter().any(|part| Self::body_mentions(part, account)))
    }

    pub fn mentions(&self, account: &AccountId) -> bool {
        Self::body_mentions(&self.body, account)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkSide {
    Inward,
    Outward,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TicketLink {
    pub link_type: String,
    pub side: LinkSide,
    pub relation: String,
    pub key: TicketKey,
    pub status: String,
    pub status_category: String,
}

impl TicketLink {
    pub fn from_rest(link: &Value) -> Option<Self> {
        let (side, kind, other) = if link["inwardIssue"].is_object() {
            (LinkSide::Inward, "inward", &link["inwardIssue"])
        } else {
            (LinkSide::Outward, "outward", &link["outwardIssue"])
        };
        let key: TicketKey = other["key"].as_str()?.parse().ok()?;
        let status = &other["fields"]["status"];
        let text = |value: &Value| value.as_str().unwrap_or("").to_string();
        Some(Self {
            link_type: text(&link["type"]["name"]),
            side,
            relation: text(&link["type"][kind]),
            key,
            status: text(&status["name"]),
            status_category: text(&status["statusCategory"]["key"]),
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubtaskRef {
    pub key: TicketKey,
    pub summary: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Attachment {
    pub id: String,
    pub filename: String,
    pub size: u64,
    pub author: String,
    pub created: String,
}

impl Attachment {
    pub fn is_safe_id(id: &str) -> bool {
        !id.is_empty()
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ticket {
    pub key: TicketKey,
    pub summary: String,
    pub status: TicketStatus,
    pub issue_type: IssueType,
    pub project: String,
    pub priority: String,
    pub assignee: Option<Person>,
    pub parent: Option<TicketParent>,
    pub labels: Vec<String>,
    pub components: Option<Vec<String>>,
    pub sprints: Option<Vec<Sprint>>,
    pub points: Option<f64>,
    pub flagged: bool,
    pub description: Value,
    pub created: String,
    pub updated: String,
    pub comments: Vec<Comment>,
    pub comment_total: Option<i64>,
    pub links: Vec<TicketLink>,
    pub subtasks: Vec<SubtaskRef>,
    pub attachments: Vec<Attachment>,
    pub raw_fields: Value,
}

impl Ticket {
    pub fn stub(key: TicketKey) -> Self {
        Self {
            key,
            summary: String::new(),
            status: TicketStatus::default(),
            issue_type: IssueType::default(),
            project: String::new(),
            priority: String::new(),
            assignee: None,
            parent: None,
            labels: Vec::new(),
            components: None,
            sprints: None,
            points: None,
            flagged: false,
            description: Value::Null,
            created: String::new(),
            updated: String::new(),
            comments: Vec::new(),
            comment_total: None,
            links: Vec::new(),
            subtasks: Vec::new(),
            attachments: Vec::new(),
            raw_fields: Value::Null,
        }
    }

    pub fn from_rest(
        raw: Value,
        sprint_field: Option<&str>,
        points_fields: &[String],
        keep_raw: bool,
    ) -> Result<Self, Fail> {
        Self::parse_rest(raw, None, sprint_field, points_fields, &[], keep_raw)
    }

    pub fn from_rest_with_flagged(
        raw: Value,
        sprint_field: Option<&str>,
        points_fields: &[String],
        flagged_fields: &[String],
        keep_raw: bool,
    ) -> Result<Self, Fail> {
        Self::parse_rest(
            raw,
            None,
            sprint_field,
            points_fields,
            flagged_fields,
            keep_raw,
        )
    }

    pub fn from_rest_for(
        key: &TicketKey,
        raw: Value,
        sprint_field: Option<&str>,
        points_fields: &[String],
        keep_raw: bool,
    ) -> Result<Self, Fail> {
        Self::parse_rest(raw, Some(key), sprint_field, points_fields, &[], keep_raw)
    }

    fn parse_rest(
        mut raw: Value,
        known_key: Option<&TicketKey>,
        sprint_field: Option<&str>,
        points_fields: &[String],
        flagged_fields: &[String],
        keep_raw: bool,
    ) -> Result<Self, Fail> {
        let key = Self::parse_key(&raw, known_key)?;
        let fields = &mut raw["fields"];
        let raw_fields = if keep_raw {
            fields.clone()
        } else {
            Value::Null
        };
        let description = fields
            .get_mut("description")
            .map_or(Value::Null, Value::take);
        let fields = &*fields;
        let sprints = Self::parse_sprints(fields, sprint_field);
        let points = points_fields
            .iter()
            .find_map(|id| fields[id.as_str()].as_f64());
        let flagged = flagged_fields
            .iter()
            .any(|id| Self::is_flagged_value(&fields[id.as_str()]));
        let components = fields["components"].as_array().map(|list| {
            list.iter()
                .filter_map(|one| one["name"].as_str().map(String::from))
                .collect()
        });
        let labels = fields["labels"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|one| one.as_str().map(String::from))
            .collect();
        let comments = fields["comment"]["comments"]
            .as_array()
            .into_iter()
            .flatten()
            .map(Comment::from_rest)
            .collect();
        let links = fields["issuelinks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(TicketLink::from_rest)
            .collect();
        let subtasks = Self::parse_subtasks(fields);
        let attachments = Self::parse_attachments(fields);
        Ok(Self {
            key,
            summary: fields["summary"].as_str().unwrap_or("").to_string(),
            status: TicketStatus {
                name: fields["status"]["name"].as_str().unwrap_or("").to_string(),
                category: fields["status"]["statusCategory"]["key"]
                    .as_str()
                    .unwrap_or("")
                    .to_string(),
            },
            issue_type: IssueType {
                name: fields["issuetype"]["name"]
                    .as_str()
                    .unwrap_or("")
                    .to_string(),
                subtask: fields["issuetype"]["subtask"].as_bool().unwrap_or(false),
            },
            project: fields["project"]["key"].as_str().unwrap_or("").to_string(),
            priority: fields["priority"]["name"]
                .as_str()
                .unwrap_or("")
                .to_string(),
            assignee: fields["assignee"]
                .is_object()
                .then(|| Person::from_rest(&fields["assignee"])),
            parent: TicketParent::from_rest(&fields["parent"]),
            labels,
            components,
            sprints,
            points,
            flagged,
            description,
            created: fields["created"].as_str().unwrap_or("").to_string(),
            updated: fields["updated"].as_str().unwrap_or("").to_string(),
            comments,
            comment_total: fields["comment"]["total"].as_i64(),
            links,
            subtasks,
            attachments,
            raw_fields,
        })
    }

    pub fn description_text(&self) -> String {
        adf::plain(&self.description)
    }

    fn parse_key(raw: &Value, known_key: Option<&TicketKey>) -> Result<TicketKey, Fail> {
        match raw["key"].as_str().filter(|raw_key| !raw_key.is_empty()) {
            Some(raw_key) => raw_key.parse().map_err(|_| Fail::Failed {
                status: None,
                line: format!("Jira answered with invalid ticket key: {raw_key}"),
            }),
            None => known_key.cloned().ok_or_else(|| Fail::Failed {
                status: None,
                line: "Jira answered with no ticket key".into(),
            }),
        }
    }

    fn parse_sprints(fields: &Value, sprint_field: Option<&str>) -> Option<Vec<Sprint>> {
        sprint_field.map(|id| {
            fields[id]
                .as_array()
                .into_iter()
                .flatten()
                .map(Sprint::from_rest)
                .collect()
        })
    }

    fn is_flagged_value(value: &Value) -> bool {
        match value {
            Value::Null => false,
            Value::Bool(flag) => *flag,
            Value::Number(_) => true,
            Value::String(text) => !text.trim().is_empty(),
            Value::Array(items) => !items.is_empty(),
            Value::Object(map) => !map.is_empty(),
        }
    }

    fn parse_subtasks(fields: &Value) -> Vec<SubtaskRef> {
        fields["subtasks"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|sub| {
                Some(SubtaskRef {
                    key: sub["key"].as_str()?.parse().ok()?,
                    summary: sub["fields"]["summary"].as_str().unwrap_or("").to_string(),
                })
            })
            .collect()
    }

    fn parse_attachments(fields: &Value) -> Vec<Attachment> {
        fields["attachment"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|file| Attachment {
                id: file["id"].as_str().unwrap_or("").to_string(),
                filename: file["filename"].as_str().unwrap_or("file").to_string(),
                size: file["size"].as_u64().unwrap_or(0),
                author: file["author"]["displayName"]
                    .as_str()
                    .unwrap_or("")
                    .to_string(),
                created: file["created"].as_str().unwrap_or("").to_string(),
            })
            .collect()
    }
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct TicketList {
    pub tickets: Vec<Ticket>,
    pub has_sprints: bool,
}
