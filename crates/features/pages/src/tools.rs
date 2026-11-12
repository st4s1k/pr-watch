//! Settings' tools beside the fields: Team presets (Use adds a preset's repos and sets their switches), Start in my
//! session (the skill a ticket's own session starts with, kept at once), the Uninstall button and the page's script.
use axum::extract::State;
use axum::http::{header, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Form as Posted, Router};
use prw_settings::{apply, presetapply};
use serde_json::{json, Map, Value};

use crate::form::Form;
use crate::look::Pages;
use crate::sections::{self, Section};
use crate::settings::{blocking, failed, own, patched, Page};
use crate::{
    claude, jiralogin, jirastatuses, phone, presetedit, refsbox, reposearch, usagenumbers, yours,
};

const SCRIPT: &str = concat!(
    include_str!("../static/pick.js"),
    include_str!("../static/controls.js"),
    include_str!("../static/fieldcheck.js"),
    include_str!("../static/look.js"),
    include_str!("../static/groups.js"),
    include_str!("../static/grid.js"),
    include_str!("../static/dialogs.js"),
    include_str!("../static/settings.js")
);

pub fn routes() -> Router<Pages> {
    Router::new()
        .route("/settings/page.js", get(script))
        .route("/settings/repos/preset", post(use_preset))
        .route("/settings/tickets/mine", post(pick_skill))
        .route("/settings/uninstall", post(uninstall))
        .merge(jiralogin::routes())
        .merge(claude::routes())
        .merge(yours::routes())
        .merge(presetedit::routes())
        .merge(refsbox::routes())
        .merge(reposearch::routes())
        .merge(phone::routes())
        .merge(jirastatuses::routes())
        .merge(usagenumbers::routes())
}

async fn script() -> Response {
    (
        [(header::CONTENT_TYPE, "text/javascript; charset=utf-8")],
        SCRIPT,
    )
        .into_response()
}

/// A sentence for what a preset changed: "Core: 1 repo added, Check PRs every 1 minute → 2 minutes."
fn said(title: &str, changes: &Value) -> String {
    let count = |key: &str| changes[key].as_array().map_or(0, Vec::len);
    let mut parts = vec![format!("{} added", plural(count("added"), "repo"))];
    if count("changed") > 0 {
        parts.push(format!("{} changed", plural(count("changed"), "repo")));
    }
    for one in changes["settings"].as_array().into_iter().flatten() {
        parts.push(format!(
            "{} {} → {}",
            one["what"].as_str().unwrap_or(""),
            one["from"].as_str().unwrap_or(""),
            one["to"].as_str().unwrap_or("")
        ));
    }
    format!(
        "{title}: {}. Undo last save puts it back.",
        parts.join(", ")
    )
}

fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

/// Use a team preset: its repos are added and take its switches, then it is saved like any save (Undo last save puts
/// it back). With an unsaved change in the form it waits, so no typed line is lost.
async fn use_preset(State(pages): State<Pages>, Posted(sent): Posted<Form>) -> Response {
    let Some(section) = sections::find("repos") else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let title = sent.one("preset").to_string();
    let sent = own(section, sent);
    let Ok(doc) = pages.settings_doc() else {
        return StatusCode::NO_CONTENT.into_response();
    };
    let none = Map::new();
    let mut page = Page {
        section,
        find: "",
        sent: &sent,
        errors: &none,
        notes: &Map::new(),
        note: "",
    };
    let (_, config, look) = patched(&doc, section, &sent);
    if config || look {
        page.note = "Save your changes first, then use a preset.";
        return pages.settings_page("settings_main.html", &page);
    }
    let asked = json!({"title": title});
    let (dir, builtin) = (pages.state_dir.clone(), pages.setup.presets.clone());
    let preview = presetapply::preview(&dir, &builtin, &asked);
    if preview["ok"] != json!(true) {
        let note = preview["message"]
            .as_str()
            .unwrap_or("No such preset.")
            .to_string();
        page.note = &note;
        return pages.settings_page("settings_main.html", &page);
    }
    let (merged, note) = (preview["config"].clone(), said(&title, &preview["changes"]));
    let done = blocking(move || apply::apply(&dir, &merged, false, false, Some("Settings"))).await;
    let done =
        done.unwrap_or_else(|| json!({"ok": false, "errors": {"_": "the save did not finish"}}));
    if done["ok"] != json!(true) {
        return failed(
            &pages,
            section,
            &sent,
            done["errors"].as_object().cloned().unwrap_or_default(),
        );
    }
    let notes = done["notes"].as_object().cloned().unwrap_or_default();
    page.notes = &notes;
    page.note = &note;
    pages.settings_page("settings_main.html", &page)
}

