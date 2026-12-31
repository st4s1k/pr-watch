use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use serde_json::{json, Value};

use super::{Jira, Login, LOGIN_HINT};
use crate::httpbody::HttpBody;
use crate::httppool::HttpPool;
#[cfg(test)]
use crate::httppool::Stamp;
use crate::keychain::Keychain;
use prw_core::jira::confluence::{parse_page_json, ConfluencePage};
use prw_core::jira::metadata::{
    BoardLogin, FieldSpec, HistoryEntry, IssueTypeSpec, JiraCredential, LinkTypeSpec, StatusSpec,
    Transition,
};
use prw_core::jira::ticket::{Attachment, Comment, Person, Sprint, Ticket, TicketList};
use prw_core::jira::{Fail, WorklogEntry, Wrote};
use prw_core::ticketboard::richtext::RichText;
use prw_core::ticketboard::ticketfields::TicketFields;
use prw_core::ticketboard::{BatchItem, TicketBoard, TicketScope};
use prw_core::tokens::TokenPlace;
use prw_types::outward::Outward;
use prw_types::statedir::StateDir;
use prw_types::ticketkey::TicketKey;

const BASE_FIELDS: [&str; 9] = [
    "summary",
    "status",
    "issuetype",
    "priority",
    "parent",
    "issuelinks",
    "components",
    "assignee",
    "updated",
];
const PRINT_FIELDS: [&str; 5] = ["summary", "description", "comment", "parent", "issuetype"];
const CHUNK: usize = 100;
const PAGES: usize = 50;
const MAX_PAGE_ITEMS: usize = PAGES * 100;

enum Mode {
    State(StateDir),
    Direct { site: String, login: Login },
}

#[derive(Clone, Default)]
struct FieldIds {
    sprint: Option<String>,
    points: Vec<String>,
    flagged: Vec<String>,
}

pub struct RestBoard {
    mode: Mode,
    http: Arc<HttpPool>,
    local: Arc<HttpPool>,
    fields: Mutex<Option<(String, FieldIds)>>,
}

impl RestBoard {
    pub fn new(state_dir: &StateDir) -> Self {
        Self {
            mode: Mode::State(state_dir.clone()),
            http: Jira::pool(),
            local: Jira::loopback_pool(),
            fields: Mutex::new(None),
        }
    }

    pub fn with(site: &str, email: &str, token: &str) -> Self {
        Self {
            mode: Mode::Direct {
                site: site.trim().trim_end_matches('/').to_string(),
                login: Login {
                    email: email.to_string(),
                    token: token.to_string(),
                },
            },
            http: Jira::pool(),
            local: Jira::loopback_pool(),
            fields: Mutex::new(None),
        }
    }

    #[cfg(test)]
    pub(crate) fn client_started(&self) -> bool {
        self.http.is_started() || self.local.is_started()
    }

    #[cfg(test)]
    pub(crate) fn with_clock(mut self, clock: impl Fn() -> Stamp + Send + Sync + 'static) -> Self {
        let clock = Arc::new(clock);
        let https_clock = Arc::clone(&clock);
        self.http =
            Arc::new(HttpPool::new(|| Jira::client(true)).with_clock(move || https_clock()));
        self.local = Arc::new(HttpPool::new(|| Jira::client(false)).with_clock(move || clock()));
        self
    }

    fn pool_for(&self, site: &str) -> Arc<HttpPool> {
        if HttpBody::is_loopback_http(site) {
            Arc::clone(&self.local)
        } else {
            Arc::clone(&self.http)
        }
    }

    fn credentials(&self) -> Result<(String, Login), Fail> {
        match &self.mode {
            Mode::State(state_dir) => Jira::credentials(state_dir),
            Mode::Direct { site, login } => Ok((Jira::check_site(site)?, login.clone())),
        }
    }

    fn saved_login(&self) -> Result<Option<Login>, Fail> {
        match &self.mode {
            Mode::State(state_dir) => Ok(Jira::saved(state_dir)?.map(|kept| Login {
                email: kept.login.email,
                token: kept.login.token,
            })),
            Mode::Direct { login, .. } => Ok(Some(login.clone())),
        }
    }

    fn jira(&self) -> Result<Jira, Fail> {
        let (site, login) = self.credentials()?;
        Jira::with_pool(&site, login, self.pool_for(&site))
    }

