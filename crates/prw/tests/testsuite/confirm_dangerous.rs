//! Every dangerous action asks first (the maintainer, 2026-11-06 10:13: "all dangerous actions should have a confirmation
//! dialog"; his picks at 10:27): End it on the Sessions sheet, Stop on a My tickets row, Auto-merge and Auto-rebase turned
//! on, × on Your instructions, Uninstall PR Watch, Delete a preset. Each runs in headless Chrome against the real server
//! (`common/browser.rs`): the press shows the question, Cancel sends nothing, the red button sends. A last test holds the
//! rule: a `danger` button in `dashboard/ui` is bound to an ask.
use crate::common;

use std::fs;
use std::path::{Path, PathBuf};

use common::browser;
use common::server::Server;
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}]}"#;

fn started() -> (Sandbox, Server) {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let server = Server::start(&s, &[]);
    (s, server)
}

/// The dashboard's question, as the page shows it: its words, whether it is open, the button that has the focus.
const DIALOG: &str = r#"
  const asked = () => ({open: document.getElementById('dialog').classList.contains('open'),
    title: document.getElementById('dlgTitle').textContent, sub: document.getElementById('dlgSub').textContent,
    buttons: [...document.querySelectorAll('#dlgFoot button')].map(b => [b.textContent, b.classList.contains('danger')]),
    focus: document.activeElement.textContent});
"#;

#[test]
fn end_it_on_the_sessions_sheet_asks_first() {
    let (_s, server) = started();
    let rogue = json!({"repo": "api", "pr": 12, "job": "", "model": "", "head": null, "startedAt": "2026-10-06T14:41:00Z",
        "endedAt": null, "why": "", "state": "running", "until": null, "rogue": "no record holds it", "own": "", "actions": null,
        "units": null, "tmux": "review-api-12", "id": "review-api-12", "session": "s-1",
        "can": {"term": false, "end": null, "export": false, "endIt": true}});
    let sheet = json!({"rows": [rogue], "page": 1, "pages": 1, "live": 0, "rogue": 1, "path": ""});
    let script = format!(
        r#"{DIALOG}
  const SHEET = {sheet}, posts = [], real = window.fetch.bind(window);
  window.fetch = async (url, options = {{}}) => {{
    const path = String(url).split('?')[0];
    if (options.method === 'POST' && path.endsWith('/api/action')) {{ posts.push(JSON.parse(options.body)); return Response.json({{ok: true, message: 'ended'}}); }}
    if (path.endsWith('/api/sessions')) return Response.json(SHEET);
    return real(url, options);
  }};
  sessionSheet.open();
  for (let i = 0; i < 100 && !document.querySelector('.srow'); i++) await sleep(50);
  const endIt = () => [...document.querySelectorAll('.srow button')].find(b => b.textContent === 'End it');
  const out = {{}};
  endIt().click(); await sleep(50);
  out.asked = asked(); out.postsWhileAsking = posts.length;
  document.getElementById('dlgB0').click(); await sleep(50);
  out.afterCancel = [posts.length, asked().open];
  endIt().click(); await sleep(50);
  document.getElementById('dlgB1').click(); await sleep(100);
  out.afterYes = posts;
  return out;"#
    );
    let Some(got) = browser::run(&server, "/", &script) else {
        return;
    };
    let asked = &got["asked"];
    assert_eq!(asked["open"], true, "End it asks: {got}");
    assert!(
        asked["title"].as_str().unwrap().starts_with("End "),
        "{got}"
    );
    let sub = asked["sub"].as_str().unwrap();
    assert!(
        sub.contains("cannot be undone"),
        "it says it cannot be undone: {got}"
    );
    assert_eq!(
        asked["buttons"],
        json!([["Cancel", false], ["End it", true]]),
        "{got}"
    );
    assert_eq!(asked["focus"], "Cancel", "{got}");
    assert_eq!(
        got["postsWhileAsking"], 0,
        "nothing sent before the yes: {got}"
    );
    assert_eq!(
        got["afterCancel"],
        json!([0, false]),
        "Cancel sends nothing: {got}"
    );
    assert_eq!(
        got["afterYes"],
        json!([{"action": "end-rogue", "tmux": "review-api-12"}]),
        "{got}"
    );
}

