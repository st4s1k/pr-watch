//! Settings › Claude Code: the three switches (each one `prw install` flag, on does it and off undoes it), "How it works"
//! for a skill, and Permission rules' "Add them for me". They act at once: they are never a change for Save.
use std::collections::HashMap;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Form as Posted, Router};
use prw_core::open;
use prw_install::extras::{Extra, State as Extras};
use prw_install::howto::HowTo;
use prw_settings::permissions::Permissions;
use serde_json::{json, Map, Value};

use crate::error::Error;
use crate::form::Form;
use crate::look::Pages;
use crate::sections;
use crate::settings::{blocking, Page, SettingsPage};
use crate::yours::InstructionsSection;

pub fn routes() -> Router<Pages> {
    Router::new()
        .route("/settings/claude/switch", post(switch))
        .route("/settings/claude/how", get(how))
        .route("/settings/claude/reveal", post(reveal))
        .route("/settings/claude/rules", post(rules))
}

/// One switch pressed: it does its `prw install` flag, or undoes it, and the section is drawn again with what happened.
async fn switch(State(pages): State<Pages>, Posted(sent): Posted<Form>) -> Response {
    let Some(extra) = Extra::parse(sent.one("which")) else {
        return (StatusCode::BAD_REQUEST, "Which switch?").into_response();
    };
    let (on, dir) = (sent.one("on") == "1", pages.state_dir.clone());
    let done = blocking(move || extra.set(&dir, on).map_err(Error::from))
        .await
        .unwrap_or(Err(Error::NotDone));
    // what was done goes beside Undo last save; why it was not, in red under the switch itself
    let (note, errors) = match done {
        Ok(lines) => (lines.join(" · "), Map::new()),
        Err(why) => (
            String::new(),
            Map::from_iter([(
                format!("tools.{}", sent.one("which")),
                json!(why.to_string()),
            )]),
        ),
    };
    let Some(section) = sections::find("claude") else {
        return StatusCode::NOT_FOUND.into_response();
    };
    let page = Page {
        section,
        find: "",
        sent: &Form::default(),
        errors: &errors,
        notes: &Map::new(),
        note: &note,
    };
    SettingsPage::new(&pages).shown("settings_main.html", &page)
}

/// "How it works ›": the numbered steps and what applies throughout, from your installed copy else the release's.
async fn how(State(pages): State<Pages>, Query(query): Query<HashMap<String, String>>) -> Response {
    let name = query.get("name").cloned().unwrap_or_default();
    let (dir, asked) = (pages.state_dir.clone(), name.clone());
    let Some(found) = blocking(move || HowTo::new(&dir, &asked).sections())
        .await
        .flatten()
    else {
        return (StatusCode::NOT_FOUND, "No text found for that skill.").into_response();
    };
    pages.html("claude_how.html", found.view(&name))
}

/// "Open SKILL.md": the file shown where it lives.
async fn reveal(State(pages): State<Pages>, Posted(sent): Posted<Form>) -> Response {
    let (dir, name, file) = (
        pages.state_dir.clone(),
        sent.one("name").to_string(),
        sent.one("file").to_string(),
    );
    let shown = file.clone();
    let done = blocking(move || {
        HowTo::new(&dir, &name)
            .file_for(&file)
            .map_err(Error::from)
            .and_then(|path| open::reveal(&path).map_err(Error::from))
    })
    .await
    .unwrap_or(Err(Error::NotDone));
    let said = done
        .as_ref()
        .map_or_else(ToString::to_string, |()| format!("{shown} shown."));
    pages.html("result.html", json!({"ok": done.is_ok(), "said": said}))
}

/// "Add them for me": the permission rules into ~/.claude/settings.json after a backup, once.
async fn rules(State(pages): State<Pages>) -> Response {
    let dir = pages.state_dir.clone();
    let done = blocking(move || Permissions::add(&dir))
        .await
        .unwrap_or_else(|| json!({"ok": false, "message": "It did not finish."}));
    let said = Permissions::said(&done);
    pages.html(
        "result.html",
        json!({"ok": done["ok"] == json!(true), "said": said}),
    )
}

/// The Claude Code section: what its tools show.
pub(crate) struct ClaudeSection<'a> {
    pages: &'a Pages,
}

impl<'a> ClaudeSection<'a> {
    pub(crate) fn new(pages: &'a Pages) -> Self {
        Self { pages }
    }

    /// What the tools of the section show: each switch as it stands, and the rules Permission rules adds.
    pub(crate) fn data(&self) -> Value {
        let switches = Extras::listed(&self.pages.state_dir);
        json!({
            "review_skills": switches[0],
            "waiting_prs": switches[1],
            "ticket_workflow": switches[2],
            "instructions": InstructionsSection::new(self.pages).listed(),
            "permission_rules": {"rules": Permissions::rules()},
        })
    }
}