    fn field_ids(&self, jira: &Jira) -> Result<FieldIds, Fail> {
        let site = jira.site().to_string();
        if let Some((cached_site, ids)) = self
            .fields
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
        {
            if *cached_site == site {
                return Ok(ids.clone());
            }
        }
        let listed = jira.get("/rest/api/3/field")?;
        let entries = listed.as_array().ok_or_else(|| Fail::Failed {
            status: None,
            line: "Jira's field list answered with no list of fields".into(),
        })?;
        let named = |wanted: &[&str]| -> Vec<String> {
            entries
                .iter()
                .filter(|field| wanted.contains(&field["name"].as_str().unwrap_or("")))
                .filter_map(|field| field["id"].as_str().map(String::from))
                .collect()
        };
        let ids = FieldIds {
            sprint: named(&["Sprint"]).into_iter().next(),
            points: named(&["Story Points", "Story point estimate"]),
            flagged: named(&["Flagged"]),
        };
        *self
            .fields
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = Some((site, ids.clone()));
        Ok(ids)
    }

    fn search_pages(jira: &Jira, jql: &str, fields: &[&str]) -> Result<Vec<Value>, Fail> {
        let (mut found, mut token) = (Vec::new(), None::<String>);
        let mut seen: HashSet<String> = HashSet::new();
        for number in 1..=PAGES {
            let mut body = json!({"jql": jql, "fields": fields, "maxResults": 100});
            if let Some(token) = &token {
                body["nextPageToken"] = json!(token);
            }
            let mut page = jira.search(&body, number)?;
            let next_token = page["nextPageToken"].as_str().map(String::from);
            let is_last = page["isLast"].as_bool().unwrap_or(false);
            let Value::Array(listed) = page.get_mut("issues").map_or(Value::Null, Value::take)
            else {
                return Err(Fail::Failed {
                    status: None,
                    line: "Jira's search answered with no list of issues".into(),
                });
            };
            found.extend(listed.into_iter().filter(|issue| {
                issue["key"]
                    .as_str()
                    .is_none_or(|key| seen.insert(key.to_string()))
            }));
            token = next_token;
            if is_last || token.is_none() {
                return Ok(found);
            }
        }
        Err(Fail::Failed {
            status: None,
            line: format!("Jira's search did not finish in {PAGES} pages"),
        })
    }

    fn issues(jira: &Jira, jql: &str, ids: &FieldIds) -> Result<Vec<Ticket>, Fail> {
        let mut fields: Vec<&str> = BASE_FIELDS.to_vec();
        fields.extend(ids.sprint.as_deref());
        fields.extend(ids.points.iter().map(String::as_str));
        fields.extend(ids.flagged.iter().map(String::as_str));
        Self::search_pages(jira, jql, &fields)?
            .into_iter()
            .map(|raw| {
                Ticket::from_rest_with_flagged(
                    raw,
                    ids.sprint.as_deref(),
                    &ids.points,
                    &ids.flagged,
                    false,
                )
            })
            .collect()
    }

    fn parse_page_issues(page: &mut Value) -> Result<Vec<Ticket>, Fail> {
        let Value::Array(listed) = page.get_mut("issues").map_or(Value::Null, Value::take) else {
            return Ok(Vec::new());
        };
        listed
            .into_iter()
            .map(|raw| Ticket::from_rest(raw, None, &[], false))
            .collect()
    }

    pub(crate) fn testing_jql(statuses: &[String]) -> String {
        const MINE: &str = "assignee = currentUser()";
        if statuses.is_empty() {
            return format!("{MINE} ORDER BY Rank ASC");
        }
        let list: Vec<String> = statuses.iter().map(|one| Self::quoted(one)).collect();
        format!(
            "{MINE} OR (assignee was currentUser() AND status in ({})) ORDER BY Rank ASC",
            list.join(", ")
        )
    }

    fn quoted(name: &str) -> String {
        format!("\"{}\"", name.replace('\\', "\\\\").replace('"', "\\\""))
    }

    fn check_outward(value: &Value) -> Result<(), Fail> {
        Outward::check_json(value).map_err(|why| Fail::Failed {
            status: Some(422),
            line: why.to_string(),
        })
    }

    fn clean_words(words: &str) -> String {
        words.replace(['"', '\\'], " ")
    }

    fn with_needs(jira: &Jira, path: &str, id: &str, fail: Fail) -> Fail {
        let Fail::Failed {
            status: Some(400),
            line,
        } = &fail
        else {
            return fail;
        };
        let said = jira.get(&format!(
            "{path}?transitionId={id}&expand=transitions.fields"
        ));
        let names: Vec<&str> = said
            .iter()
            .flat_map(|said| said["transitions"].as_array().into_iter().flatten())
            .filter(|one| one["id"] == id)
            .filter_map(|one| one["fields"].as_object())
            .flat_map(|fields| fields.values())
            .filter(|field| field["required"] == true)
            .filter_map(|field| field["name"].as_str())
            .collect();
        if names.is_empty() {
            return fail;
        }
        Fail::Failed {
            status: Some(400),
            line: format!("{line}; the move needs: {}", names.join(", ")),
        }
    }

