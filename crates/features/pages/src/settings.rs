//! Settings as htmx pages: a section with its fields (`?find=` keeps the matching ones), the check as you type, Save,
//! Undo, the Advanced folds' memory and the GitHub access check. Reads and saves are prw-settings'.
use std::collections::HashMap;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Redirect, Response};
use axum::routing::{get, post};
use axum::{Form as Posted, Router};
use prw_core::memory::Memory;
use prw_core::{clock, jira, store};
use prw_settings::apply::Apply;
use prw_settings::defaults::Defaults;
use prw_settings::file::ConfigFile;
use prw_settings::undo::Undo;
use prw_settings::{asked, fields, validate};
use serde_json::{json, Map, Value};

use crate::claudedefault::Claude;
use crate::custom::CustomIntervals;
use crate::form::Form;
use crate::jiralogin::JiraLogin;
use crate::look::Pages;
use crate::repos;
use crate::rules;
use crate::sections::{self, Section, SECTIONS};
use crate::sure::Sure;
use crate::table::{self, Kind};
use crate::tools::{self, ToolsSection};
use crate::undoview::UndoView;
use crate::values::{canon, set, shown, Doc};
use crate::view::{self, Ask};
use crate::Error;

pub fn routes() -> Router<Pages> {
    Router::new()
        .route("/settings", get(index))
        .route("/settings/{section}", get(section))
        .route("/settings/{section}/fold", post(fold))
        .route("/settings/{section}/check", post(check))
        .route("/settings/{section}/save", post(save))
        .route("/settings/{section}/undo", get(undo_list).post(back))
        .route("/settings/github/access", post(access))
        .merge(tools::routes())
}

fn fold_key(section: &Section) -> String {
    format!("fold.settings.{}", section.key)
}

/// The texts sent for this section's parts. The rows of Rules and of Repos come one field after another: each list
/// becomes one text.
pub(crate) fn own(section: &Section, sent: Form) -> Form {
    let (listed, sent): (Form, Form) = sent
        .into_iter()
        .partition(|(key, _)| key.starts_with("repos."));
    let (rows, rest): (Form, Form) = sent
        .into_iter()
        .partition(|(key, _)| key.starts_with("rules."));
    let mut kept: Vec<(String, String)> = rest
        .last_each()
        .into_iter()
        .filter(|(key, _)| {
            table::of_section(section.key).any(|s| s.parts.iter().any(|p| p.key == *key))
        })
        .collect();
    if section.key == "repos" {
        if !rows.is_empty() {
            kept.push(("rules".into(), rules::to_text(&rules::posted(&rows))));
        }
        if let Some(rows) = repos::posted(&listed) {
            kept.push(("repos".into(), repos::to_text(&rows)));
        }
    }
    kept.into()
}

/// The document with the sent texts put in: and whether any of them differs from what is saved.
pub(crate) fn patched(doc: &Doc, section: &Section, sent: &Form) -> (Doc, bool, bool) {
    let mut next = Doc {
        raw: doc.raw.clone(),
        ui: doc.ui.clone(),
    };
    let defaults = Defaults::page();
    let (mut config, mut look) = (false, false);
    // the rules last: a row is a group's or a login's by the groups as edited
    let mut settings: Vec<_> = table::of_section(section.key).collect();
    settings.sort_by_key(|s| s.parts.iter().any(|p| matches!(p.kind, Kind::Rules)));
    for setting in settings {
        for part in setting.parts {
            let Some((_, text)) = sent.iter().find(|(key, _)| key == part.key) else {
                continue;
            };
            if canon(part, text) != shown(doc, &defaults, part) {
                if part.key.starts_with("ui.") {
                    look = true
                } else {
                    config = true
                }
                set(&mut next, part, text);
            }
        }
    }
    (next, config, look)
}

