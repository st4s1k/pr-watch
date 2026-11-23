//! Settings › Repos & rules › Team presets: yours (kept in presets.json). New, New from your config, Edit,
//! Duplicate, Delete; each change is saved at once, never a change for Save. Use is `tools.rs`'. The list and the checks are prw-settings'; an editor opens at
//! the top of the box, a wrong field says why under it, and a change made in another tab is told before it is lost.
use prw_core::config::Settings;
use std::collections::HashMap;

use axum::extract::{Query, State};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Form as Posted, Router};
use prw_settings::presets::Presets as TeamPresets;
use serde_json::{json, Map, Value};

use crate::form::Form;
use crate::look::Pages;
use crate::settings::blocking;
use prw_settings::presetform::{facts, request, text, Editing};
pub fn routes() -> Router<Pages> {
    Router::new()
        .route("/settings/repos/presets", get(show))
        .route("/settings/repos/presets/save", post(save))
        .route("/settings/repos/presets/delete", post(delete))
}

/// The box: the list, the editor when one is open (with `errors` under its fields) and `note` under the buttons.
fn data(
    pages: &Pages,
    editing: Option<&Editing>,
    errors: &Map<String, Value>,
    note: &str,
) -> Value {
    let presets_of = Presets::new(pages);
    let listed = TeamPresets::of(&pages.state_dir).answer();
    let host = presets_of.host();
    let items: Vec<Value> = listed["presets"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|preset| {
            json!({"title": preset["title"], "facts": facts(preset, &host),
            "repos": preset["repos"].as_array().map_or(0, Vec::len)})
        })
        .collect();
    let broken = listed["error"]
        .as_str()
        .map(|why| format!("Your presets are not shown: {why}"))
        .into_iter()
        .collect::<Vec<_>>();
    let editor = editing.map(|e| {
        let said = |key: &str| errors.get(key).and_then(Value::as_str).unwrap_or("");
        json!({"heading": e.heading, "was": e.was, "base": e.base, "carry": e.carry, "host_hint": host,
            "fields": [
                {"name": "p_title", "error": said("title"), "label": "Title", "value": e.title, "key": "title", "help": "What the chooser shows. No other preset may have it."},
                {"name": "p_host", "error": said("host"), "label": "GitHub host", "value": e.host, "key": "host", "help": "Where its repos are. Empty: the host above."},
                {"name": "p_jira_team", "error": said("jira_team"), "label": "Jira team", "value": e.jira_team, "key": "jira_team", "help": "The team's value in Jira's Team field. Optional."},
                {"name": "p_hours_from", "error": said("hours"), "label": "Working hours from", "value": e.hours_from, "key": "hours", "help": "24 h, like 09:00. Applying turns your working hours on with these; empty: yours stay."},
                {"name": "p_hours_to", "error": said(""), "label": "Working hours to", "value": e.hours_to, "key": "", "help": ""},
                {"name": "p_check_interval", "error": said("check_interval"), "label": "Check PRs every (seconds)", "value": e.check_interval, "key": "check_interval", "help": "0 is manual, or at least 30. Empty: yours stays."},
            ],
            "repos": e.repos, "repos_error": said("repos"),
            "row_errors": errors.iter().filter(|(key, _)| key.starts_with("repos.")).map(|(key, why)| format!("{key}: {}", why.as_str().unwrap_or(""))).collect::<Vec<_>>(),
        })
    });
    json!({"items": items, "broken": broken, "editor": editor, "note": note})
}

fn box_of(
    pages: &Pages,
    editing: Option<&Editing>,
    errors: &Map<String, Value>,
    note: &str,
) -> Response {
    pages.html(
        "tool_presets.html",
        json!({"data": data(pages, editing, errors, note)}),
    )
}

/// The box; `?edit=<title>` opens one of yours, `?copy=<title>` a new one from one of yours, `?new=blank` or `?new=config`.
async fn show(
    State(pages): State<Pages>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let (how, title) = if let Some(title) = query.get("edit") {
        ("edit", title.as_str())
    } else if let Some(title) = query.get("copy") {
        ("copy", title.as_str())
    } else {
        (query.get("new").map_or("", String::as_str), "")
    };
    let dir = pages.state_dir.clone();
    let editing = TeamPresets::of(&dir).open(how, title);
    box_of(&pages, editing.as_ref(), &Map::new(), "")
}

async fn save(State(pages): State<Pages>, Posted(sent): Posted<Form>) -> Response {
    let mut editing = typed(&sent);
    let (dir, host, asked) = (
        pages.state_dir.clone(),
        Presets::new(&pages).host(),
        request(&editing),
    );
    let done = blocking(move || TeamPresets::of(&dir).save(&host, &asked))
        .await
        .unwrap_or_else(|| json!({"ok": false, "message": "the save did not finish"}));
    let message = text(&done, "message").to_string();
    if done["ok"] == json!(true) {
        return box_of(&pages, None, &Map::new(), &message);
    }
    // another tab changed it, or deleted it: the next Save goes over it, or keeps this as a new preset
    match text(&done, "conflict") {
        "changed" => editing.base.clear(),
        "gone" => {
            editing.was.clear();
            editing.base.clear();
        }
        _ => {}
    }
    let note = match text(&done, "conflict") {
        "" => message,
        _ => format!("{message}. Save again to keep yours."),
    };
    box_of(
        &pages,
        Some(&editing),
        done["errors"].as_object().unwrap_or(&Map::new()),
        &note,
    )
}

async fn delete(State(pages): State<Pages>, Posted(sent): Posted<Form>) -> Response {
    let (dir, asked) = (pages.state_dir.clone(), json!({"title": sent.one("title")}));
    let done = blocking(move || TeamPresets::of(&dir).delete(&asked))
        .await
        .unwrap_or_else(|| json!({"message": "the change did not finish"}));
    box_of(&pages, None, &Map::new(), text(&done, "message"))
}

/// The Team presets of the box: yours.
pub(crate) struct Presets<'a> {
    pages: &'a Pages,
}

impl<'a> Presets<'a> {
    pub(crate) fn new(pages: &'a Pages) -> Self {
        Self { pages }
    }

    fn host(&self) -> String {
        Settings::of(&self.pages.state_dir)
            .setting("github_host")
            .as_str()
            .filter(|host| !host.is_empty())
            .unwrap_or("github.com")
            .to_string()
    }

    /// The box as the section first shows it: the list, no editor.
    pub(crate) fn listed(&self) -> Value {
        data(self.pages, None, &Map::new(), "")
    }
}

/// The editor as its form sent it.
fn typed(sent: &Form) -> Editing {
    let heading = if sent.one("p_was").is_empty() {
        "New preset".to_string()
    } else {
        format!("Edit {}", sent.one("p_was"))
    };
    Editing {
        heading,
        was: sent.one("p_was").into(),
        base: sent.one("p_base").into(),
        carry: sent.one("p_carry").into(),
        title: sent.one("p_title").into(),
        host: sent.one("p_host").into(),
        jira_team: sent.one("p_jira_team").into(),
        hours_from: sent.one("p_hours_from").into(),
        hours_to: sent.one("p_hours_to").into(),
        check_interval: sent.one("p_check_interval").into(),
        repos: sent.one("p_repos").into(),
    }
}