    fn batch_answer(
        &self,
        chunk: &[TicketKey],
        scope: TicketScope,
        sprint_field: Option<&str>,
        answer: Result<Vec<Value>, Fail>,
    ) -> Vec<BatchItem<Ticket>> {
        match answer {
            Ok(issues) => {
                let mut by_key: HashMap<TicketKey, Result<Ticket, Fail>> = HashMap::new();
                for raw in issues {
                    let raw_key = raw["key"]
                        .as_str()
                        .and_then(|one| one.parse::<TicketKey>().ok());
                    match Ticket::from_rest(raw, sprint_field, &[], false) {
                        Ok(ticket) => {
                            by_key.insert(ticket.key.clone(), Ok(ticket));
                        }
                        Err(fail) => {
                            if let Some(key) = raw_key {
                                by_key.insert(key, Err(fail));
                            }
                        }
                    }
                }
                chunk
                    .iter()
                    .map(|key| BatchItem {
                        key: key.clone(),
                        result: by_key.get(key).cloned().transpose(),
                    })
                    .collect()
            }
            Err(fail) if fail.status() == Some(400) && chunk.len() > 1 => {
                BatchItem::read_many(self, chunk, scope)
            }
            Err(fail) => BatchItem::all_failed(chunk, &fail),
        }
    }

    fn key_list_jql(chunk: &[TicketKey]) -> String {
        let joined: Vec<&str> = chunk.iter().map(TicketKey::as_str).collect();
        format!("key in ({})", joined.join(", "))
    }

    fn print_batch(&self, jira: &Jira, chunk: &[TicketKey]) -> Vec<BatchItem<Ticket>> {
        self.batch_answer(
            chunk,
            TicketScope::Print,
            None,
            Self::search_pages(jira, &Self::key_list_jql(chunk), &PRINT_FIELDS),
        )
    }

    fn changes_batch(&self, jira: &Jira, chunk: &[TicketKey]) -> Vec<BatchItem<Ticket>> {
        self.batch_answer(
            chunk,
            TicketScope::Changes,
            None,
            Self::search_pages(
                jira,
                &Self::key_list_jql(chunk),
                &["updated", "summary", "status"],
            ),
        )
    }

    fn sprints_batch(
        &self,
        jira: &Jira,
        ids: &FieldIds,
        chunk: &[TicketKey],
    ) -> Vec<BatchItem<Ticket>> {
        let mut fields = vec!["parent", "issuetype"];
        fields.extend(ids.sprint.as_deref());
        self.batch_answer(
            chunk,
            TicketScope::Sprints,
            ids.sprint.as_deref(),
            Self::search_pages(jira, &Self::key_list_jql(chunk), &fields),
        )
    }
}

impl TicketBoard for RestBoard {
    fn site(&self) -> String {
        match &self.mode {
            Mode::State(state_dir) => Jira::site_of(state_dir),
            Mode::Direct { site, .. } => site.clone(),
        }
    }

    fn check_login(&self) -> Result<(), Fail> {
        self.credentials().map(|_| ())
    }

    fn login_info(&self) -> BoardLogin {
        let site = self.site();
        match &self.mode {
            Mode::State(state_dir) => {
                let kept = Jira::saved(state_dir).ok().flatten();
                BoardLogin {
                    site,
                    email: kept
                        .as_ref()
                        .map(|l| l.login.email.clone())
                        .unwrap_or_default(),
                    has_token: kept.is_some(),
                    place: kept.map_or(TokenPlace::None, |l| l.place),
                }
            }
            Mode::Direct { login, .. } => BoardLogin {
                site,
                email: login.email.clone(),
                has_token: !login.token.is_empty(),
                place: TokenPlace::None,
            },
        }
    }

    fn test_login(&self, site: &str, email: &str, token: &str) -> Result<Person, Fail> {
        let mut login = Login {
            email: email.trim().to_string(),
            token: token.trim().to_string(),
        };
        if login.email.is_empty() || login.token.is_empty() {
            if let Some(kept) = self.saved_login()? {
                if login.email.is_empty() {
                    login.email = kept.email;
                }
                if login.token.is_empty() {
                    login.token = kept.token;
                }
            }
        }
        if login.email.is_empty() || login.token.is_empty() {
            return Err(Fail::NoLogin(
                "Write your work email and paste the token first.".into(),
            ));
        }
        let jira = Jira::with_pool(site, login, self.pool_for(site))?;
        let body = jira.get("/rest/api/3/myself")?;
        Ok(Person::from_rest(&body))
    }