fn connected(doc: &Doc) -> bool {
    doc.raw["jira_site"]
        .as_str()
        .is_some_and(|site| !site.is_empty())
        && jira::saved().is_some()
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| {
            if b.is_ascii_alphanumeric() {
                char::from(b).to_string()
            } else {
                format!("%{b:02X}")
            }
        })
        .collect()
}

#[derive(Clone, Copy)]
pub(crate) struct Page<'a> {
    pub section: &'static Section,
    pub find: &'a str,
    pub sent: &'a Form,
    pub errors: &'a Map<String, Value>,
    /// What GitHub was asked and did not answer, by field or host: drawn in grey, refusing nothing.
    pub notes: &'a Map<String, Value>,
    pub note: &'a str,
}

/// One line of what GitHub said of a field or a host: "<key>: <text>".
fn line(key: &str, text: &Value) -> String {
    format!("{key}: {}", text.as_str().unwrap_or(""))
}

/// The lines of the grey band: each host that did not answer. A repo's own note is on its row.
fn unanswered(notes: &Map<String, Value>) -> Vec<String> {
    notes
        .iter()
        .filter(|(key, _)| !key.starts_with("repos."))
        .map(|(key, text)| line(key, text))
        .collect()
}

/// Settings opened: General, with the list of sections first on a phone (`list=1`: nothing picked), both on a wide window.
async fn index(State(pages): State<Pages>) -> Redirect {
    Redirect::to(&format!("/settings/general?list=1&t={}", pages.token))
}

fn no_such() -> Response {
    (StatusCode::NOT_FOUND, "No such section.").into_response()
}

async fn section(
    State(pages): State<Pages>,
    Path(key): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let Some(section) = sections::find(&key) else {
        return no_such();
    };
    let find = query.get("find").map_or("", |find| find.trim());
    let none = Map::new();
    let page = Page {
        section,
        find,
        sent: &Form::default(),
        errors: &none,
        notes: &Map::new(),
        note: "",
    };
    let doc = SettingsPage::new(&pages).doc();
    let mut shown = SettingsPage::new(&pages).context(doc.as_ref(), &page);
    shown["picked"] = json!(!query.contains_key("list"));
    pages.html("settings.html", shown)
}

#[derive(serde::Deserialize)]
struct Fold {
    open: String,
}

/// A fold's toggle: `open=1` or `open=0`, kept in the page's memory; the answer is the fold's new summary.
async fn fold(
    State(pages): State<Pages>,
    Path(key): Path<String>,
    Posted(asked): Posted<Fold>,
) -> Response {
    let Some(section) = sections::find(&key) else {
        return no_such();
    };
    let value = match asked.open.as_str() {
        "1" => "open",
        "0" => "closed",
        _ => return (StatusCode::BAD_REQUEST, "open is 1 or 0.").into_response(),
    };
    let kept = store::open(&pages.state_dir.db())
        .map_err(Error::from)
        .and_then(|db| {
            Memory::on(&db)
                .set(&fold_key(section), value, clock::now())
                .map_err(Error::from)
        });
    match kept {
        Ok(()) => pages.html(
            "fold_summary.html",
            json!({"section": {"key": section.key}, "open": SettingsPage::new(&pages).section_is_open(section)}),
        ),
        Err(said) => (StatusCode::INTERNAL_SERVER_ERROR, said.to_string()).into_response(),
    }
}