#[test]
fn stop_on_a_my_tickets_row_asks_first_like_the_my_prs_card() {
    let (_s, server) = started();
    let later =
        common::browser::body_of(server.api("GET", "/api/later?name=mytickets", &json!({})));
    let script = format!(
        r#"{DIALOG}
  const LATER = {later}, real = window.fetch.bind(window);
  window.fetch = async (url, options = {{}}) => String(url).split('?')[0].endsWith('/api/later') ? Response.json(LATER) : real(url, options);
  await later('mytickets');
  const el = document.createElement('div'); document.body.append(el);
  const acts = [];
  ticketCard.draw(el, {{c: ticketCard.samples.building, r: {{key: 'API-191', url: '#', button: null}},
    readComments: () => Promise.resolve({{ok: true, rows: []}}), onAct: (act) => acts.push(act)}});
  await sleep(100);
  const stop = () => [...el.querySelectorAll('button')].find(b => b.textContent === 'Stop');
  const out = {{}};
  stop().click(); await sleep(50);
  out.asked = asked(); out.actsWhileAsking = acts.length;
  document.getElementById('dlgB0').click(); await sleep(50);
  out.afterCancel = acts.length;
  stop().click(); await sleep(50);
  document.getElementById('dlgB1').click(); await sleep(50);
  out.afterYes = acts;
  return out;"#
    );
    let Some(got) = browser::run(&server, "/", &script) else {
        return;
    };
    let asked = &got["asked"];
    assert_eq!(asked["open"], true, "Stop asks: {got}");
    assert_eq!(
        asked["title"], "Stop the session on API-191?",
        "the My PRs card's words: {got}"
    );
    assert_eq!(
        asked["sub"], "Its session ends. Its PRs stay open.",
        "{got}"
    );
    assert_eq!(
        asked["buttons"],
        json!([["Cancel", false], ["Stop", true]]),
        "{got}"
    );
    assert_eq!(asked["focus"], "Cancel", "{got}");
    assert_eq!(got["actsWhileAsking"], 0, "{got}");
    assert_eq!(got["afterCancel"], 0, "Cancel stops nothing: {got}");
    assert_eq!(got["afterYes"], json!(["stop"]), "{got}");
}