    fn save_login(&self, email: &str, token: &str) -> Result<TokenPlace, Fail> {
        let typed_token = token.trim();
        let token = if typed_token.is_empty() {
            self.saved_login()?.map(|one| one.token).unwrap_or_default()
        } else {
            typed_token.to_string()
        };
        if token.is_empty() {
            return Err(Fail::NoLogin("Paste the token: none is saved yet.".into()));
        }
        match &self.mode {
            Mode::State(state_dir) => Keychain::in_dir(state_dir)
                .put_jira(email.trim(), &token)
                .map_err(|why| Fail::Failed {
                    status: None,
                    line: why.to_string(),
                }),
            Mode::Direct { .. } => Ok(TokenPlace::None),
        }
    }

    fn credential(&self) -> Result<JiraCredential, Fail> {
        let site = self.site();
        let login = self
            .saved_login()?
            .ok_or_else(|| Fail::NoLogin(format!("no Jira login saved: {LOGIN_HINT}")))?;
        Ok(JiraCredential {
            site,
            email: login.email,
            token: login.token,
        })
    }

    fn me(&self) -> Result<Person, Fail> {
        let raw = self.jira()?.get("/rest/api/3/myself")?;
        Ok(Person::from_rest(&raw))
    }

    fn read_ticket(&self, key: &TicketKey, scope: TicketScope) -> Result<Ticket, Fail> {
        let jira = self.jira()?;
        let (path, sprint_field, keep_raw) = match scope {
            TicketScope::Full => (format!("/rest/api/3/issue/{key}"), None, true),
            TicketScope::Status => (format!("/rest/api/3/issue/{key}?fields=status"), None, false),
            TicketScope::MoveState => (
                format!("/rest/api/3/issue/{key}?fields=status,issuetype,project"),
                None,
                false,
            ),
            TicketScope::Parent => (format!("/rest/api/3/issue/{key}?fields=parent"), None, false),
            TicketScope::Assignee => {
                (format!("/rest/api/3/issue/{key}?fields=assignee"), None, false)
            }
            TicketScope::Description => (
                format!("/rest/api/3/issue/{key}?fields=description"),
                None,
                false,
            ),
            TicketScope::Attachments => (
                format!("/rest/api/3/issue/{key}?fields=attachment"),
                None,
                false,
            ),
            TicketScope::Facts => (
                format!("/rest/api/3/issue/{key}?fields=summary,status,description,subtasks,issuelinks"),
                None,
                false,
            ),
            TicketScope::Details => (
                format!(
                    "/rest/api/3/issue/{key}?fields=summary,status,description,subtasks,issuelinks,comment"
                ),
                None,
                false,
            ),
            TicketScope::Text => (
                format!("/rest/api/3/issue/{key}?fields=summary,description,comment,status"),
                None,
                false,
            ),
            TicketScope::Check => {
                let ids = self.field_ids(&jira)?;
                let path = match &ids.sprint {
                    Some(field) => {
                        format!("/rest/api/3/issue/{key}?fields=assignee,status,{field}")
                    }
                    None => format!("/rest/api/3/issue/{key}?fields=assignee,status"),
                };
                let raw = jira.get(&path)?;
                return Ticket::from_rest_for(key, raw, ids.sprint.as_deref(), &[], false);
            }
            TicketScope::Print => (
                format!(
                    "/rest/api/3/issue/{key}?fields=summary,description,comment,parent,issuetype"
                ),
                None,
                false,
            ),
            TicketScope::Changes => (
                format!("/rest/api/3/issue/{key}?fields=updated,summary,status"),
                None,
                false,
            ),
            TicketScope::Sprints => {
                let ids = self.field_ids(&jira)?;
                let path = match &ids.sprint {
                    Some(field) => {
                        format!("/rest/api/3/issue/{key}?fields={field},parent,issuetype")
                    }
                    None => format!("/rest/api/3/issue/{key}?fields=parent,issuetype"),
                };
                let raw = jira.get(&path)?;
                return Ticket::from_rest_for(key, raw, ids.sprint.as_deref(), &[], false);
            }
        };
        let raw = jira.get(&path)?;
        Ticket::from_rest_for(key, raw, sprint_field, &[], keep_raw)
    }