/// The check as you type: the errors under the fields and the footer (Save only after a change), as out-of-band parts.
async fn check(
    State(pages): State<Pages>,
    Path(key): Path<String>,
    Posted(sent): Posted<Form>,
) -> Response {
    let Some(section) = sections::find(&key) else {
        return no_such();
    };
    let Ok(doc) = SettingsPage::new(&pages).doc() else {
        return StatusCode::NO_CONTENT.into_response();
    };
    let sent = own(section, sent);
    let (next, _, _) = patched(&doc, section, &sent);
    let errors = validate(&next.raw, false).0;
    let page = Page {
        section,
        find: "",
        sent: &sent,
        errors: &errors,
        notes: &Map::new(),
        note: "",
    };
    let context = SettingsPage::new(&pages).context(Ok(&doc), &page);
    let parts: Vec<Value> = ["first", "advanced"]
        .iter()
        .flat_map(|list| context[*list].as_array().cloned().unwrap_or_default())
        .flat_map(|item| item["parts"].as_array().cloned().unwrap_or_default())
        // a look's red line is the page's own (look.js, "Not kept"), and a tool's is its own press's (a Claude Code
        // switch that failed): an empty one from here would wipe it
        .filter(|part| !matches!(part["kind"].as_str(), Some("theme" | "motion" | "tool")))
        .flat_map(|part| {
            // a Repos row's own error sits under the row: `e-repo-<n>`
            let rows = part["repos"]["rows"]
                .as_array()
                .cloned()
                .unwrap_or_default();
            let under = rows
                .into_iter()
                .map(|row| json!({"fid": format!("repo-{}", row["n"]), "error": row["error"]}));
            std::iter::once(json!({"fid": part["fid"], "error": part["error"]})).chain(under)
        })
        .collect();
    let mut all = context;
    all["parts"] = json!(parts);
    pages.html("settings_check.html", all)
}

pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    tokio::task::spawn_blocking(work).await.ok()
}

pub(crate) fn failed(
    pages: &Pages,
    section: &'static Section,
    sent: &Form,
    errors: Map<String, Value>,
) -> Response {
    let page = Page {
        section,
        find: "",
        sent,
        errors: &errors,
        notes: &Map::new(),
        note: "",
    };
    SettingsPage::new(pages).shown("settings_main.html", &page)
}

/// Save: the section's changed fields are put in config.json as it is, checked and saved whole by prw-settings. A
/// refused save writes nothing and shows the form as sent, each error under its field and the fold open.
/// A save that turns on a switch `sure.rs` asks about goes through only with the question's yes (`sure=1`).
async fn save(
    State(pages): State<Pages>,
    Path(key): Path<String>,
    Posted(sent): Posted<Form>,
) -> Response {
    let Some(section) = sections::find(&key) else {
        return no_such();
    };
    let find = sent
        .iter()
        .find(|(name, _)| name == "find")
        .map_or(String::new(), |(_, text)| text.clone());
    let agreed = sent.one("sure") == "1";
    // Jira's Work email and API token are the token's own Save's: this one hands a typed pair back to the boxes
    let typed = JiraLogin::typed(&sent);
    let mut sent = own(section, sent);
    sent.extend(typed.iter().cloned());
    let Ok(doc) = SettingsPage::new(&pages).doc() else {
        return SettingsPage::new(&pages).shown(
            "settings_main.html",
            &Page {
                section,
                find: &find,
                sent: &sent,
                errors: &Map::new(),
                notes: &Map::new(),
                note: "",
            },
        );
    };
    // Save was pressed before the check put the question on it: nothing is saved, and the form comes back asking
    if !agreed && !Sure::question(&doc, &Defaults::page(), &sent).is_null() {
        return failed(&pages, section, &sent, Map::new());
    }
    let (next, config, look) = patched(&doc, section, &sent);
    let mut note = "Nothing changed.".to_string();
    let mut notes = Map::new();
    if config {
        let (dir, raw) = (pages.state_dir.clone(), next.raw.clone());
        let done =
            blocking(move || Apply::of(&dir).apply(&raw, false, false, Some("Settings"))).await;
        let done = done
            .unwrap_or_else(|| json!({"ok": false, "errors": {"_": "the save did not finish"}}));
        if done["ok"] != json!(true) {
            return failed(
                &pages,
                section,
                &sent,
                done["errors"].as_object().cloned().unwrap_or_default(),
            );
        }
        SettingsPage::new(&pages).remember_intervals(section, &next.raw);
        notes = done["notes"].as_object().cloned().unwrap_or_default();
        note = "Saved.".into();
    }
    if look {
        if let Err(said) = pages.keep_ui(&next.ui) {
            return failed(
                &pages,
                section,
                &sent,
                Map::from_iter([("_".to_string(), json!(said.to_string()))]),
            );
        }
        note = "Saved.".into();
    }
    if !typed.is_empty() {
        note = format!("{note} {}", JiraLogin::WAITS);
    }
    let page = Page {
        section,
        find: &find,
        sent: &typed,
        errors: &Map::new(),
        notes: &notes,
        note: &note,
    };
    SettingsPage::new(&pages).shown("settings_main.html", &page)
}