#[test]
fn auto_merge_and_auto_rebase_ask_when_turned_on_and_never_when_turned_off() {
    let (_s, server) = started();
    let script = format!(
        r#"{DIALOG}
  state = {{autoMerge: {{on: false}}, autoRebase: {{on: false}}, autoFix: {{on: false}}}};
  const calls = [];
  act = async (action, control, extra, early) => {{ calls.push(action); if (early) early(); }};
  const box = name => {{ const input = document.createElement('input'); input.type = 'checkbox'; input.dataset.switch = name; document.body.append(input); return input; }};
  const merge = box('auto-merge'), rebase = box('auto-rebase'), fix = box('auto-fix');
  mineSwitches.bind();
  const out = {{}};
  const settle = () => sleep(50);
  // on: the question first; Cancel puts the box back and sends nothing
  merge.click(); await settle();
  out.mergeAsked = asked(); out.mergeCallsWhileAsking = calls.length;
  document.getElementById('dlgB0').click(); await settle();
  out.mergeAfterCancel = [calls.length, merge.checked];
  merge.click(); await settle();
  document.getElementById('dlgB1').click(); await settle();
  out.mergeAfterYes = [calls.slice(), merge.checked];
  // off: no question
  merge.click(); await settle();
  out.mergeOff = [calls.slice(), asked().open, merge.checked];
  rebase.click(); await settle();
  out.rebaseAsked = asked(); out.rebaseCallsWhileAsking = calls.length;
  document.getElementById('dlgB0').click(); await settle();
  out.rebaseAfterCancel = [calls.length, rebase.checked];
  rebase.click(); await settle();
  document.getElementById('dlgB1').click(); await settle();
  out.rebaseAfterYes = [calls.slice(), rebase.checked];
  // a switch that sends nothing by itself turns on with no question
  fix.click(); await settle();
  out.fix = [calls.slice(), asked().open];
  return out;"#
    );
    let Some(got) = browser::run(&server, "/", &script) else {
        return;
    };
    let merge = &got["mergeAsked"];
    assert_eq!(merge["open"], true, "Auto-merge on asks: {got}");
    assert_eq!(
        merge["title"], "Merge your approved PRs by itself?",
        "{got}"
    );
    assert!(
        merge["sub"].as_str().unwrap().contains("cannot be undone"),
        "a merge cannot be taken back, and it says so: {got}"
    );
    assert_eq!(merge["focus"], "Cancel", "{got}");
    assert_eq!(got["mergeCallsWhileAsking"], 0, "{got}");
    assert_eq!(got["mergeAfterCancel"], json!([0, false]), "{got}");
    assert_eq!(
        got["mergeAfterYes"],
        json!([["auto-merge-on"], true]),
        "{got}"
    );
    assert_eq!(
        got["mergeOff"],
        json!([["auto-merge-on", "auto-merge-off"], false, false]),
        "turning off needs none: {got}"
    );
    let rebase = &got["rebaseAsked"];
    assert_eq!(rebase["open"], true, "Auto-rebase on asks: {got}");
    assert_eq!(rebase["title"], "Rebase your PRs by itself?", "{got}");
    assert!(
        rebase["sub"].as_str().unwrap().contains("force-push"),
        "{got}"
    );
    assert_eq!(got["rebaseCallsWhileAsking"], 2, "{got}");
    assert_eq!(got["rebaseAfterCancel"], json!([2, false]), "{got}");
    assert_eq!(
        got["rebaseAfterYes"],
        json!([["auto-merge-on", "auto-merge-off", "auto-rebase-on"], true]),
        "{got}"
    );
    assert_eq!(
        got["fix"],
        json!([
            [
                "auto-merge-on",
                "auto-merge-off",
                "auto-rebase-on",
                "auto-fix-on"
            ],
            false
        ]),
        "a switch that sends nothing by itself needs no question: {got}"
    );
}

/// Records the requests htmx would send (its last look at one, before the page's origin refuses it) and shows the
/// settings dialog now open.
const SETTINGS: &str = r#"
  const sent = [];
  document.addEventListener('htmx:configRequest', e => {
    e.preventDefault();
    sent.push(e.detail.verb.toUpperCase() + ' ' + String(e.detail.path).split('?')[0] + ' ' + JSON.stringify(e.detail.parameters));
  });
  const dialog = () => document.querySelector('dialog[open]');
  const said = () => { const d = dialog(); return d && {id: d.id, title: d.querySelector('.dtitle').textContent, sub: d.querySelector('.dsub').textContent,
    buttons: [...d.querySelectorAll('.dbtns button')].map(b => [b.textContent, b.classList.contains('danger')]), focus: document.activeElement.textContent}; };
  // each step waits for what it causes, not a fixed time: under load the page answers late
  const until = async (done) => { for (let i = 0; i < 100 && !done(); i++) await sleep(30); };
  const press = async el => { el.click(); await until(dialog); };
  const cancel = async () => { dialog().querySelector('[data-ask-no], [data-close]').click(); await until(() => !dialog()); await sleep(60); };
  const yes = async () => { const n = sent.length; dialog().querySelector('button.danger').click(); await until(() => sent.length > n); };
"#;