    fn read_tickets(&self, keys: &[TicketKey], scope: TicketScope) -> Vec<BatchItem<Ticket>> {
        if keys.is_empty() {
            return Vec::new();
        }
        match scope {
            TicketScope::Print => {
                let jira = match self.jira() {
                    Ok(jira) => jira,
                    Err(fail) => return BatchItem::all_failed(keys, &fail),
                };
                keys.chunks(CHUNK)
                    .flat_map(|chunk| self.print_batch(&jira, chunk))
                    .collect()
            }
            TicketScope::Changes => {
                let jira = match self.jira() {
                    Ok(jira) => jira,
                    Err(fail) => return BatchItem::all_failed(keys, &fail),
                };
                keys.chunks(CHUNK)
                    .flat_map(|chunk| self.changes_batch(&jira, chunk))
                    .collect()
            }
            TicketScope::Sprints => {
                let jira = match self.jira() {
                    Ok(jira) => jira,
                    Err(fail) => return BatchItem::all_failed(keys, &fail),
                };
                let ids = match self.field_ids(&jira) {
                    Ok(ids) => ids,
                    Err(fail) => return BatchItem::all_failed(keys, &fail),
                };
                keys.chunks(CHUNK)
                    .flat_map(|chunk| self.sprints_batch(&jira, &ids, chunk))
                    .collect()
            }
            TicketScope::Full
            | TicketScope::Status
            | TicketScope::MoveState
            | TicketScope::Parent
            | TicketScope::Assignee
            | TicketScope::Description
            | TicketScope::Attachments
            | TicketScope::Facts
            | TicketScope::Details
            | TicketScope::Text
            | TicketScope::Check => BatchItem::read_many(self, keys, scope),
        }
    }

    fn my_tickets(&self, testing_statuses: &[String]) -> Result<TicketList, Fail> {
        let jira = self.jira()?;
        let ids = self.field_ids(&jira)?;
        let tickets = Self::issues(&jira, &Self::testing_jql(testing_statuses), &ids)?;
        Ok(TicketList {
            tickets,
            has_sprints: ids.sprint.is_some(),
        })
    }

    fn subtasks_of(&self, parent_keys: &[TicketKey]) -> Result<Vec<Ticket>, Fail> {
        if parent_keys.is_empty() {
            return Ok(Vec::new());
        }
        let jira = self.jira()?;
        let ids = self.field_ids(&jira)?;
        let mut all = Vec::new();
        for chunk in parent_keys.chunks(CHUNK) {
            let keys: Vec<&str> = chunk.iter().map(TicketKey::as_str).collect();
            let jql = format!(
                "parent in ({}) AND issuetype in subTaskIssueTypes() ORDER BY Rank ASC",
                keys.join(", ")
            );
            all.extend(Self::issues(&jira, &jql, &ids)?);
        }
        Ok(all)
    }

    fn descriptions(&self, keys: &[TicketKey]) -> Result<HashMap<TicketKey, Value>, Fail> {
        if keys.is_empty() {
            return Ok(HashMap::new());
        }
        let jira = self.jira()?;
        let mut by_key = HashMap::with_capacity(keys.len());
        for chunk in keys.chunks(CHUNK) {
            let issues = Self::search_pages(&jira, &Self::key_list_jql(chunk), &["description"])?;
            for mut raw in issues {
                let Some(key) = raw["key"]
                    .as_str()
                    .and_then(|one| one.parse::<TicketKey>().ok())
                else {
                    continue;
                };
                let description = raw["fields"]
                    .get_mut("description")
                    .map_or(Value::Null, Value::take);
                by_key.insert(key, description);
            }
        }
        Ok(by_key)
    }

    fn search_text(&self, query: &str, max_results: usize) -> Result<Vec<Ticket>, Fail> {
        let jql = format!("text ~ {}", Self::quoted(&Self::quoted(query)));
        let mut found = self.jira()?.search(
            &json!({
                "jql": jql,
                "fields": ["summary", "status"],
                "maxResults": max_results
            }),
            1,
        )?;
        Self::parse_page_issues(&mut found)
    }

    fn board_tickets(
        &self,
        project: Option<String>,
        query: Option<String>,
        max_results: usize,
    ) -> Result<Vec<Ticket>, Fail> {
        let scope = project
            .as_deref()
            .filter(|name| !name.is_empty())
            .map_or(String::new(), |name| {
                format!("project = {} AND ", Self::clean_words(name))
            });
        let jql = match query {
            Some(words) => format!(
                "{scope}text ~ \"{}\" ORDER BY updated DESC",
                Self::clean_words(&words)
            ),
            None => format!("{scope}statusCategory != Done ORDER BY updated DESC"),
        };
        let mut found = self.jira()?.search(
            &json!({
                "jql": jql,
                "fields": ["summary", "status", "assignee"],
                "maxResults": max_results
            }),
            1,
        )?;
        Self::parse_page_issues(&mut found)
    }