/// Undo last save's list: only what the undo changes back, then a red yes (`undoview.rs`). With nothing to undo it
/// says why and has no button.
async fn undo_list(State(pages): State<Pages>, Path(key): Path<String>) -> Response {
    let Some(section) = sections::find(&key) else {
        return no_such();
    };
    let dir = pages.state_dir.clone();
    let listed = blocking(move || Undo::of(&dir).preview())
        .await
        .unwrap_or_else(|| json!({"changes": [], "why": "The list did not finish."}));
    let mut shown = UndoView::view(&listed);
    shown["section"] = json!({"key": section.key});
    pages.html("undo_dialog.html", shown)
}

/// Undo last save: the version before it is put back, only while the files are as the list showed them (`mark`).
async fn back(
    State(pages): State<Pages>,
    Path(key): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let Some(section) = sections::find(&key) else {
        return no_such();
    };
    let (dir, request) = (
        pages.state_dir.clone(),
        query
            .get("mark")
            .map_or_else(|| json!({}), |mark| json!({"mark": mark})),
    );
    let done = blocking(move || Undo::of(&dir).rollback(&request))
        .await
        .unwrap_or_else(|| json!({"ok": false}));
    let said = done["message"]
        .as_str()
        .unwrap_or("Not undone.")
        .to_string();
    let note = if done["ok"] == json!(true) {
        "Undone: the version before the last save is back.".to_string()
    } else {
        said
    };
    let page = Page {
        section,
        find: "",
        sent: &Form::default(),
        errors: &Map::new(),
        notes: &Map::new(),
        note: &note,
    };
    SettingsPage::new(&pages).shown("settings_main.html", &page)
}

/// Check GitHub access: asks GitHub who you are and whether each repo reads, with the form's values. Saves nothing.
/// A host that does not answer is said so, never as a login gone wrong.
async fn access(State(pages): State<Pages>, Posted(sent): Posted<Form>) -> Response {
    let (Ok(doc), Some(section)) = (SettingsPage::new(&pages).doc(), sections::find("github"))
    else {
        return pages.html(
            "settings_access.html",
            json!({"lines": ["config.json does not read."], "ok": false}),
        );
    };
    let (next, _, _) = patched(&doc, section, &own(section, sent));
    let raw = next.raw.clone();
    let found = blocking(move || asked(&raw).0).await.unwrap_or_default();
    let lines: Vec<String> = found
        .errors
        .iter()
        .map(|(key, text)| view::line(key, text, &next.raw))
        .collect();
    let unanswered = unanswered(&found.notes);
    pages.html(
        "settings_access.html",
        json!({
            "ok": lines.is_empty() && unanswered.is_empty(), "lines": lines, "unanswered": unanswered,
            "me": next.raw["me"], "repos": next.raw["repos"].as_array().map_or(0, Vec::len),
        }),
    )
}

/// The Settings page: its document, its context and the template it fills.
pub(crate) struct SettingsPage<'a> {
    pages: &'a Pages,
}

impl<'a> SettingsPage<'a> {
    pub(crate) fn new(pages: &'a Pages) -> Self {
        Self { pages }
    }