#[test]
fn uninstall_is_one_press_and_a_dialog_with_keep_my_settings_in_it() {
    let (_s, server) = started();
    let page = server.page("/settings/reviews").body;
    assert!(
        !page.contains("<details class=\"uninstall\""),
        "no fold: one press and the dialog replace the two presses: {page}"
    );
    let script = format!(
        r#"{SETTINGS}
  const out = {{}};
  const button = document.getElementById('cfgUninstall');
  out.visible = !!button && button.offsetParent !== null;
  await press(button);
  out.asked = said();
  out.keep = !!dialog() && dialog().querySelector('input[type=checkbox][name=keep]').checked;
  out.sentWhileAsking = sent.length;
  out.lines = [...dialog().querySelectorAll('li')].map(li => li.textContent);
  await cancel();
  out.afterCancel = [sent.length, !!dialog()];
  await press(button);
  dialog().querySelector('input[type=checkbox][name=keep]').click();
  await yes();
  out.afterYes = sent;
  return out;"#
    );
    let Some(got) = browser::run(&server, "/settings/reviews", &script) else {
        return;
    };
    assert_eq!(
        got["visible"], true,
        "the red button is in the frame: {got}"
    );
    let asked = &got["asked"];
    assert_eq!(asked["id"], "uninstall-dialog", "{got}");
    assert_eq!(asked["title"], "Uninstall PR Watch?", "{got}");
    assert!(
        asked["sub"]
            .as_str()
            .unwrap()
            .contains("Nothing of it keeps running"),
        "{got}"
    );
    assert_eq!(
        asked["buttons"],
        json!([["Cancel", false], ["Uninstall", true]]),
        "{got}"
    );
    assert_eq!(asked["focus"], "Cancel", "{got}");
    assert_eq!(
        got["keep"], true,
        "Keep my settings is ticked at first: {got}"
    );
    let lines = got["lines"].to_string();
    for words in [
        "The watcher, the review sessions and the dashboard stop.",
        "the skill links, the session hook and the login item are removed.",
        "Your ticket notes and review records stay.",
    ] {
        assert!(
            lines.contains(words),
            "the old dialog's words {words:?}: {got}"
        );
    }
    assert_eq!(got["sentWhileAsking"], 0, "{got}");
    assert_eq!(
        got["afterCancel"],
        json!([0, false]),
        "Cancel sends nothing: {got}"
    );
    let sent = got["afterYes"].as_array().unwrap();
    assert_eq!(sent.len(), 1, "{got}");
    let sent = sent[0].as_str().unwrap();
    assert!(sent.starts_with("POST /settings/uninstall "), "{got}");
    assert!(
        sent.ends_with(r#"{"keep":"0"}"#),
        "Keep my settings unticked sends keep=0, not 1: {got}"
    );
}

#[test]
fn the_x_on_your_instructions_asks_what_goes_and_a_delete_of_a_preset_uses_the_pages_dialog() {
    let (_s, server) = started();
    // a text instruction, and a preset of yours
    let saved = server.form(
        "/settings/claude/instructions/save",
        &[
            ("i_id", ""),
            ("i_kind", "text"),
            ("i_where", ""),
            ("i_value", "Prefer records."),
        ],
    );
    assert_eq!(saved.code, 200, "{}", saved.body);
    let preset = json!({"title": "Billing", "host": "github.com", "jira_team": "",
        "repos": [{"repo": "acme/billing", "name": "billing", "auto_review": true, "evidence": ""}]});
    let made = server.api(
        "POST",
        "/api/presets/save",
        &json!({"title": "", "preset": preset}),
    );
    assert_eq!(made.json()["ok"], true, "{}", made.body);
    // without the dev server's live-reload script, which ends the test script's string
    let presets = browser::body_of(server.page("/settings/repos/presets"));
    let presets = presets.split("<script").next().unwrap().to_string();
    assert!(
        presets.contains("Billing") && presets.contains(">Delete<"),
        "{presets}"
    );
    let script = format!(
        r#"{SETTINGS}
  const holder = document.createElement('div'); holder.innerHTML = {presets}; document.body.append(holder);
  htmx.process(holder);
  const out = {{}};
  const x = document.querySelector('#instructions-box .xmark');
  await press(x);
  out.xAsked = said(); out.xSentWhileAsking = sent.length;
  await cancel();
  out.xAfterCancel = [sent.length, !!dialog()];
  await press(x); await yes();
  out.xAfterYes = sent.slice();
  const del = [...document.querySelectorAll('#presets-box button.danger')].find(b => b.textContent === 'Delete');
  await press(del);
  out.deleteAsked = said(); out.deleteSent = sent.length;
  await cancel();
  out.deleteAfterCancel = sent.length;
  await press(del); await yes();
  out.deleteAfterYes = sent.slice(out.deleteAfterCancel);
  return out;"#,
        presets = serde_json::to_string(&presets).unwrap(),
    );
    let Some(got) = browser::run(&server, "/settings/claude", &script) else {
        return;
    };
    let x = &got["xAsked"];
    assert_eq!(
        x["id"], "ask-dialog",
        "the page's own dialog, not the system's: {got}"
    );
    assert_eq!(x["title"], "Remove this instruction?", "{got}");
    assert!(
        x["sub"].as_str().unwrap().contains("text file is deleted")
            && x["sub"].as_str().unwrap().contains("cannot be undone"),
        "a text one says its file is deleted, and that it cannot be undone: {got}"
    );
    assert_eq!(
        x["buttons"],
        json!([["Cancel", false], ["Remove", true]]),
        "{got}"
    );
    assert_eq!(x["focus"], "Cancel", "{got}");
    assert_eq!(got["xSentWhileAsking"], 0, "{got}");
    assert_eq!(got["xAfterCancel"], json!([0, false]), "{got}");
    let sent = got["xAfterYes"].to_string();
    assert!(
        sent.contains("POST /settings/claude/instructions/remove") && sent.contains("i_id"),
        "{got}"
    );
    let delete = &got["deleteAsked"];
    assert_eq!(
        delete["id"], "ask-dialog",
        "hx-confirm is swapped for the sheet: {got}"
    );
    assert_eq!(delete["title"], "Delete Billing?", "{got}");
    assert!(
        delete["sub"].as_str().unwrap().contains("cannot be undone"),
        "{got}"
    );
    assert_eq!(
        delete["buttons"],
        json!([["Cancel", false], ["Delete", true]]),
        "{got}"
    );
    assert_eq!(
        got["deleteSent"], 1,
        "only the instruction's remove so far: {got}"
    );
    assert_eq!(got["deleteAfterCancel"], 1, "{got}");
    let after = got["deleteAfterYes"].to_string();
    assert!(
        after.contains("POST /settings/repos/presets/delete") && after.contains("Billing"),
        "{got}"
    );
}

/// Settings sends nothing before Save, so its question comes at Save: the check as you type puts it on the Save button
/// when the form turns Auto-merge or Auto-rebase on (`crates/features/pages/src/sure.rs`).
#[test]
fn saving_settings_with_auto_merge_or_auto_rebase_turned_on_asks_first() {
    let (_s, server) = started();
    let check = |sent: &[(&str, &str)]| server.form("/settings/automation/check", sent).body;
    let merge = check(&[("auto_merge.on", "1")]);
    assert!(
        merge.contains(r#"hx-confirm="Merge your approved PRs by itself?""#),
        "{merge}"
    );
    // Auto-fix is on by default: turning it off is a change, so Save is there
    let off = check(&[("auto_merge.on", "0"), ("auto_fix.on", "0")]);
    assert!(
        off.contains(r#"id="save-automation""#) && !off.contains("hx-confirm"),
        "nothing turned on asks nothing: {off}"
    );
    let rebase = check(&[("auto_rebase.on", "1")]);
    assert!(
        rebase.contains(r#"hx-confirm="Rebase your PRs by itself?""#),
        "{rebase}"
    );
    let both = check(&[("auto_merge.on", "1"), ("auto_rebase.on", "1")]);
    assert!(
        both.contains(r#"hx-confirm="Rebase and merge your PRs by itself?""#),
        "{both}"
    );
    // the dashboard's same switches ask with the same words
    let dashboard =
        fs::read_to_string(repo().join("dashboard/ui/mineswitches/mineswitches.js")).unwrap();
    for (title, sub, body) in [
        ("Merge your approved PRs by itself?", "Each later check merges a PR of yours that is approved and green. A merge cannot be undone. Off stops more.", &merge),
        ("Rebase your PRs by itself?", "Each later check rebases a PR of yours that is behind and force-pushes it. CI reruns and approvals may drop. Off stops more.", &rebase),
    ] {
        for words in [title, sub] {
            assert!(dashboard.contains(words), "mineswitches.js: {words}");
            assert!(body.contains(words), "Settings: {words}");
        }
    }
    {
        let on = Sandbox::new(PRW);
        on.config(r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}], "auto_merge": {"on": true}}"#);
        let server = Server::start(&on, &[]);
        let kept = server
            .form(
                "/settings/automation/check",
                &[("auto_merge.on", "1"), ("auto_fix.on", "0")],
            )
            .body;
        assert!(
            kept.contains(r#"id="save-automation""#) && !kept.contains("hx-confirm"),
            "a switch that was on already asks nothing: {kept}"
        );
    }
    let script = format!(
        r#"{SETTINGS}
  const holder = document.createElement('div'); holder.innerHTML = {merge}; document.body.append(holder);
  htmx.process(holder);
  const save = holder.querySelector('#save-automation');
  const out = {{}};
  await press(save);
  out.asked = said(); out.sentWhileAsking = sent.length;
  await cancel();
  out.afterCancel = [sent.length, !!dialog()];
  await press(save); await yes();
  out.afterYes = sent.slice();
  return out;"#,
        merge = serde_json::to_string(&merge).unwrap(),
    );
    let Some(got) = browser::run(&server, "/settings/automation", &script) else {
        return;
    };
    let asked = &got["asked"];
    assert_eq!(asked["id"], "ask-dialog", "{got}");
    assert_eq!(
        asked["title"], "Merge your approved PRs by itself?",
        "{got}"
    );
    assert!(
        asked["sub"].as_str().unwrap().contains("cannot be undone"),
        "{got}"
    );
    assert_eq!(
        asked["buttons"],
        json!([["Cancel", false], ["Save", true]]),
        "{got}"
    );
    assert_eq!(asked["focus"], "Cancel", "{got}");
    assert_eq!(got["sentWhileAsking"], 0, "{got}");
    assert_eq!(got["afterCancel"], json!([0, false]), "{got}");
    let sent = got["afterYes"].as_array().unwrap();
    assert_eq!(sent.len(), 1, "{got}");
    assert!(
        sent[0]
            .as_str()
            .unwrap()
            .starts_with("POST /settings/automation/save"),
        "{got}"
    );
}

/// The Save press does not wait for the check as you type, so the button may hold no question yet: the server asks then.
#[test]
fn a_save_that_turns_auto_merge_on_with_no_answer_saves_nothing_and_asks() {
    let (s, server) = started();
    // what Save's check of the config asks GitHub
    s.world(
        &json!({"answers": [
            {"args": ["api", "user"], "stdout": "me\n"},
            {"args": ["api", "repos/acme/api"], "stdout": "{\"n\": \"acme/api\"}"},
        ]})
        .to_string(),
    );
    let config = || fs::read_to_string(s.state().join("config.json")).unwrap();
    let saved = server.form("/settings/automation/save", &[("auto_merge.on", "1")]);
    assert!(
        saved
            .body
            .contains(r#"hx-confirm="Merge your approved PRs by itself?""#),
        "{}",
        saved.body
    );
    assert!(!config().contains("auto_merge"), "{}", config());
    let agreed = server.form(
        "/settings/automation/save",
        &[("auto_merge.on", "1"), ("sure", "1")],
    );
    assert!(agreed.body.contains("Saved."), "{}", agreed.body);
    let kept: serde_json::Value = serde_json::from_str(&config()).unwrap();
    assert_eq!(kept["auto_merge"]["on"], true, "{kept}");
}

/// "Save changes?" on leaving: its Save presses the page's Save. When that asks its own question, the leave question
/// closes and the page stays, whatever the answer (`crates/features/pages/static/dialogs.js`).
#[test]
fn save_in_the_leave_question_gives_way_to_the_question_of_save() {
    let (_s, server) = started();
    // the form's answer to Auto-merge ticked: its Save holds the question. No request leaves the page (`SETTINGS`).
    let checked = server
        .form("/settings/automation/check", &[("auto_merge.on", "1")])
        .body;
    let script = format!(
        r#"{SETTINGS}
  const holder = document.createElement('div'); holder.innerHTML = {checked}; document.querySelector('main').append(holder);
  htmx.process(holder);
  const leave = document.getElementById('leave-dialog'), ask = document.getElementById('ask-dialog');
  const out = {{}};
  document.querySelector('main input[type=checkbox][name="auto_merge.on"]').click();
  document.querySelector('a[data-sec="general"]').click();
  await until(() => leave.open);
  out.leaveAsked = leave.open;
  leave.querySelector('[data-leave-save]').click();
  await until(() => ask.open);
  out.question = [ask.open, ask.querySelector('.dtitle').textContent, leave.open];
  out.saves = sent.filter(line => line.includes('/save')).length;
  return out;"#,
        checked = serde_json::to_string(&checked).unwrap(),
    );
    let Some(got) = browser::run(&server, "/settings/automation", &script) else {
        return;
    };
    assert_eq!(got["leaveAsked"], true, "{got}");
    assert_eq!(
        got["question"],
        json!([true, "Merge your approved PRs by itself?", false]),
        "Save's question is open and the leave question is closed: {got}"
    );
    assert_eq!(got["saves"], 0, "nothing is saved before the answer: {got}");
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn scripts(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        if path.is_dir() {
            scripts(&path, found);
        } else if path.extension().is_some_and(|e| e == "js") {
            found.push(path);
        }
    }
}

/// A file of `dashboard/ui` that draws a button with the class `danger` (not a dialog's `danger: true`, not
/// `dangerouslySetInnerHTML`).
fn draws_a_danger_button(text: &str) -> bool {
    text.lines()
        .filter(|line| !line.trim_start().starts_with("//"))
        .any(|line| {
            line.match_indices("danger").any(|(at, _)| {
                let (before, after) = (&line[..at], &line[at + 6..]);
                let class = before
                    .rfind("class=")
                    .is_some_and(|c| !before[c..].contains('>'))
                    || before.trim_end().ends_with("\"linkbtn")
                    || before.ends_with(' ') && before.contains("\"linkbtn");
                class && !after.starts_with(':') && !after.starts_with("ously")
            })
        })
}

/// Where a file's danger buttons are bound to their ask when it is not the file itself (checked: that file asks).
const BOUND_ELSEWHERE: &[(&str, &str)] = &[
    // the card's Stop is bound by groupCard.bind, which asks "Stop the session on KEY?" first
    ("ui/minecard/minecard.js", "ui/groupcard/groupcard.js"),
    // the power button asks "Shut down?" in the page
    ("ui/shell/shell.js", "index.html"),
];

#[test]
fn every_danger_button_in_the_page_is_bound_to_an_ask() {
    let mut files = vec![];
    scripts(&repo().join("dashboard/ui"), &mut files);
    let asks = |text: &str| {
        text.contains("await ask(") || text.contains("= ask(") || text.contains("return ask(")
    };
    let mut checked = 0;
    for file in files {
        let name = file
            .strip_prefix(repo().join("dashboard"))
            .unwrap()
            .to_string_lossy()
            .to_string();
        let text = fs::read_to_string(&file).unwrap();
        if !draws_a_danger_button(&text) {
            continue;
        }
        checked += 1;
        let binder = BOUND_ELSEWHERE
            .iter()
            .find(|(from, _)| *from == name)
            .map(|(_, to)| *to);
        let holder = binder.map_or(text.clone(), |to| {
            fs::read_to_string(repo().join("dashboard").join(to)).unwrap()
        });
        assert!(
            asks(&holder) || holder.contains("groupCard.askStop("),
            "{name} draws a danger button and nothing {} asks first",
            binder.map_or("in it".to_string(), |to| format!("in {to}"))
        );
    }
    assert!(
        checked >= 6,
        "the guard found only {checked} files with a danger button"
    );
}