    fn recent_created(
        &self,
        project: &str,
        parent: Option<TicketKey>,
        minutes: u64,
    ) -> Result<Vec<Ticket>, Fail> {
        let place = parent.as_ref().map_or_else(
            || format!("project = {project}"),
            |key| format!("parent = {key}"),
        );
        let mut found = self.jira()?.search(
            &json!({
                "jql": format!("{place} AND creator = currentUser() AND created >= -{minutes}m ORDER BY created ASC"),
                "fields": ["summary", "parent", "created"],
                "maxResults": 50
            }),
            1,
        )?;
        Self::parse_page_issues(&mut found)
    }

    fn status_samples(
        &self,
        project: &str,
        issue_type: &str,
        statuses: &[String],
    ) -> Result<Vec<Ticket>, Fail> {
        let quoted: Vec<String> = statuses.iter().map(|name| quote_jql(name)).collect();
        let mut jql = format!(
            "project = {} AND status in ({})",
            quote_jql(project),
            quoted.join(", ")
        );
        if !issue_type.is_empty() {
            jql = format!("{jql} AND issuetype = {}", quote_jql(issue_type));
        }
        let mut page = self.jira()?.search(
            &json!({
                "jql": jql,
                "fields": ["status"],
                "maxResults": 100
            }),
            1,
        )?;
        Self::parse_page_issues(&mut page)
    }

    fn export_xml(&self, key: &TicketKey) -> Result<String, Fail> {
        self.jira()?.text(
            &format!("/si/jira.issueviews:issue-xml/{key}/{key}.xml"),
            "application/xml",
        )
    }

    fn attachment_bytes(&self, id: &str) -> Result<Vec<u8>, Fail> {
        let id = safe_attachment_id(id)?;
        self.jira()?
            .bytes(&format!("/rest/api/3/attachment/content/{id}"))
    }

    fn attachment_thumb(&self, id: &str, width: u32, height: u32) -> Result<Vec<u8>, Fail> {
        let id = safe_attachment_id(id)?;
        self.jira()?.bytes(&format!(
            "/rest/api/3/attachment/thumbnail/{id}?width={width}&height={height}&fallbackToDefault=false"
        ))
    }

    fn comments(&self, key: &TicketKey) -> Result<Vec<Comment>, Fail> {
        let jira = self.jira()?;
        let (mut start, mut found) = (0usize, Vec::new());
        for _ in 0..PAGES {
            let got = jira.get(&format!(
                "/rest/api/3/issue/{key}/comment?startAt={start}&maxResults=100&orderBy=-created"
            ))?;
            let page = got["comments"].as_array().cloned().unwrap_or_default();
            let remaining = MAX_PAGE_ITEMS.saturating_sub(found.len());
            found.extend(page.iter().take(remaining).map(Comment::from_rest));
            start += page.len();
            let more = got["total"]
                .as_u64()
                .map_or(page.len() >= 100, |total| (start as u64) < total);
            if page.is_empty() || !more || found.len() >= MAX_PAGE_ITEMS {
                break;
            }
        }
        Ok(found)
    }

    fn recent_comments(&self, key: &TicketKey, max_results: usize) -> Result<Vec<Comment>, Fail> {
        let got = self.jira()?.get(&format!(
            "/rest/api/3/issue/{key}/comment?orderBy=-created&maxResults={max_results}"
        ))?;
        Ok(got["comments"]
            .as_array()
            .into_iter()
            .flatten()
            .map(Comment::from_rest)
            .collect())
    }

    fn comment_by_id(&self, key: &TicketKey, id: &str) -> Result<Comment, Fail> {
        let raw = self
            .jira()?
            .get(&format!("/rest/api/3/issue/{key}/comment/{id}"))?;
        Ok(Comment::from_rest(&raw))
    }

    fn changelog(&self, key: &TicketKey) -> Result<Vec<HistoryEntry>, Fail> {
        let jira = self.jira()?;
        let (mut start, mut all) = (0usize, Vec::new());
        for _ in 0..PAGES {
            let page = jira.get(&format!(
                "/rest/api/3/issue/{key}/changelog?startAt={start}&maxResults=100"
            ))?;
            let values = page["values"].as_array().cloned().unwrap_or_default();
            let remaining = MAX_PAGE_ITEMS.saturating_sub(all.len());
            all.extend(values.iter().take(remaining).map(HistoryEntry::from_rest));
            if page["isLast"].as_bool().unwrap_or(true)
                || values.is_empty()
                || all.len() >= MAX_PAGE_ITEMS
            {
                break;
            }
            start += values.len();
        }
        Ok(all)
    }

    fn find_people(&self, query: &str) -> Result<Vec<Person>, Fail> {
        let encoded = encode_query(query);
        let found = self
            .jira()?
            .get(&format!("/rest/api/3/user/search?query={encoded}"))?;
        Ok(found
            .as_array()
            .into_iter()
            .flatten()
            .map(Person::from_rest)
            .collect())
    }

