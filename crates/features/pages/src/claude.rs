//! Settings › Claude Code: the four switches (each one `prw install` flag, on does it and off undoes it), "How it works"
//! for a skill or the board, the board's picture, and Permission rules' "Add them for me". They act at once: they are
//! never a change for Save.
use std::collections::HashMap;
use std::fs;

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Form as Posted, Router};
use prw_core::open;
use prw_install::board::Board;
use prw_install::extras::{Extra, State as Extras};
use prw_install::howto::{self, HowTo};
use prw_install::skills::Skills;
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

fn extra(which: &str, on: bool, status: &str, how: &[String]) -> Value {
    json!({"which": which, "on": on, "status": status, "how": how, "locked": false, "picture": ""})
}

fn status<'a>(on: bool, yes: &'a str, no: &'a str) -> &'a str {
    if on {
        yes
    } else {
        no
    }
}

/// The base64 text of `bytes`.
fn base64(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    bytes
        .chunks(3)
        .flat_map(|chunk| {
            let group = chunk.iter().enumerate().fold(0u32, |all, (at, byte)| {
                all | u32::from(*byte) << (16 - 8 * at)
            });
            (0..4).map(move |at| {
                if at <= chunk.len() {
                    char::from(ALPHABET[(group >> (18 - 6 * at) & 63) as usize])
                } else {
                    '='
                }
            })
        })
        .collect()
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

fn plural(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

fn plain(text: &str) -> String {
    text.replace('`', "")
}

fn section(one: &howto::Part) -> Value {
    let title = plain(&one.title);
    let label = one.n.map_or(title.clone(), |n| format!("{n} {title}"));
    json!({"label": label, "gist": plain(&one.gist), "text": one.text})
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
    let (steps, rules) = (found.steps.len(), found.throughout.len());
    let about = if steps == 0 {
        format!("{} that apply throughout", plural(rules, "rule"))
    } else {
        format!(
            "{} and {} that apply throughout",
            plural(steps, "step"),
            plural(rules, "rule")
        )
    };
    pages.html(
        "claude_how.html",
        json!({
            "name": name,
            "about": format!("{about} · from {}", found.from),
            "steps": found.steps.iter().map(section).collect::<Vec<_>>(),
            "throughout": found.throughout.iter().map(section).collect::<Vec<_>>(),
            "edited": found.edited,
        }),
    )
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
    let path = done["path"].as_str().unwrap_or("~/.claude/settings.json");
    let said = match done["status"].as_str() {
        Some("added") => match done["backup"].as_str() {
            Some(backup) => format!("Added to {path}. The file before: {backup}."),
            None => format!("Added to {path}."),
        },
        Some("present") => "The rules are already there.".to_string(),
        _ => done["message"].as_str().unwrap_or("Not added.").to_string(),
    };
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

    /// The board's picture as a data address: the self' policy allows no other image.
    fn board_picture(&self) -> String {
        fs::read(
            self.pages
                .look_dir
                .join("img")
                .join("ticketboard-preview.png"),
        )
        .map(|bytes| format!("data:image/png;base64,{}", base64(&bytes)))
        .unwrap_or_default()
    }

    /// What the tools of the section show: each switch as it stands, and the rules Permission rules adds.
    pub(crate) fn data(&self) -> Value {
        let now = Extras::of(&self.pages.state_dir);
        let mut board = extra(
            "ticket_board",
            now.ticket_board != Board::Off,
            match now.ticket_board {
                Board::Linked => "Linked from your copy: this switch leaves it alone.",
                Board::On => "Installed as a Claude Code plugin.",
                Board::Off => "Not installed.",
            },
            &[howto::BOARD.to_string()],
        );
        board["locked"] = json!(now.ticket_board == Board::Linked);
        board["picture"] = json!(self.board_picture());
        json!({
            "review_skills": extra("review_skills", now.review_skills,
                status(now.review_skills, "Installed as your copy: your edits stay.", "Not installed."), &Skills::review_names()),
            "waiting_prs": extra("waiting_prs", now.waiting_prs,
                status(now.waiting_prs, "Claude lists your waiting PRs when it starts.", "Off."), &[]),
            "ticket_workflow": extra("ticket_workflow", now.ticket_workflow,
                status(now.ticket_workflow, "Installed. Your own ticket-workflow skill holds the team rules (TEAM.md).", "Not installed."),
                &["prw-ticket-workflow".to_string()]),
            "ticket_board": board,
            "instructions": InstructionsSection::new(self.pages).listed(),
            "permission_rules": {"rules": Permissions::rules()},
        })
    }
}