    fn section_is_open(&self, section: &Section) -> bool {
        store::open(&self.pages.state_dir.db())
            .ok()
            .and_then(|db| Memory::on(&db).get(&fold_key(section)).ok().flatten())
            .is_some_and(|value| value == "open")
    }

    /// The document as saved: Err says why config.json does not read.
    pub(crate) fn doc(&self) -> Result<Doc, Error> {
        let raw = ConfigFile::of(&self.pages.state_dir)
            .read_raw()?
            .map_or_else(|| json!({}), |raw| ConfigFile::moved(&raw));
        Ok(Doc {
            raw,
            ui: self.pages.ui(),
        })
    }

    /// Where config.json is, with the home folder written as ~.
    fn config_path(&self) -> String {
        let path = self.pages.state_dir.config().display().to_string();
        match std::env::var("HOME") {
            Ok(home) if !home.is_empty() => path.replacen(&home, "~", 1),
            _ => path,
        }
    }

    fn context(&self, doc: Result<&Doc, &Error>, page: &Page) -> Value {
        let defaults = Defaults::page();
        let section = page.section;
        let shown = doc.map(|doc| {
            let (edited, _, _) = patched(doc, section, page.sent);
            let listed = ToolsSection::new(self.pages).data(section, page.sent);
            let claude = Claude::read();
            let custom = CustomIntervals::read(&self.pages.state_dir);
            let ask = Ask {
                doc,
                defaults: &defaults,
                connected: connected(doc),
                find: page.find,
                sent: page.sent,
                errors: page.errors,
                notes: page.notes,
                edited: &edited.raw,
                tools: &listed,
                claude: &claude,
                custom: &custom,
            };
            view::build(section.key, &ask)
        });
        let (first, advanced, forced, changed, strays) = match &shown {
            Ok(view) => (
                view.first.clone(),
                view.advanced.clone(),
                view.forced_open,
                view.changed,
                view.strays.clone(),
            ),
            Err(_) => (vec![], vec![], false, 0, vec![]),
        };
        let (rule_rows, grid) = shown.as_ref().map_or((vec![], Value::Null), |view| {
            (view.rule_rows.clone(), view.grid.clone())
        });
        let nav: Vec<Value> = SECTIONS
            .iter()
            .map(|s| {
                let hits = doc.map_or(0, |doc| view::hits(s.key, page.find, connected(doc)));
                json!({"key": s.key, "label": s.label, "hits": hits, "here": s.key == section.key})
            })
            .collect();
        let can_undo = Undo::of(&self.pages.state_dir).preview()["changes"]
            .as_array()
            .is_some_and(|c| !c.is_empty());
        json!({
            "section": {"key": section.key, "label": section.label, "about": section.about, "doc": section.doc()},
            "sections": nav, "find": page.find, "find_q": encode(page.find),
            "first": first, "advanced": advanced, "open": forced || self.section_is_open(section),
            "broken": doc.err().map(ToString::to_string), "changed": changed, "undo": can_undo || doc.is_err(), "note": page.note,
            "strays": strays, "unanswered": unanswered(page.notes), "rules": fields::page().to_string(), "rule_rows": rule_rows, "grid": grid, "picked": true, "config_path": self.config_path(),
            "sure": doc.map_or(Value::Null, |doc| Sure::question(doc, &defaults, page.sent)),
        })
    }

    pub(crate) fn shown(&self, template: &str, page: &Page) -> Response {
        let doc = self.doc();
        let context = self.context(doc.as_ref(), page);
        self.pages.html(template, context)
    }

    /// The custom intervals the save holds go in the page's memory. A failed write loses only the list entry: the config is
    /// saved already.
    fn remember_intervals(&self, section: &Section, saved: &Value) {
        let mut custom = CustomIntervals::read(&self.pages.state_dir);
        if custom.keep_saved(section.key, saved) {
            let _ = custom.save(&self.pages.state_dir);
        }
    }
}
