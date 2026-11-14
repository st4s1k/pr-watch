//! Settings › Repos & rules › Team presets: yours (kept in presets.json) and the built-in ones. New, New from your
//! config, Edit, Duplicate, Delete (a built-in one is only hidden here), Restore built-ins; each change is saved at
//! once, never a change for Save. Use is `tools.rs`'. The list and the checks are prw-settings'; an editor opens at
//! the top of the box, a wrong field says why under it, and a change made in another tab is told before it is lost.
use prw_core::config::Settings;
use std::collections::HashMap;
use std::path::PathBuf;

use axum::extract::{Query, State};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Form as Posted, Router};
use prw_settings::presets::Presets as TeamPresets;
use serde_json::{json, Map, Value};

use crate::form::Form;
use crate::look::Pages;
use crate::presetform::{editing_of, facts, request, text, typed, Editing};
use crate::settings::blocking;
pub fn routes() -> Router<Pages> {
    Router::new()
        .route("/settings/repos/presets", get(show))
        .route("/settings/repos/presets/save", post(save))
        .route("/settings/repos/presets/delete", post(delete))
        .route("/settings/repos/presets/restore", post(restore))
}

/// The box: the list, the editor when one is open (with `errors` under its fields) and `note` under the buttons.
fn data(
    pages: &Pages,
    editing: Option<&Editing>,
    errors: &Map<String, Value>,
    note: &str,
) -> Value {
    let presets_of = Presets::new(pages);
    let listed = TeamPresets::of(&pages.state_dir, &presets_of.builtin()).answer();
    let host = presets_of.host();
    let items: Vec<Value> = listed["presets"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|preset| json!({"title": preset["title"], "built_in": preset["builtIn"], "facts": facts(preset, &host),
            "repos": preset["repos"].as_array().map_or(0, Vec::len)}))
        .collect();
    let broken = [
        ("Your presets are not shown", &listed["local"]["error"]),
        ("Built-in presets not shown", &listed["error"]),
    ]
    .into_iter()
    .filter_map(|(what, why)| why.as_str().map(|why| format!("{what}: {why}")))
    .collect::<Vec<_>>();
    let hidden = listed["hidden"].as_array().map_or(0, Vec::len);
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
    json!({"items": items, "hidden": hidden, "broken": broken, "editor": editor, "note": note})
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

/// The box; `?edit=<title>` opens one of yours, `?copy=<title>` a new one from any, `?new=blank` or `?new=config`.
async fn show(
    State(pages): State<Pages>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let editing = if let Some(title) = query.get("edit") {
        Presets::new(&pages)
            .find(title)
            .filter(|preset| preset["builtIn"] != json!(true))
            .map(|preset| editing_of(&preset, format!("Edit {title}"), text(&preset, "title")))
    } else if let Some(title) = query.get("copy") {
        Presets::new(&pages).find(title).map(|preset| {
            let mut copy = preset.clone();
            copy["title"] = json!(format!("{title} copy"));
            editing_of(&copy, format!("New preset: a copy of {title}"), "")
        })
    } else {
        match query.get("new").map(String::as_str) {
            Some("blank") => Some(editing_of(
                &json!({"host": Presets::new(&pages).host()}),
                "New preset".into(),
                "",
            )),
            Some("config") => Some(editing_of(
                &Presets::new(&pages).config(),
                "New preset from your config".into(),
                "",
            )),
            _ => None,
        }
    };
    box_of(&pages, editing.as_ref(), &Map::new(), "")
}

async fn save(State(pages): State<Pages>, Posted(sent): Posted<Form>) -> Response {
    let mut editing = typed(&sent);
    let (dir, built, host, asked) = (
        pages.state_dir.clone(),
        Presets::new(&pages).builtin(),
        Presets::new(&pages).host(),
        request(&editing),
    );
    let done = blocking(move || TeamPresets::of(&dir, &built).save(&host, &asked))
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
    let (dir, built, asked) = (
        pages.state_dir.clone(),
        Presets::new(&pages).builtin(),
        json!({"title": sent.one("title")}),
    );
    let done = blocking(move || TeamPresets::of(&dir, &built).delete(&asked))
        .await
        .unwrap_or_else(|| json!({"message": "the change did not finish"}));
    box_of(&pages, None, &Map::new(), text(&done, "message"))
}

async fn restore(State(pages): State<Pages>) -> Response {
    let (dir, built) = (pages.state_dir.clone(), Presets::new(&pages).builtin());
    let done = blocking(move || TeamPresets::of(&dir, &built).restore())
        .await
        .unwrap_or_else(|| json!({"message": "the change did not finish"}));
    box_of(&pages, None, &Map::new(), text(&done, "message"))
}

/// The Team presets of the box: yours and the built-in ones.
pub(crate) struct Presets<'a> {
    pages: &'a Pages,
}

impl<'a> Presets<'a> {
    pub(crate) fn new(pages: &'a Pages) -> Self {
        Self { pages }
    }

    pub(crate) fn builtin(&self) -> PathBuf {
        self.pages.setup.presets.clone()
    }

    fn host(&self) -> String {
        Settings::of(&self.pages.state_dir)
            .setting("github_host")
            .as_str()
            .filter(|host| !host.is_empty())
            .unwrap_or("github.com")
            .to_string()
    }

    fn find(&self, title: &str) -> Option<Value> {
        TeamPresets::of(&self.pages.state_dir, &self.builtin()).answer()["presets"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|preset| text(preset, "title").eq_ignore_ascii_case(title))
            .cloned()
    }

    /// Your config as a preset: the repos you watch with their switches, your hours, check interval and Jira team.
    fn config(&self) -> Value {
        let settings = Settings::of(&self.pages.state_dir);
        let host = self.host();
        let hours = settings.setting("working_hours");
        let on = hours["on"] == json!(true);
        let repos: Vec<Value> = settings.setting("repos")
            .as_array()
            .into_iter()
            .flatten()
            .map(|repo| {
                let own = text(repo, "host");
                json!({"repo": repo["repo"], "name": repo["name"], "auto_review": repo["auto_review"] != json!(false),
                    "host": if own.eq_ignore_ascii_case(&host) { "" } else { own }})
            })
            .collect();
        let mut preset = json!({"title": "", "host": host, "jira_team": settings.setting("jira_team"),
            "check_interval": settings.setting("check_interval"), "repos": repos,
            "groups": settings.setting("groups"), "rules": settings.setting("rules")});
        if on {
            preset["hours"] = json!({"from": hours["from"], "to": hours["to"]});
        }
        preset
    }

    /// The box as the section first shows it: the list, no editor.
    pub(crate) fn listed(&self) -> Value {
        data(self.pages, None, &Map::new(), "")
    }
}