/// Start in my session: a pick is kept at once (never a change for Save); a refused one says why under the box.
async fn pick_skill(State(pages): State<Pages>, Posted(sent): Posted<Form>) -> Response {
    let asked = json!({"skill": sent.one("skill")});
    let dir = pages.state_dir.clone();
    let choose = pages.setup.tickets.choose_mine;
    let kept = blocking(move || choose(&dir, &asked)).await;
    let error = match kept {
        Some(Err(why)) => why,
        None => "the pick did not finish".into(),
        Some(Ok(())) => String::new(),
    };
    pages.html("tool_mine.html", json!({"data": pages.tools_mine(&error)}))
}

/// The Uninstall button: what `prw uninstall` does, then what it did and what still runs. This prw serve stops.
async fn uninstall(State(pages): State<Pages>, Posted(sent): Posted<Form>) -> Response {
    let keep = sent.one("keep") == "1";
    match (pages.setup.uninstall)(keep).await {
        Ok(done) => {
            let lines: Vec<String> = done["lines"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|l| l.as_str().map(String::from))
                .collect();
            let left: Vec<String> = done["left"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|l| l.as_str().map(String::from))
                .collect();
            pages.html(
                "settings_uninstalled.html",
                json!({"lines": lines, "left": left}),
            )
        }
        Err(why) => pages.html(
            "settings_uninstalled.html",
            json!({"lines": [why], "left": ["the uninstall did not finish"]}),
        ),
    }
}

impl Pages {
    /// What the tools of a section list: the presets, the skills and the one picked.
    pub fn tools_data(&self, section: &Section, sent: &Form) -> Value {
        match section.key {
            "repos" => {
                json!({"presets": self.presets_listed(), "refs": refsbox::data(&self.state_dir, "")})
            }
            "usage" => json!({"usage_numbers": {"loaded": false}}),
            "tickets" => json!({"mine": self.tools_mine(""), "statuses": {"loaded": false}}),
            "jira" => jiralogin::data(sent),
            "claude" => self.claude_data(),
            "phone" => json!({"phone": self.phone_data()}),
            _ => json!({}),
        }
    }

    /// The pick of Start in my session: its choices, and why a pick was refused.
    fn tools_mine(&self, error: &str) -> Value {
        let listed = (self.setup.tickets.instructions)(&self.state_dir);
        let (skill, gone) = (
            listed["mine"]["skill"].as_str().unwrap_or(""),
            listed["mine"]["gone"].as_str().unwrap_or(""),
        );
        let mut choices = vec![json!({"v": "", "l": "None", "on": skill.is_empty()})];
        let skills = listed["skills"].as_array().cloned().unwrap_or_default();
        choices.extend(
            skills
                .iter()
                .filter_map(Value::as_str)
                .map(|name| json!({"v": name, "l": name, "on": name == skill})),
        );
        if !skill.is_empty() && !skills.iter().any(|name| name == skill) {
            choices.push(json!({"v": skill, "l": format!("{skill} · gone"), "on": true}));
        }
        let said = if error.is_empty() && !gone.is_empty() {
            let mut first = gone.chars();
            first.next().map_or(String::new(), |c| {
                c.to_uppercase().collect::<String>() + first.as_str()
            })
        } else {
            error.to_string()
        };
        json!({"choices": choices, "error": said})
    }
}
