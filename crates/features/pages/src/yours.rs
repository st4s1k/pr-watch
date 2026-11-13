//! Settings › Claude Code › Your instructions: your own files, skills and texts on top of PR Watch's own skill. Each
//! change acts at once (never a change for Save); the list is the tickets'. An editor opens in the row's place, or at
//! the end for a new one, and a refused change says why under the list with the editor still open.
use std::collections::HashMap;

use axum::extract::{Query, State};
use axum::response::Response;
use axum::routing::{get, post};
use axum::{Form as Posted, Router};
use serde_json::{json, Value};

use crate::form::Form;
use crate::look::Pages;
use crate::settings::blocking;
use crate::tickets::Tickets;

pub fn routes() -> Router<Pages> {
    Router::new()
        .route("/settings/claude/instructions", get(show))
        .route("/settings/claude/instructions/save", post(save))
        .route("/settings/claude/instructions/remove", post(remove))
}

/// What the editor holds: `id` is empty for a new one.
struct Editing {
    id: String,
    kind: String,
    place: String,
    value: String,
}

const KINDS: [(&str, &str); 3] = [("file", "File"), ("skill", "Skill"), ("text", "Text")];

fn kind_label(kind: &str) -> &str {
    KINDS
        .iter()
        .find(|(key, _)| *key == kind)
        .map_or("", |(_, label)| label)
}

fn first_line(text: &str) -> &str {
    text.lines()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or("")
}

fn row(item: &Value) -> Value {
    let kind = item["kind"].as_str().unwrap_or("");
    let value = item["value"].as_str().unwrap_or("");
    let shown = match kind {
        "skill" => format!("{value}, loaded at the start"),
        "text" => first_line(item["text"].as_str().unwrap_or("")).to_string(),
        _ => value.to_string(),
    };
    let place = item["where"].as_str().unwrap_or("");
    json!({
        "id": item["id"], "place": if place.is_empty() { "Every repo" } else { place },
        "kind": kind_label(kind), "shown": shown,
        "gone": item["gone"], "off": item["watched"] == json!(false),
    })
}

/// The box; `?edit=<id>` opens that row's editor, `?add=<kind>` a new one.
async fn show(
    State(pages): State<Pages>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let editing = if let Some(id) = query.get("edit") {
        let listed = (pages.setup.tickets.instructions)(&pages.state_dir);
        listed["items"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|item| item["id"].as_i64().is_some_and(|n| n.to_string() == *id))
            .map(|item| {
                let kind = item["kind"].as_str().unwrap_or("");
                let words = if kind == "text" {
                    &item["text"]
                } else {
                    &item["value"]
                };
                Editing {
                    id: id.clone(),
                    kind: kind.into(),
                    place: item["where"].as_str().unwrap_or("").into(),
                    value: words.as_str().unwrap_or("").into(),
                }
            })
    } else {
        query
            .get("add")
            .filter(|kind| KINDS.iter().any(|(key, _)| key == kind))
            .map(|kind| Editing {
                id: String::new(),
                kind: kind.clone(),
                place: String::new(),
                value: String::new(),
            })
    };
    InstructionsSection::new(&pages).shown(editing, "")
}

async fn save(State(pages): State<Pages>, Posted(sent): Posted<Form>) -> Response {
    let editing = Editing {
        id: sent.one("i_id").into(),
        kind: sent.one("i_kind").into(),
        place: sent.one("i_where").into(),
        value: sent.one("i_value").into(),
    };
    let asked = json!({"kind": editing.kind, "where": editing.place, "value": editing.value});
    let (dir, id) = (pages.state_dir.clone(), editing.id.parse::<i64>().ok());
    let Tickets {
        edit_instruction,
        add_instruction,
        ..
    } = pages.setup.tickets;
    let done = blocking(move || match id {
        Some(id) => edit_instruction(
            &dir,
            &json!({"id": id, "where": asked["where"], "value": asked["value"]}),
        ),
        None => add_instruction(&dir, &asked),
    })
    .await
    .unwrap_or_else(|| Err("It did not finish.".into()));
    match done {
        Ok(()) => InstructionsSection::new(&pages).shown(None, ""),
        Err(why) => InstructionsSection::new(&pages).shown(Some(editing), &why.to_string()),
    }
}

async fn remove(State(pages): State<Pages>, Posted(sent): Posted<Form>) -> Response {
    let (dir, id) = (
        pages.state_dir.clone(),
        sent.one("i_id").parse::<i64>().ok(),
    );
    let remove = pages.setup.tickets.remove_instruction;
    let done = blocking(move || remove(&dir, &json!({"id": id})))
        .await
        .unwrap_or_else(|| Err("It did not finish.".into()));
    InstructionsSection::new(&pages).shown(
        None,
        &done.err().map(|why| why.to_string()).unwrap_or_default(),
    )
}

/// The Instructions box of Settings › Tickets.
pub(crate) struct InstructionsSection<'a> {
    pages: &'a Pages,
}

impl<'a> InstructionsSection<'a> {
    pub(crate) fn new(pages: &'a Pages) -> Self {
        Self { pages }
    }

    /// The box as the section first shows it: the list, no editor.
    pub(crate) fn listed(&self) -> Value {
        self.data(None, "")
    }

    /// The box: the list, the editor when one is open, and the error under it.
    fn data(&self, editing: Option<Editing>, error: &str) -> Value {
        let listed = (self.pages.setup.tickets.instructions)(&self.pages.state_dir);
        let repos: Vec<String> = listed["repos"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(|repo| repo.as_str().map(String::from))
            .collect();
        let mut places = vec![json!({"v": "", "l": "Every repo"})];
        places.extend(repos.iter().map(|repo| json!({"v": repo, "l": repo})));
        if let Some(edit) = editing
            .as_ref()
            .filter(|e| !e.place.is_empty() && !repos.contains(&e.place))
        {
            places.push(json!({"v": edit.place, "l": format!("{} · not watched", edit.place)}));
        }
        json!({
            "items": listed["items"].as_array().into_iter().flatten().map(row).collect::<Vec<_>>(),
            "places": places, "skills": listed["skills"],
            "editing": editing.map(|e| json!({
                "id": e.id, "kind": e.kind, "kind_label": kind_label(&e.kind), "place": e.place, "value": e.value,
            })),
            "error": error,
        })
    }

    fn shown(&self, editing: Option<Editing>, error: &str) -> Response {
        self.pages.html(
            "tool_instructions.html",
            json!({"data": self.data(editing, error)}),
        )
    }
}