    fn transitions(&self, key: &TicketKey) -> Result<Vec<Transition>, Fail> {
        let raw = self
            .jira()?
            .get(&format!("/rest/api/3/issue/{key}/transitions"))?;
        Ok(raw["transitions"]
            .as_array()
            .into_iter()
            .flatten()
            .map(Transition::from_rest)
            .collect())
    }

    fn all_statuses(&self) -> Result<Vec<StatusSpec>, Fail> {
        let listed = self.jira()?.get("/rest/api/3/status")?;
        Ok(listed
            .as_array()
            .into_iter()
            .flatten()
            .map(StatusSpec::from_rest)
            .collect())
    }

    fn project_statuses(&self, project: &str) -> Result<Vec<StatusSpec>, Fail> {
        let listed = self
            .jira()?
            .get(&format!("/rest/api/3/project/{project}/statuses"))?;
        Ok(listed
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|kind| kind["statuses"].as_array().into_iter().flatten())
            .map(StatusSpec::from_rest)
            .collect())
    }

    fn project_sprints(&self, project: &str) -> Result<Vec<Sprint>, Fail> {
        let jira = self.jira()?;
        let boards = jira.get(&format!(
            "/rest/agile/1.0/board?projectKeyOrId={project}&type=scrum"
        ))?;
        let mut found = Vec::new();
        for board in boards["values"].as_array().into_iter().flatten() {
            let Some(id) = board["id"].as_i64() else {
                continue;
            };
            let page = jira.get(&format!(
                "/rest/agile/1.0/board/{id}/sprint?state=active,future"
            ))?;
            for raw in page["values"].as_array().into_iter().flatten() {
                let sprint = Sprint::from_rest(raw);
                if !found.iter().any(|one: &Sprint| one.id == sprint.id) {
                    found.push(sprint);
                }
            }
        }
        Ok(found)
    }

    fn sprint_columns(&self, sprint: i64) -> Result<Vec<Vec<String>>, Fail> {
        let jira = self.jira()?;
        let board = jira.get(&format!("/rest/agile/1.0/sprint/{sprint}"))?["originBoardId"]
            .as_i64()
            .ok_or_else(|| Fail::Failed {
                status: None,
                line: format!("sprint {sprint} has no origin board"),
            })?;
        let config = jira.get(&format!("/rest/agile/1.0/board/{board}/configuration"))?;
        Ok(config["columnConfig"]["columns"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|column| {
                column["statuses"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|one| one["id"].as_str().map(String::from))
                    .collect()
            })
            .collect())
    }

    fn issue_types(&self, project: &str) -> Result<Vec<IssueTypeSpec>, Fail> {
        let raw = self.jira()?.get(&format!(
            "/rest/api/3/issue/createmeta/{project}/issuetypes"
        ))?;
        Ok(raw["issueTypes"]
            .as_array()
            .into_iter()
            .flatten()
            .map(IssueTypeSpec::from_rest)
            .collect())
    }

    fn create_fields(&self, project: &str, type_id: &str) -> Result<Vec<FieldSpec>, Fail> {
        let raw = self.jira()?.get(&format!(
            "/rest/api/3/issue/createmeta/{project}/issuetypes/{type_id}?maxResults=200"
        ))?;
        Ok(raw["fields"]
            .as_array()
            .into_iter()
            .flatten()
            .map(FieldSpec::from_rest)
            .collect())
    }

    fn link_types(&self) -> Result<Vec<LinkTypeSpec>, Fail> {
        let raw = self.jira()?.get("/rest/api/3/issueLinkType")?;
        Ok(raw["issueLinkTypes"]
            .as_array()
            .into_iter()
            .flatten()
            .map(LinkTypeSpec::from_rest)
            .collect())
    }

    fn add_comment(
        &self,
        key: &TicketKey,
        body: &RichText,
        parent_id: Option<i64>,
    ) -> Result<Comment, Fail> {
        Self::check_outward(body)?;
        let mut payload = json!({"body": body});
        if let Some(parent) = parent_id {
            payload["parentId"] = json!(parent);
        }
        let raw = self
            .jira()?
            .post(&format!("/rest/api/3/issue/{key}/comment"), &payload)?;
        Ok(Comment::from_rest(&raw))
    }

    fn edit_comment(&self, key: &TicketKey, id: &str, body: &RichText) -> Result<Comment, Fail> {
        Self::check_outward(body)?;
        let raw = self.jira()?.put(
            &format!("/rest/api/3/issue/{key}/comment/{id}"),
            &json!({"body": body}),
        )?;
        Ok(Comment::from_rest(&raw))
    }

    fn edit_comment_quietly(
        &self,
        key: &TicketKey,
        id: &str,
        body: &RichText,
    ) -> Result<Comment, Fail> {
        Self::check_outward(body)?;
        let raw = self.jira()?.put(
            &format!("/rest/api/3/issue/{key}/comment/{id}?notifyUsers=false"),
            &json!({"body": body}),
        )?;
        Ok(Comment::from_rest(&raw))
    }

    fn move_ticket(&self, key: &TicketKey, transition_id: &str) -> Result<(), Fail> {
        let jira = self.jira()?;
        let path = format!("/rest/api/3/issue/{key}/transitions");
        match jira.post(&path, &json!({"transition": {"id": transition_id}})) {
            Ok(_) => Ok(()),
            Err(fail) => Err(Self::with_needs(&jira, &path, transition_id, fail)),
        }
    }

    fn create_ticket(&self, fields: &TicketFields) -> Result<TicketKey, Fail> {
        Self::check_outward(fields)?;
        let made = self
            .jira()?
            .post("/rest/api/3/issue", &json!({"fields": fields}))?;
        let raw_key = made["key"].as_str().unwrap_or("");
        raw_key.parse().map_err(|_| Fail::Failed {
            status: None,
            line: if raw_key.is_empty() {
                "Jira answered with no ticket key".into()
            } else {
                format!("Jira answered with invalid ticket key: {raw_key}")
            },
        })
    }

    fn edit_ticket(&self, key: &TicketKey, fields: &TicketFields) -> Result<(), Fail> {
        Self::check_outward(fields)?;
        self.jira()?.put(
            &format!("/rest/api/3/issue/{key}"),
            &json!({"fields": fields}),
        )?;
        Ok(())
    }

    fn assign_ticket(
        &self,
        key: &TicketKey,
        account_id: &prw_types::accountid::AccountId,
    ) -> Result<(), Fail> {
        self.jira()?.put(
            &format!("/rest/api/3/issue/{key}/assignee"),
            &json!({"accountId": account_id.as_str()}),
        )?;
        Ok(())
    }

    fn clear_flagged(&self, key: &TicketKey) -> Result<(), Fail> {
        let jira = self.jira()?;
        let ids = self.field_ids(&jira)?;
        if ids.flagged.is_empty() {
            return Ok(());
        }
        let cleared: serde_json::Map<String, Value> = ids
            .flagged
            .iter()
            .map(|id| (id.clone(), json!([])))
            .collect();
        jira.put(
            &format!("/rest/api/3/issue/{key}"),
            &json!({"fields": cleared}),
        )?;
        Ok(())
    }

    fn set_sprint(&self, key: &TicketKey, sprint_id: i64) -> Result<(), Fail> {
        self.jira()?.post(
            &format!("/rest/agile/1.0/sprint/{sprint_id}/issue"),
            &json!({"issues": [key.as_str()]}),
        )?;
        Ok(())
    }

    fn link_tickets(
        &self,
        link_type: &str,
        inward_key: &TicketKey,
        outward_key: &TicketKey,
    ) -> Result<(), Fail> {
        self.jira()?.post(
            "/rest/api/3/issueLink",
            &json!({
                "type": {"name": link_type},
                "inwardIssue": {"key": inward_key.as_str()},
                "outwardIssue": {"key": outward_key.as_str()},
            }),
        )?;
        Ok(())
    }

    fn log_work(&self, key: &TicketKey, work: &WorklogEntry) -> Result<Wrote, Fail> {
        Self::check_outward(&work.comment)?;
        self.jira()?.log_request(key, &work.body())
    }

    fn confluence_page(&self, page_id: &str) -> Result<ConfluencePage, Fail> {
        let value = self.jira()?.get(&format!(
            "/wiki/api/v2/pages/{page_id}?body-format=atlas_doc_format"
        ))?;
        parse_page_json(&value)
    }
}

fn safe_attachment_id(id: &str) -> Result<&str, Fail> {
    if !Attachment::is_safe_id(id) {
        return Err(Fail::Failed {
            status: None,
            line: format!("invalid attachment id: {id}"),
        });
    }
    Ok(id)
}

fn quote_jql(value: &str) -> String {
    let escaped = value.replace('\\', "\\\\").replace('"', "\\\"");
    format!("\"{escaped}\"")
}

fn encode_query(value: &str) -> String {
    use std::fmt::Write as _;

    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(char::from(byte));
        } else {
            let _ = write!(out, "%{byte:02X}");
        }
    }
    out
}

#[cfg(test)]
#[path = "tests/restboard.rs"]
mod tests;
