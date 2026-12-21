#![allow(dead_code)]
use serde_json::{json, Value};
use testkit::{FakeJira, Sandbox};

use super::PRW;

pub const SEARCH: &str = "POST /rest/api/3/search/jql";

pub fn issue(
    key: &str,
    title: &str,
    kind: &str,
    status: (&str, &str),
    sprint: Option<&str>,
) -> Value {
    let mut fields = json!({"summary": title, "status": {"name": status.0, "statusCategory": {"key": status.1}},
        "issuetype": {"name": kind, "subtask": kind == "Sub-task"}, "priority": {"name": "High"},
        "assignee": {"accountId": "me-id", "displayName": "Me"}, "customfield_10016": 3.0});
    if let Some(state) = sprint {
        fields["customfield_10020"] = json!([{"id": 42, "name": "Sprint 42", "state": state,
            "startDate": "2026-10-26T09:00:00.000Z", "endDate": "2026-11-09T09:00:00.000Z"}]);
    }
    json!({"key": key, "fields": fields})
}

pub fn page(issues: &[Value]) -> String {
    json!({"issues": issues, "isLast": true}).to_string()
}

pub fn base(mine: &[Value]) -> Vec<(String, String)> {
    vec![
        ("GET /rest/api/3/myself".into(), r#"{"accountId": "me-id", "displayName": "Me"}"#.into()),
        ("GET /rest/api/3/field".into(), r#"[{"id": "customfield_10020", "name": "Sprint"}, {"id": "customfield_10016", "name": "Story Points"}]"#.into()),
        ("GET /rest/api/3/project/PRJ/statuses".into(), r#"[{"statuses": [{"id": "1", "name": "To Do", "statusCategory": {"key": "new"}}, {"id": "2", "name": "In Progress", "statusCategory": {"key": "indeterminate"}}, {"id": "3", "name": "Pending", "statusCategory": {"key": "indeterminate"}}, {"id": "4", "name": "Ready to Test", "statusCategory": {"key": "indeterminate"}}, {"id": "5", "name": "Verified on Dev", "statusCategory": {"key": "indeterminate"}}, {"id": "6", "name": "Closed", "statusCategory": {"key": "done"}}, {"id": "9", "name": "Blocked", "statusCategory": {"key": "indeterminate"}}]}]"#.into()),
        (format!("{SEARCH} ~\"fields\":[\"description\"]"), page(mine)),
        (SEARCH.into(), page(mine)),
        (SEARCH.into(), page(&[])),
    ]
}

pub fn with_comments(routes: &mut Vec<(String, String)>, mine: &[Value]) {
    let keys = mine.iter().flat_map(|one| {
        [&one["key"], &one["fields"]["parent"]["key"]]
            .into_iter()
            .filter_map(Value::as_str)
    });
    for key in keys {
        let at = format!("/rest/api/3/issue/{key}/comment");
        if routes.iter().any(|(route, _)| route.contains(&at)) {
            continue;
        }
        routes.extend([
            (
                format!("GET {at}"),
                json!({"comments": [], "total": 0}).to_string(),
            ),
            (format!("POST {at}"), json!({"id": "900"}).to_string()),
        ]);
    }
}

pub fn board() -> Vec<(String, String)> {
    let columns: Vec<Value> = [
        ("To Do", "1"),
        ("In Progress", "2"),
        ("Pending", "3"),
        ("Ready to Test", "4"),
        ("Verified on Dev", "5"),
        ("Closed", "6"),
    ]
    .iter()
    .map(|(name, id)| json!({"name": name, "statuses": [{"id": id}]}))
    .collect();
    vec![
        (
            "GET /rest/agile/1.0/sprint/42".into(),
            r#"{"originBoardId": 7}"#.into(),
        ),
        (
            "GET /rest/agile/1.0/board/7/configuration".into(),
            json!({"columnConfig": {"columns": columns}}).to_string(),
        ),
    ]
}

pub struct Desk {
    pub issues: Vec<Value>,
    pub merged: Vec<String>,
}

impl Desk {
    pub fn like_the_maintainers() -> Desk {
        let open = [
            ("In Progress", "indeterminate"),
            ("Pending", "indeterminate"),
            ("Pending", "indeterminate"),
            ("Ready to Test", "indeterminate"),
            ("Ready to Test", "indeterminate"),
            ("Ready to Test", "indeterminate"),
        ];
        let mut issues = Vec::new();
        for n in 1..=80 {
            let (status, sprint) = match open.get(n - 1) {
                Some(status) => (*status, "active"),
                None if n <= 74 => (("Closed", "done"), "closed"),
                None => (("Verified on Dev", "indeterminate"), "active"),
            };
            issues.push(issue(
                &format!("PRJ-{n}"),
                "A story",
                "Story",
                status,
                Some(sprint),
            ));
        }
        for n in 81..=187 {
            let mut one = issue(
                &format!("PRJ-{n}"),
                "A subtask",
                "Sub-task",
                ("Closed", "done"),
                Some("closed"),
            );
            one["fields"]["parent"] = json!({"key": format!("PRJ-{}", 1 + (n - 81) % 80), "fields": {"issuetype": {"name": "Story", "subtask": false}}});
            issues.push(one);
        }
        let merged = (7..=29)
            .chain(87..=111)
            .map(|n| format!("PRJ-{n}"))
            .collect();
        Desk { issues, merged }
    }

    pub fn routes(&self) -> Vec<(String, String)> {
        let mut routes = base(&[]);
        routes.retain(|(route, _)| !route.starts_with(SEARCH));
        routes.extend(board());
        for one in &self.issues {
            let key = one["key"].as_str().unwrap_or_default();
            routes.push((
                format!("GET /rest/api/3/issue/{key}/comment"),
                r#"{"comments": [], "total": 0}"#.into(),
            ));
        }
        routes
    }

    pub fn start(&self, heavy_page: usize) -> FakeJira {
        let routes = self.routes();
        let list: Vec<(&str, &str)> = routes
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        FakeJira::start_searching(
            &list,
            testkit::JiraSearch::of(SEARCH, self.issues.clone(), "me-id", heavy_page),
        )
    }

    pub fn seed(&self, s: &Sandbox) {
        let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
        for key in &self.merged {
            prw_store::keep::Keep::on(&db)
                .note_put(prw_pr::pictures::MERGED_NOTE, key, "orders#1")
                .unwrap();
        }
    }
}

pub fn calls_by_kind(jira: &FakeJira) -> Vec<(String, usize)> {
    let mut counted: std::collections::BTreeMap<String, usize> = std::collections::BTreeMap::new();
    for seen in jira.seen() {
        let bare = seen.path.split('?').next().unwrap_or_default();
        let shape: Vec<&str> = bare
            .split('/')
            .map(|part| {
                if part.starts_with("PRJ-") {
                    "{key}"
                } else {
                    part
                }
            })
            .collect();
        let asked: Value = serde_json::from_str(&seen.body).unwrap_or_default();
        let fields = asked["fields"].as_array().map_or(String::new(), |list| {
            format!(" {}", Value::Array(list.clone()))
        });
        *counted
            .entry(format!("{} {}{fields}", seen.method, shape.join("/")))
            .or_default() += 1;
    }
    counted.into_iter().collect()
}

pub fn start(routes: &[(String, String)]) -> FakeJira {
    let list: Vec<(&str, &str)> = routes
        .iter()
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    FakeJira::start(&list)
}

pub fn sandbox(jira: &FakeJira, moves: &Value) -> Sandbox {
    sandbox_full(jira, moves, false)
}

pub fn sandbox_full(jira: &FakeJira, moves: &Value, full: bool) -> Sandbox {
    let s = Sandbox::new(PRW);
    s.config(
        &json!({"me": "me", "check_interval": 0, "jira_site": jira.url, "repos": [{"repo": "acme/orders", "name": "orders"}],
            "tickets": {"jira_moves": moves, "auto_full": full}})
        .to_string(),
    );
    s.jira_login();
    s
}

pub fn check(s: &Sandbox) -> Value {
    let run = s.prw(&["check", "--once", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    run.json()
}
