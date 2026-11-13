mod confirm_dangerous {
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
        let sheet =
            json!({"rows": [rogue], "page": 1, "pages": 1, "live": 0, "rogue": 1, "path": ""});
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
}

mod gallery {
    //! The render test and the box test of the parts catalogue (`/gallery`): run by the tests job (`--run-ignored only`).
    use crate::common;

    use std::collections::BTreeMap;
    use std::fs;
    use std::path::{Path, PathBuf};

    use common::server::Server;
    use common::PRW;
    use regex::Regex;
    use testkit::Sandbox;

    fn root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    /// The page check of every drawn part (`.gdraw`): a cut text, a colour under 4.5 against the one under it (3 for bold
    /// text from 18.66 px, as WCAG's large text), the first solid background with each see-through one laid over it. A
    /// moved box (a transform) is measured where it sits, a drawn line (empty, aria-hidden, out of the flow) is left out,
    /// a text cut with "…" on purpose is not a cut. A control that is off is asked no contrast.
    const PROBLEMS: &str = r#"
  const scope = '.gdraw';
  const unmoved = document.head.appendChild(document.createElement('style'));
  unmoved.textContent = scope + ' * { transform: none !important; } ' + scope + ' [data-unmeasured] { display: none !important; }';
  const lines = [...document.querySelectorAll(scope + ' *')].filter(el => el.matches('[aria-hidden="true"]:empty') && getComputedStyle(el).position === 'absolute');
  lines.forEach(el => { el.dataset.unmeasured = ''; });
  const found = [...document.querySelectorAll('.gerror')].map(el => 'error: ' + el.textContent.trim().slice(0, 120));
  const rgb = text => { const p = (text.match(/[\d.]+/g) || []).map(Number);
return text.startsWith('color(srgb') ? p.slice(0, 3).map(v => v * 255).concat(p.slice(3)) : p; };
  const lum = ([r, g, b]) => [r, g, b].map(v => (v /= 255) <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4)
.reduce((sum, v, i) => sum + v * [0.2126, 0.7152, 0.0722][i], 0);
  const laid = (base, tints) => tints.reduceRight((low, top) => low.map((v, i) => top[i] * top[3] + v * (1 - top[3])), base);
  const under = el => { const tints = [];
for (; el; el = el.parentElement) { const style = getComputedStyle(el), c = rgb(style.backgroundColor);
  if (c.length === 3 || c[3] >= 1) return laid(c.slice(0, 3), tints);
  const stop = style.backgroundImage.match(/rgba?\([^)]*\)/);
  if (c[3] > 0) tints.push(c);
  if (stop) return laid(rgb(stop[0]).slice(0, 3), tints); }
return laid([255, 255, 255], tints); };
  const named = el => el.className + ' ' + el.textContent.trim().slice(0, 40);
  try {
for (const draw of document.querySelectorAll(scope)) {
  const cell = draw.closest('.gcell'), where = cell.closest('section').dataset.part + ' · ' + cell.dataset.state;
  for (const el of draw.querySelectorAll('*')) {
    const style = getComputedStyle(el);
    if (style.display !== 'inline' && el.clientWidth > 0 && el.scrollWidth > el.clientWidth + 1 && style.textOverflow !== 'ellipsis')
      found.push(where + ': cut: ' + named(el));
    const text = [...el.childNodes].some(n => n.nodeType === 3 && n.textContent.trim());
    if (!text || style.visibility === 'hidden' || el.disabled) continue;
    const [a, b] = [lum(rgb(style.color)), lum(under(el))].sort((x, y) => y - x), ratio = (a + 0.05) / (b + 0.05);
    const large = parseFloat(style.fontSize) >= 18.66 && Number(style.fontWeight) >= 700;
    if (ratio < (large ? 3 : 4.5)) found.push(where + ': contrast ' + ratio.toFixed(2) + ': ' + el.textContent.trim().slice(0, 40));
  }
}
  } finally { unmoved.remove(); lines.forEach(el => { delete el.dataset.unmeasured; }); }
  return {cells: document.querySelectorAll(scope).length, errors: window.__errors || [], found};
"#;

    /// Before a theme is painted: no transition or animation, or the colours are read half-way from the theme the page loaded in.
    const STILL: &str = "document.head.append(Object.assign(document.createElement('style'), {textContent: '*, *::before, *::after { transition: none !important; animation: none !important; }'}));";

    /// The ids of the themes (every family and mode, the Autos too) in `dashboard/theme.js`.
    fn themes() -> Vec<String> {
        let source = fs::read_to_string(root().join("dashboard/theme.js")).unwrap();
        let list = source
            .split("const THEMES = [")
            .nth(1)
            .and_then(|rest| rest.split("\n];").next())
            .expect("THEMES in theme.js");
        let ids: Vec<String> = Regex::new(r#"\{id: "([a-z]+)", name:"#)
            .unwrap()
            .captures_iter(list)
            .map(|caught| caught[1].to_string())
            .collect();
        assert!(
            ids.len() > 3,
            "{} themes found: the reader is lost",
            ids.len()
        );
        ids
    }

    /// The headless shell of this Mac, found from the home folder. A Mac without one says so in a line: the tests job runs these
    /// tests with their output shown even when they pass (`--success-output`), so the line is in its log.
    fn headless_shell() -> Result<PathBuf, String> {
        let home = std::env::var("HOME").unwrap_or_default();
        let path = Path::new(&home).join(".cache/chrome-headless-shell/current");
        if path.is_file() {
            Ok(path)
        } else {
            Err(format!(
                "no headless shell at {}: the gallery's render test is skipped",
                path.display()
            ))
        }
    }

    #[test]
    #[ignore = "needs the headless shell: run it by hand or in the tests job"]
    fn the_gallery_renders_clean_in_every_theme() {
        let chrome = match headless_shell() {
            Ok(chrome) => chrome,
            Err(line) => {
                eprintln!("{line}");
                return;
            }
        };
        let s = Sandbox::new(PRW);
        s.config(r#"{"title": "Test"}"#);
        let server = Server::start(&s, &[]);
        // a problem is named once, with the themes that show it
        let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for theme in themes() {
            // the page is a local file, so its own address has no ?theme=: the script paints the theme as the page does
            let answer = common::browser::run_with(
                &chrome,
                &server,
                "/gallery",
                1240,
                &format!("{STILL}applyTheme('{theme}');{PROBLEMS}"),
            );
            if answer["cells"].as_u64().unwrap_or(0) == 0 {
                found
                    .entry("no part drawn".into())
                    .or_default()
                    .push(theme.clone());
            }
            let said = |key: &str| answer[key].as_array().cloned().unwrap_or_default();
            for problem in said("errors").into_iter().chain(said("found")) {
                let text = problem
                    .as_str()
                    .map_or_else(|| problem.to_string(), String::from);
                let themes = found.entry(text).or_default();
                if !themes.contains(&theme) {
                    themes.push(theme.clone());
                }
            }
        }
        let lines: Vec<String> = found
            .iter()
            .map(|(problem, themes)| format!("{problem} [{} themes]", themes.len()))
            .collect();
        assert!(
            found.is_empty(),
            "{} problems:\n{}",
            lines.len(),
            lines.join("\n")
        );
    }

    /// What is typed in a cell's box is what is drawn: a key taken out of the box is gone from the cell too.
    #[test]
    #[ignore = "needs the headless shell: run it by hand or in the tests job"]
    fn the_gallery_box_draws_what_is_typed_and_nothing_else() {
        let chrome = match headless_shell() {
            Ok(chrome) => chrome,
            Err(line) => {
                eprintln!("{line}");
                return;
            }
        };
        let s = Sandbox::new(PRW);
        s.config(r#"{"title": "Test"}"#);
        let server = Server::start(&s, &[]);
        let script = r#"
  const cell = document.querySelector('section[data-part="button-main"] .gcell[data-state="disabled"]'), box = cell.querySelector('textarea');
  const off = () => !!cell.querySelector('.gdraw button:disabled');
  const before = off(), typed = JSON.parse(box.value);
  delete typed.off;
  box.value = JSON.stringify(typed); box.dispatchEvent(new Event('input'));
  await sleep(50);
  const after = off();
  box.value = '{'; box.dispatchEvent(new Event('input'));
      return {before, after, invalid: box.getAttribute('aria-invalid'), kept: off()};
    "#;
        let answer =
            common::browser::run_with(&chrome, &server, "/gallery?only=button-main", 1240, script);
        assert_eq!(
            answer["before"], true,
            "the disabled fixture draws disabled: {answer}"
        );
        assert_eq!(
            answer["after"], false,
            "the key is out of the box, so out of the cell: {answer}"
        );
        assert_eq!(answer["invalid"], "true", "{answer}");
        assert_eq!(
            answer["kept"], false,
            "bad JSON keeps the last draw: {answer}"
        );
    }
}

mod handed_done_card {
    //! A handed change the fix session finished (`done` on the card) opens on the My PRs card without the page throwing:
    //! the card's `done` is `{did, pushed}` with `pushed` a flag, and the page reads it as one (ui/mineopen/mineopen.js;
    //! 2026-11-10 it read a sha and a time that are never sent: "h.done.pushed.slice is not a function").
    use crate::common;
    use crate::common::fixworld::{at, told, B};

    use common::server::Server;
    use serde_json::json;

    #[test]
    fn a_finished_handed_change_opens_on_the_card_and_says_it_is_pushed() {
        let w = told();
        assert_eq!(
            at(&w, B, &["change", "orders", "167", "use the new name"]).code,
            0
        );
        let run = at(
            &w,
            B,
            &["settled", "orders", "167", "h1", "no-code", "renamed it"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
        let server = Server::start(&w.s, &[("PRW_NOW", B)]);
        let pr = server.api("GET", "/api/status", &json!({})).json()["myPrs"][0].clone();
        let script = format!(
            "const PR = {pr};
        return mineGroups.BODIES.change(PR, {{item: PR.handed[0]}}, {{when: at => at}});"
        );
        let Some(got) = common::browser::run(&server, "/", &script) else {
            return;
        };
        let html = got
            .as_str()
            .unwrap_or_else(|| panic!("the page threw: {got}"));
        assert!(
            html.contains("done: renamed it") && html.contains("pushed"),
            "{html}"
        );
    }
}

mod my_prs_band {
    //! The My PRs band is drawn by `prw` (crates/features/cards/src/mineband.rs, `GET /my-prs`): its order, its counts,
    //! each card's row and whether it is open. A fold you pressed is kept in the page's small memory until the card's
    //! word changes. The page only adds the parts it still draws: mineband.js asks for the band and fills its places,
    //! minecard.js puts the opened card's parts under a row, and minerow.js lost the counts and sends a row's press.
    use crate::common;

    use common::ghworld::{node, open_prs};
    use common::server::Server;
    use common::ticketworld::T0;
    use common::PRW;
    use prw_cards::{mineband, minestate};
    use prw_core::clock;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const NOW: &str = "2026-11-02T10:00:00Z";

    /// A status with these entries of `myPrs` and `more` beside them, each entry with its state as `prw serve` adds it.
    fn status(prs: Value, more: Value) -> Value {
        std::env::set_var("PRW_ZONE_OFFSET_MINUTES", "0");
        let mut answer = more;
        answer["myPrs"] = prs;
        minestate::on_cards(&mut answer, now());
        answer
    }

    fn now() -> i64 {
        clock::parse(NOW).unwrap()
    }

    /// An entry of `myPrs`: `number` of orders, last moved at `active`, with `more` over it.
    fn pr(number: u64, active: &str, more: Value) -> Value {
        let mut pr = json!({"repo": "orders", "number": number, "title": format!("PR {number}"), "lines": 40,
        "url": format!("https://github.example/acme/orders/pull/{number}"), "activeAt": active});
        for (key, value) in more.as_object().unwrap() {
            pr[key] = value.clone();
        }
        pr
    }

    /// What makes an entry's review one of its head that left `findings`.
    fn reviewed(findings: Value) -> Value {
        json!({"current": true, "review": {"findings": findings, "reviewedAt": "2026-11-02T09:22:00Z"}})
    }

    fn band(answer: &Value) -> Value {
        mineband::band(answer, &|_| None, now())
    }

    fn keys(band: &Value) -> Vec<&str> {
        let cards = band["cards"].as_array().unwrap();
        cards
            .iter()
            .map(|card| card["key"].as_str().unwrap())
            .collect()
    }

    #[test]
    fn an_opened_card_carries_its_steps_and_a_folded_one_none() {
        let open = pr(1, "2026-11-02T09:00:00Z", reviewed(json!([{"id": "f1"}])));
        let clean = pr(2, "2026-11-02T08:00:00Z", reviewed(json!([])));
        let drawn = band(&status(json!([open, clean]), json!({})));
        let cards = drawn["cards"].as_array().unwrap();
        let names = |card: &Value| -> Vec<String> {
            let steps = card["steps"].as_array().unwrap();
            steps.iter().map(|step| step["name"].to_string()).collect()
        };
        assert_eq!(cards[0]["open"], true);
        assert_eq!(
            names(&cards[0]),
            ["\"Review\"", "\"Fix\"", "\"Push\"", "\"Merge\""]
        );
        assert_eq!(cards[1]["open"], false);
        assert_eq!(cards[1]["steps"], json!([]), "a folded card draws none");
    }

    /// The step bar template (`mine_steps.html`) written out for a card of `key` with the steps of `pr`.
    fn bar(pr: Value) -> String {
        let steps = prw_cards::minesteps::MineSteps::json(&pr, now());
        let file = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../features/pages/templates/mine_steps.html"
        );
        let mut env = minijinja::Environment::new();
        env.set_undefined_behavior(minijinja::UndefinedBehavior::Strict);
        env.add_template_owned("mine_steps.html", std::fs::read_to_string(file).unwrap())
            .unwrap();
        let card = json!({"key": "orders#12", "steps": steps});
        let template = env.get_template("mine_steps.html").unwrap();
        template.render(json!({ "card": card })).unwrap()
    }

    #[test]
    fn a_session_a_clock_and_a_push_are_drawn_where_the_page_fills_them() {
        let owner = json!({"kind": "on it", "since": "2026-11-02T09:57:00Z"});
        let mut working = pr(12, "2026-11-02T09:00:00Z", reviewed(json!([{"id": "f1"}])));
        working["thread"] = json!({"owners": {"f1": owner}});
        working["live"] = json!([{"fix": true, "busy": true, "now": "running tests",
            "nowSince": "2026-11-02T09:58:00Z"}]);
        let html = bar(working);
        for part in [
            r#"<div class="mstage run active""#,
            r#"<span class="mfact">0 of 1 · on it <span data-tick="2026-11-02T09:57:00Z">3 min</span></span>"#,
            r#"<span class="mdoing" title="running tests">running tests · <span data-tick="2026-11-02T09:58:00Z">2 min</span></span>"#,
        ] {
            assert!(html.contains(part), "{part} in {html}");
        }

        let told = json!({"state": "telling", "name": "API-12-orders", "session": "API-12-orders",
            "told": {"status": "delivered", "at": "2026-11-02T09:55:00Z"}});
        let told = pr(
            12,
            "2026-11-02T09:00:00Z",
            json!({
            "current": true, "review": {"findings": [{"id": "f1"}], "reviewedAt": "2026-11-02T09:22:00Z"},
            "thread": {"tell": told}}),
        );
        let html = bar(told);
        assert!(
            html.contains(r#"0 of 1 · with <button type="button" class="seslink" data-session-view="API-12-orders""#),
            "{html}"
        );
        assert!(
            html.contains(r#"<span class="slname">API-12</span></button></span>"#),
            "{html}"
        );

        let line = json!({"sha": "abcdef0123", "ids": ["f1", "f2"]});
        let pushed = pr(
            12,
            "2026-11-02T09:00:00Z",
            json!({
            "current": true, "head": "abcdef0123", "review": {"findings": [{"id": "f1", "mark": "done"}]},
            "fixPush": {"line": line}}),
        );
        let html = bar(pushed);
        for part in [
            r#"<span class="nb">· <span data-pushfix="orders#12"></span></span>"#,
            r#"<span class="mword"><span data-pushword="orders#12"></span></span>"#,
            r#"<div data-pushpanel="orders#12"></div>"#,
        ] {
            assert!(html.contains(part), "{part} in {html}");
        }
        assert!(!bar(pr(12, "2026-11-02T09:00:00Z", json!({}))).contains("data-pushpanel"));
    }

    #[test]
    fn the_band_puts_calls_first_then_rank_then_newest() {
        let call = json!({"calls": [{"key": "call:f2"}]});
        let open = reviewed(json!([{"id": "f1"}]));
        let prs = json!([
            pr(1, "2026-11-02T09:00:00Z", reviewed(json!([]))),
            pr(2, "2026-11-02T08:00:00Z", open.clone()),
            pr(3, "2026-11-02T07:00:00Z", call.clone()),
            pr(4, "2026-11-02T09:30:00Z", call),
            pr(5, "2026-11-02T09:50:00Z", open),
            pr(6, "2026-11-02T09:55:00Z", json!({"queued": {"place": 1}})),
        ]);
        let drawn = band(&status(prs.clone(), json!({})));
        assert_eq!(
            keys(&drawn),
            ["orders#4", "orders#3", "orders#5", "orders#2", "orders#6", "orders#1"],
            "your calls, newest first; then findings, the queue and the clean one"
        );
        assert_eq!(drawn["count"], 6);
        assert_eq!(
            drawn["counts"],
            json!([
                {"count": 2, "word": "need you", "strong": true},
                {"count": 1, "word": "queued", "strong": false},
                {"count": 2, "word": "not reviewed", "strong": false},
                {"count": 1, "word": "clean", "strong": false},
            ])
        );
        assert_eq!(drawn["writes"], false);
        let merging = band(&status(prs, json!({"autoMerge": {"on": true}})));
        assert_eq!(merging["writes"], true, "Auto-merge sends to GitHub");
        let none = band(&status(json!([]), json!({"autoRebase": {"on": true}})));
        assert_eq!(
            (&none["count"], &none["counts"], &none["writes"]),
            (&json!(0), &json!([]), &json!(true))
        );
    }

    #[test]
    fn a_card_opens_by_the_rule_until_a_press_and_again_when_its_word_changes() {
        let open = reviewed(json!([{"id": "f1"}]));
        let mut called = reviewed(json!([]));
        called["calls"] = json!([{"key": "call:f2"}]);
        let answer = status(
            json!([
                pr(1, "2026-11-02T09:00:00Z", reviewed(json!([]))),
                pr(2, "2026-11-02T08:00:00Z", open),
                pr(3, "2026-11-02T07:00:00Z", called),
            ]),
            json!({}),
        );
        let opens = |answer: &Value, kept: &dyn Fn(&str) -> Option<Value>| -> Vec<(String, bool)> {
            let drawn = mineband::band(answer, kept, now());
            let cards = drawn["cards"].as_array().unwrap();
            let open = |card: &Value| {
                (
                    card["key"].as_str().unwrap().to_string(),
                    card["open"] == true,
                )
            };
            cards.iter().map(open).collect()
        };
        let said = |key: &str, open: bool| (key.to_string(), open);
        assert_eq!(
            opens(&answer, &|_| None),
            [
                said("orders#3", true),
                said("orders#2", true),
                said("orders#1", false)
            ],
            "a call and what needs you are open, the rest folded"
        );

        let folded = mineband::fold(&answer, "orders#2", false).unwrap();
        assert_eq!(
            folded,
            json!({"open": false, "kind": "findings 1 finding needs"})
        );
        let opened = mineband::fold(&answer, "orders#1", true).unwrap();
        assert_eq!(opened, json!({"open": true, "kind": "clean Nothing found"}));
        assert_eq!(mineband::fold(&answer, "orders#9", true), None);
        let kept = |key: &str| match key {
            "orders#2" => Some(folded.clone()),
            "orders#1" => Some(opened.clone()),
            _ => None,
        };
        assert_eq!(
            opens(&answer, &kept),
            [
                said("orders#3", true),
                said("orders#2", false),
                said("orders#1", true)
            ],
            "your press is kept"
        );
        assert_eq!(
            mineband::band(&answer, &kept, now())["stale"],
            json!([]),
            "both still hold"
        );

        let other = |key: &str| {
            (key == "orders#2").then(|| json!({"open": false, "kind": "queued Queued"}))
        };
        assert_eq!(
            opens(&answer, &other)[1],
            said("orders#2", true),
            "kept for another word: the rule again"
        );
        assert_eq!(
            mineband::band(&answer, &other, now())["stale"],
            json!(["orders#2"]),
            "and that fold is to be forgotten: it must not come back with its word"
        );

        // the minutes an item is stuck are not a new word
        let stuck = |since: &str| {
            let mut late = reviewed(json!([{"id": "f1"}]));
            late["thread"] = json!({"owners": {"f1": {"kind": "stuck", "since": since}}});
            status(json!([pr(2, "2026-11-02T08:00:00Z", late)]), json!({}))
        };
        let (before, after) = (stuck("2026-11-02T09:40:00Z"), stuck("2026-11-02T09:30:00Z"));
        let kept = mineband::fold(&before, "orders#2", false).unwrap();
        assert_eq!(kept["kind"], "findings 1 finding needs");
        assert_eq!(
            opens(&after, &|_| Some(kept.clone())),
            [said("orders#2", false)]
        );
    }

    #[test]
    fn a_row_says_its_mark_its_fact_and_its_age() {
        let ready = |state: &str, kind: &str| json!({"line": {"state": state, "left": 2, "checks": true, "items": [{"kind": kind}]}, "missing": []});
        let mut clean = reviewed(json!([]));
        clean["ready"] = ready("not", "approval");
        clean["head"] = json!("abc1234def");
        let mark = json!({"who": "Lena", "what": "an answer", "link": "https://chat.example/1", "linkName": "Slack"});
        let mut yours = reviewed(json!([{"id": "f1"}]));
        yours["wait"] = json!({"mark": {"who": "you", "yours": true, "what": "ask QA"}});
        let prs = json!([
            pr(1, "2026-11-02T06:59:00Z", clean),
            pr(
                2,
                "2026-11-02T09:58:00Z",
                json!({"queued": {"place": 1, "pushes": true, "quietUntil": "2026-11-02T10:07:00Z"}})
            ),
            pr(3, "2026-11-02T09:00:00Z", json!({"wait": {"mark": mark}})),
            pr(
                4,
                "2026-11-02T09:00:00Z",
                json!({"background": {"phase": "reviewing", "startedAt": "2026-11-02T09:41:00Z"},
            "ready": ready("not", "reviewing"), "draft": true})
            ),
            pr(5, "2026-11-02T09:00:00Z", yours),
            pr(
                6,
                "",
                json!({"behindMain": {"branch": "main"}, "stale": true})
            ),
        ]);
        let answer = status(prs, json!({}));
        let drawn = band(&answer);
        let card = |number: u64| {
            let cards = drawn["cards"].as_array().unwrap();
            let found = cards.iter().find(|card| card["number"] == number);
            found.unwrap().clone()
        };
        let none = json!({"text": "", "link": null, "linkName": null, "ready": null, "left": null, "checks": false,
        "quiet": null});
        let fact = |more: Value| {
            let mut fact = none.clone();
            for (key, value) in more.as_object().unwrap() {
                fact[key] = value.clone();
            }
            fact
        };

        let one = card(1);
        assert_eq!(
            one,
            json!({"key": "orders#1", "id": "mine-orders-1", "repo": "orders", "number": 1, "title": "PR 1",
            "url": "https://github.example/acme/orders/pull/1", "lines": 40, "draft": false, "head7": "abc1234",
            "stale": false, "colour": "green", "word": "Nothing found", "icon": null, "tip": "", "mark": "idle",
            "calls": 0, "activeAt": "2026-11-02T06:59:00Z", "age": "3 h", "old": true, "open": false,
            "fact": fact(json!({"ready": "not", "left": 2, "checks": true})), "steps": [], "fold": null}),
            "a folded card says how ready it is"
        );
        let two = card(2);
        assert_eq!(
            (&two["mark"], &two["age"], &two["old"]),
            (&json!("idle"), &json!("2 min"), &json!(false))
        );
        assert_eq!(
            two["fact"],
            fact(
                json!({"quiet": "2026-11-02T10:07:00Z", "text": "waits until you stop pushing · starts 10:07"})
            ),
            "the wait's end ticks on"
        );
        let three = card(3);
        assert_eq!(
            (&three["mark"], &three["colour"]),
            (&json!("you"), &json!("amber"))
        );
        assert_eq!(
            three["fact"],
            fact(
                json!({"text": "an answer", "link": "https://chat.example/1", "linkName": "Slack"})
            ),
            "a wait mark's own line"
        );
        let four = card(4);
        assert_eq!(
            (&four["mark"], &four["icon"], &four["draft"]),
            (&json!("run"), &json!("spinner"), &json!(true))
        );
        assert_eq!(
            four["fact"],
            fact(json!({"text": "since 09:41"})),
            "a review that runs says it itself"
        );
        let five = card(5);
        assert_eq!(
            (&five["word"], &five["open"], &five["fact"]),
            (&json!("Your go"), &json!(true), &Value::Null),
            "your own mark's line shows only while the card is folded"
        );
        let six = card(6);
        assert_eq!(
            (
                &six["mark"],
                &six["age"],
                &six["old"],
                &six["stale"],
                &six["fact"]
            ),
            (
                &json!("fix"),
                &Value::Null,
                &json!(false),
                &json!(true),
                &Value::Null
            ),
            "no time known, and nothing to say after its number"
        );

        // open, a ready line is the fold's under the row, not the row's
        let opened = mineband::band(&answer, &|key| mineband::fold(&answer, key, true), now());
        let first = &opened["cards"].as_array().unwrap();
        let one = first.iter().find(|card| card["number"] == 1).unwrap();
        assert_eq!((&one["open"], &one["fact"]), (&json!(true), &Value::Null));
        let limit = status(
            json!([pr(1, "2026-11-02T06:59:00Z", json!({}))]),
            json!({"limits": {"ageOld": 86400}}),
        );
        assert_eq!(
            band(&limit)["cards"][0]["old"],
            false,
            "the status names the limit"
        );
    }

    /// A sandbox that watches orders, checked once with `prs` open.
    fn watching(prs: &[(u32, Value)]) -> Sandbox {
        let s = Sandbox::new(PRW);
        s.config(
        r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
        "auto_review": {"on": false}}"#,
    );
        open_prs(&s, prs);
        check(&s);
        s
    }

    fn check(s: &Sandbox) {
        let run = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    #[test]
    fn a_fold_press_is_kept_and_answers_the_band() {
        let s = watching(&[]);
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let empty = server.page("/my-prs");
        assert_eq!(empty.code, 200, "{}", empty.body);
        assert!(
            empty.body.contains(r#"<div class="band mine">"#),
            "{}",
            empty.body
        );
        assert!(
            empty
                .body
                .contains("No open PRs of yours in the watched repos"),
            "{}",
            empty.body
        );
        server.stop();

        open_prs(&s, &[(401, node(401, "me", "Mine", json!({})))]);
        check(&s);
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let (folded, open) = (
            r#"class="card minecard s-grey" id="mine-orders-401" data-key="orders#401""#,
            r#"class="card minecard s-grey open" id="mine-orders-401" data-key="orders#401""#,
        );
        let cards = |html: &str| html.matches("card minecard").count();
        let first = server.page("/my-prs").body;
        assert!(first.contains(folded), "{first}");
        assert!(!first.contains("No open PRs of yours"), "{first}");
        assert!(
            first.contains(r#"aria-label="Open orders #401""#),
            "{first}"
        );
        assert!(
            first.contains(r#"<span class="state grey">Not reviewed yet</span>"#),
            "{first}"
        );
        for press in 1..=2 {
            let pressed = server.form("/my-prs/fold", &[("key", "orders#401"), ("open", "1")]);
            assert_eq!(pressed.code, 200, "press {press}: {}", pressed.body);
            assert!(
                pressed.body.contains(open),
                "press {press}: {}",
                pressed.body
            );
            assert_eq!(cards(&pressed.body), 1, "press {press}: {}", pressed.body);
        }
        let later = server.page("/my-prs").body;
        assert!(later.contains(open), "{later}");
        assert!(
            later.contains(r#"aria-label="Fold orders #401""#),
            "{later}"
        );
        assert_eq!(cards(&later), 1, "{later}");
        assert!(!first.contains("mstrip"), "a folded card draws no steps");
        for drawn in [
            r#"<b>Built</b>"#,
            r#"<b>Review</b><span class="mfact">new push</span>"#,
            r#"aria-label="Fix: ahead, after the review""#,
            r#"aria-label="Merge: ahead, No private review of this head""#,
        ] {
            assert!(later.contains(drawn), "{drawn} in {later}");
        }
        let shut = server.form("/my-prs/fold", &[("key", "orders#401"), ("open", "0")]);
        assert!(shut.body.contains(folded), "{}", shut.body);

        // a fold kept for another word is forgotten at the next read, so it cannot come back with that word
        let memory = |value: Option<&str>| -> String {
            let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
            let key = "fold.mine.orders#401";
            if let Some(value) = value {
                db.execute("UPDATE memory SET value = ?1 WHERE key = ?2", [value, key])
                    .unwrap();
            }
            db.query_row("SELECT value FROM memory WHERE key = ?1", [key], |row| {
                row.get(0)
            })
            .unwrap()
        };
        assert_eq!(
            memory(None),
            r#"{"kind":"unreviewed Not reviewed yet","open":false}"#
        );
        memory(Some(r#"{"kind":"clean Nothing found","open":true}"#));
        let ruled = server.page("/my-prs").body;
        assert!(ruled.contains(folded), "the rule again: {ruled}");
        assert_eq!(memory(None), "", "forgotten");
        assert!(server.page("/my-prs").body.contains(folded));

        let unknown = server.form("/my-prs/fold", &[("key", "orders#999"), ("open", "1")]);
        assert_eq!(unknown.code, 404, "{}", unknown.body);
        let bad = server.form("/my-prs/fold", &[("key", "orders#401"), ("open", "yes")]);
        assert_eq!(bad.code, 400, "{}", bad.body);
        assert!(
            server.page("/my-prs").body.contains(folded),
            "a refused press keeps nothing"
        );
        server.stop();
    }

    #[test]
    fn an_opened_card_carries_its_fold_and_a_folded_one_none() {
        let line = json!({"state": "not", "left": 2, "checks": false, "items": [
            {"point": 1, "kind": "findings", "say": "1 finding · you", "owner": "you", "n": 1},
            {"point": 7, "kind": "calls", "say": "Waits for your call · you", "owner": "you"}]});
        let found = json!([{"id": "f1", "severity": "major", "problem": "A fault.", "file": "a.rs", "line": 3},
            {"id": "f2", "severity": "minor", "problem": "A choice.", "file": "b.rs", "line": 9}]);
        let mut open = pr(1, "2026-11-02T09:00:00Z", reviewed(found));
        open["settle"] = json!({"findings": {"f2": {"kind": "call"}}});
        open["calls"] = json!([{"key": "call:f2"}]);
        open["ready"] = json!({"missing": line["items"], "line": line});
        let mut clean = pr(2, "2026-11-02T08:00:00Z", reviewed(json!([])));
        clean["ready"] = json!({"missing": [], "line": {"state": "ready", "left": 0, "items": []}});
        let drawn = band(&status(json!([open.clone(), clean]), json!({})));
        let cards = drawn["cards"].as_array().unwrap();
        let fold = &cards[0]["fold"];
        let rows = fold["rows"].as_array().unwrap();
        let by_id = |id: &str| rows.iter().find(|row| row["id"] == id).unwrap();
        assert_eq!(cards[0]["open"], true);
        assert_eq!(fold["open"], true, "the fold starts open");
        assert_eq!(by_id("f1")["open"], false, "a row starts folded");
        assert_eq!(by_id("f2")["open"], true, "a call starts open");
        assert_eq!(cards[1]["open"], false);
        assert_eq!(cards[1]["fold"], json!(null), "a folded card draws none");

        let kept = |key: &str| match key {
            "orders#1 ready" => Some(json!(false)),
            "orders#1 row f1" => Some(json!(true)),
            "orders#1 row f2" => Some(json!(false)),
            _ => None,
        };
        let drawn = mineband::band(&status(json!([open]), json!({})), &kept, now());
        let fold = &drawn["cards"][0]["fold"];
        let open: Vec<&Value> = fold["rows"]
            .as_array()
            .unwrap()
            .iter()
            .map(|row| &row["open"])
            .collect();
        assert_eq!(
            (&fold["open"], open),
            (&json!(false), vec![&json!(true), &json!(false)])
        );
    }

    #[test]
    fn a_press_on_a_fold_part_is_kept() {
        let s = watching(&[(401, node(401, "me", "Mine", json!({})))]);
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let press = |fields: &[(&str, &str)]| server.form("/my-prs/fold", fields);
        let opened = press(&[("key", "orders#401"), ("open", "1")]);
        assert_eq!(opened.code, 200, "{}", opened.body);
        let (open, shut) = (
            r#"<details class="rfold" data-mine-part="ready" open>"#,
            r#"<details class="rfold" data-mine-part="ready">"#,
        );
        assert!(
            opened.body.contains(open),
            "the fold starts open: {}",
            opened.body
        );

        let part = [("key", "orders#401"), ("open", "0"), ("part", "ready")];
        for press_no in 1..=2 {
            let pressed = press(&part);
            assert_eq!(pressed.code, 200, "press {press_no}: {}", pressed.body);
            assert!(
                pressed.body.contains(shut),
                "press {press_no}: {}",
                pressed.body
            );
        }
        assert!(
            server.page("/my-prs").body.contains(shut),
            "kept through a read"
        );

        let rows: Vec<&str> = opened.body.split(r#"data-moitem=""#).skip(1).collect();
        assert!(!rows.is_empty(), "a row to press: {}", opened.body);
        let id = rows[0]
            .split('"')
            .next()
            .unwrap()
            .trim_start_matches("orders#401 ");
        let part = format!("row {id}");
        let row = [
            ("key", "orders#401"),
            ("open", "1"),
            ("part", part.as_str()),
        ];
        let pressed = press(&row);
        assert_eq!(pressed.code, 200, "{}", pressed.body);
        let body = pressed.body.split(r#"data-mobody-id=""#).nth(1).unwrap();
        assert!(
            !body.split('>').next().unwrap().contains("hidden"),
            "the row opens: {body}"
        );

        let unknown = press(&[("key", "orders#999"), ("open", "1"), ("part", "ready")]);
        assert_eq!(unknown.code, 404, "{}", unknown.body);
        let bad = press(&[("key", "orders#401"), ("open", "yes"), ("part", "ready")]);
        assert_eq!(bad.code, 400, "{}", bad.body);
        server.stop();
    }

    /// The fold template (`mine_fold.html`) written out for a card of `key`, on the Mac itself or not.
    fn fold_html(pr: Value, local: bool) -> String {
        let fold = prw_cards::minefold::MineFold::json(&pr, now());
        let fold = prw_cards::minefold::kept(&fold, "orders#12", &|_| None);
        let file = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../features/pages/templates/mine_fold.html"
        );
        let mut env = minijinja::Environment::new();
        env.set_undefined_behavior(minijinja::UndefinedBehavior::Strict);
        env.add_template_owned("mine_fold.html", std::fs::read_to_string(file).unwrap())
            .unwrap();
        let card = json!({"key": "orders#12", "fold": fold});
        let template = env.get_template("mine_fold.html").unwrap();
        template
            .render(json!({"card": card, "local": local}))
            .unwrap()
    }

    #[test]
    fn the_gallerys_fold_states_are_the_template_with_a_fold_as_prw_says_it() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../features/pages");
        let read = |file: &str| std::fs::read_to_string(format!("{dir}/{file}")).unwrap();
        let part: Value = serde_json::from_str(&read("gallery/mine_fold.json")).unwrap();
        let mut env = minijinja::Environment::new();
        env.set_undefined_behavior(minijinja::UndefinedBehavior::Strict);
        env.add_template_owned("mine_fold.html", read("templates/mine_fold.html"))
            .unwrap();
        let states = part["states"].as_object().unwrap();
        assert!(states.len() >= 4, "{part}");
        for (state, fixture) in states {
            let template = env.get_template("mine_fold.html").unwrap();
            let html = template
                .render(fixture)
                .unwrap_or_else(|why| panic!("{state}: {why}"));
            assert!(html.contains("rfold"), "{state}: {html}");
        }
    }

    #[test]
    fn a_fix_session_is_started_only_from_the_mac_itself() {
        let line = json!({"state": "not", "left": 1, "items": [
            {"point": 7, "kind": "calls", "say": "Fix sessions ended, 1 comment still open · you", "owner": "you"}]});
        let thread = json!({"id": "PRRT_1", "label": "c1", "by": "lena", "comments": [{"text": "Why not reuse it?"}]});
        let mut stuck = pr(12, "2026-11-02T09:00:00Z", reviewed(json!([])));
        stuck["state"] = json!("your_call");
        stuck["fromReviewers"] = json!({"threads": [thread]});
        stuck["thread"] = json!({"tell": {"state": "none"}});
        stuck["ready"] = json!({"missing": line["items"], "line": line});
        let start = r#"data-owner-do="start" data-owner="orders#12""#;
        let (mac, phone) = (
            fold_html(stuck.clone(), true),
            fold_html(stuck.clone(), false),
        );
        assert!(mac.contains(start), "the Mac's page: {mac}");
        assert!(!phone.contains(start), "the phone's: {phone}");
        stuck["thread"]["tell"]["holds"] = json!("API-3");
        assert!(fold_html(stuck, true).contains("<span>API-3 holds it</span>"));
    }

    /// The page keeps nothing of what `prw` now says. mineopen.js no longer points at the page's `mineOpen()`, which is
    /// gone, and scrollhold.js saves only the scroll and the folds through a reload, with no `kept()` for a part's own.
    #[test]
    fn the_page_keeps_no_card_fold_of_its_own() {
        let dashboard = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dashboard");
        let read = |name: &str| std::fs::read_to_string(dashboard.join(name)).unwrap();
        let page = read("index.html");
        for gone in ["mineOpen", "mineFold", "foldKind", "scrollHold.kept"] {
            assert!(!page.contains(gone), "index.html still names {gone}");
        }
        assert!(
            !read("ui/mineopen/mineopen.js").contains("mineOpen"),
            "mineopen.js names the page's mineOpen(), which is gone"
        );
        let hold = read("ui/scrollhold/scrollhold.js");
        assert!(
            hold.contains("return {keep, moved, reloadWhenStill, restore, settings};"),
            "scrollHold gives no kept()"
        );
        assert!(
            hold.contains(
                "{at: Date.now(), y: scrollY, anchor: seen()[0] || null, open: openFolds()}"
            ),
            "the saved view is the scroll and the folds, nothing a part hands in"
        );
    }

    /// The page's side of it, with `prw`'s answers handed to the page: it draws the band it asked for with its own parts
    /// in the band's places. A link to a folded card posts the fold and lights the card only once it is open. A press on
    /// its row posts the fold again, and each answer is drawn.
    #[test]
    fn a_link_opens_a_folded_card_and_a_press_on_its_row_folds_it() {
        let s = watching(&[(401, node(401, "me", "Mine", json!({})))]);
        let server = Server::start(&s, &[("PRW_NOW", T0)]);
        let status = common::browser::body_of(server.api("GET", "/api/status", &json!({})));
        let band = |reply: common::server::Reply| json!(common::browser::body_of(reply));
        let asked = format!("/my-prs?t={}", server.token);
        let folded = band(server.ask("GET", &asked, &[("HX-Request", "true")], ""));
        let open = band(server.form("/my-prs/fold", &[("key", "orders#401"), ("open", "1")]));
        let script = format!(
            r#"const sent = [];
  api.html = async path => {{ sent.push([path]); return {folded}; }};
  api.form = async (path, fields) => {{ sent.push([path, fields]); return fields.open ? {open} : {folded}; }};
  state = {status}; tab = MINE_TAB; renderPrs();
  const card = () => document.getElementById("mine-orders-401");
  const until = async ok => {{ for (let i = 0; i < 100 && !ok(); i++) await sleep(50); return !!ok(); }};
  const seen = () => ({{open: card().classList.contains("open"), parts: card().children.length,
    title: card().querySelector(".top .title").textContent, note: document.querySelector(".band.mine .bandnote").textContent,
    places: document.querySelectorAll("[data-mine-slot]").length, sw: !!document.querySelector(".band.mine h2 [data-switch]")}});
  const lit = () => ({{lit: card().classList.contains("lit"), wanted: !!cardWanted, open: card().classList.contains("open")}});
  if (!await until(card)) return {{missing: document.getElementById("prs").innerHTML}};
  const first = seen();
  renderPrs(); await sleep(50);
  const asks = sent.length;
  cardWanted = {{name: MINE_TAB, repo: "orders", pr: 401, mine: true}}; renderPrs();
  const asking = lit();
  await until(() => card().classList.contains("lit"));
  const linked = lit(), opened = seen();
  card().querySelector(".top .title").click();
  await until(() => !card().classList.contains("open"));
  const last = seen();
  mineRowUi.named(card(), {{title: "Mine", lines: 12}}, {{key: "API-7", title: "Ticket name", url: "https://jira.test/API-7"}});
  const named = {{title: card().querySelector(".top .title").textContent, pop: card().querySelector(".top .title").dataset.pop,
    key: card().querySelector(".byline .tglink").textContent}};
  return {{first, asks, asking, linked, opened, sent, last, named}};"#
        );
        let Some(got) = common::browser::run(&server, "/", &script) else {
            return;
        };
        let row_alone = json!({"open": false, "parts": 1, "title": "Mine", "places": 0, "sw": true,
        "note": "1 not reviewed · private, nothing goes to GitHub"});
        assert_eq!(
            got["first"], row_alone,
            "folded: the row alone, the page's switch in the title's place: {got}"
        );
        assert_eq!(got["asks"], 1, "the same status asks once: {got}");
        assert_eq!(
            got["asking"],
            json!({"lit": false, "wanted": true, "open": false}),
            "the link waits for the card to open: {got}"
        );
        assert_eq!(
            got["linked"],
            json!({"lit": true, "wanted": false, "open": true}),
            "{got}"
        );
        assert!(
            got["opened"]["parts"].as_u64().unwrap() > 1,
            "the page's parts are under the row: {got}"
        );
        assert_eq!(got["last"], row_alone, "the press folded it: {got}");
        assert_eq!(
        got["named"],
        json!({"title": "[API-7] Ticket name", "pop": "[API-7] Ticket name · 12 lines", "key": "API-7 ↗"}),
        "a one-PR ticket's name on the row prw drew, its tip by prrow.js as on every row: {got}"
    );
        assert_eq!(
            got["sent"],
            json!([
                ["/my-prs"],
                ["/my-prs/fold", {"key": "orders#401", "open": 1}],
                ["/my-prs/fold", {"key": "orders#401", "open": 0}]
            ]),
            "{got}"
        );
        server.stop();
    }
}

mod session_row {
    //! A Sessions row's buttons act on that row's own session: the page sends the row's record id as `session`, and the
    //! terminal and the export take exactly that record, not the newest session of its PR and not a Claude id.
    use crate::common;

    use common::server::Server;
    use common::World;
    use serde_json::json;

    const CONFIG: &str =
        r#"{"repos": [{"repo": "acme/orders"}], "me": "me", "session_list": true}"#;
    const REVIEW: &str = "orders-121-review";
    const FIX: &str = "API-1-orders-121-fix";

    #[test]
    fn a_row_opens_and_exports_its_own_session_by_its_id() {
        let w = World::new(CONFIG);
        let (review_folder, fix_folder) = (w.folder("review"), w.folder("fix"));
        let start = |tag: &str, kind: &str, folder: &std::path::Path, ticket: &[&str]| {
            let mut flags = vec![
                "--repo",
                "orders",
                "--pr",
                "121",
                "--folder",
                folder.to_str().unwrap(),
            ];
            flags.extend_from_slice(ticket);
            w.start(tag, kind, &flags)["id"]
                .as_str()
                .unwrap()
                .to_string()
        };
        *w.now.borrow_mut() = "2026-11-05T01:00:00Z".into();
        assert_eq!(start("r", "review", &review_folder, &[]), REVIEW);
        *w.now.borrow_mut() = "2026-11-05T02:00:00Z".into();
        assert_eq!(
            start("f", "fix", &fix_folder, &["--ticket", "API-1"]),
            FIX,
            "the fix began last"
        );
        let claude = w.session(REVIEW).unwrap()["claude"]
            .as_str()
            .unwrap()
            .to_string();

        w.plant_turns(REVIEW);
        let (args, log) = (w.log("row-args"), w.log("row"));
        let server = Server::start(&w.s, &common::tag_env(&args, &log));
        let ask = |session: &str| json!({"repo": "orders", "pr": 121, "session": session});
        let export = |session: &str| server.api("POST", "/api/terminal/export", &ask(session));

        // the review's row: its own id picks the review, though the fix is newer on the same PR
        let exported = export(REVIEW);
        assert_eq!(exported.code, 200, "{}", exported.body);
        let path = exported.json()["path"].as_str().unwrap().to_string();
        assert!(
            path.contains(&format!("{REVIEW}-")) && path.ends_with(".md"),
            "{path}"
        );
        let term = server.stream("/api/terminal/open", &ask(REVIEW));
        assert_eq!(
            term.header("x-terminal-session").as_deref(),
            Some(REVIEW),
            "{}",
            term.head
        );
        let term = server.stream("/api/terminal/open", &ask(FIX));
        assert_eq!(
            term.header("x-terminal-session").as_deref(),
            Some(FIX),
            "{}",
            term.head
        );

        // the Claude id (a PR card's closed-session Export, the terminal panel's Export) finds that exact record too, though
        // the fix is newer on the same PR
        let by_claude = export(&claude);
        assert_eq!(by_claude.code, 200, "{}", by_claude.body);
        let path = by_claude.json()["path"].as_str().unwrap().to_string();
        assert!(
            path.contains(&format!("{REVIEW}-")) && path.ends_with(".md"),
            "{path}"
        );
        let none = export("no-such-session");
        assert_eq!(none.code, 404, "{}", none.body);
        server.stop();
    }

    /// The page's Sessions sheet in headless Chrome: each row's title and what its buttons send. The terminal's library and
    /// the server's answers to a press are stood in for; the requests are what the page really sends.
    const PRESS: &str = r#"
  const calls = [], real = window.fetch.bind(window);
  window.fetch = async (url, options = {}) => {
    const path = String(url).split('?')[0];
    if (options.method === 'POST' && /terminal\/(open|export)$/.test(path)) {
      const body = JSON.parse(options.body);
      calls.push({path, body});
      if (path.endsWith('open')) return new Response(new ReadableStream({start: c => c.close()}), {headers: {'X-Terminal-Id': 't1', 'X-Terminal-Session': body.session || ''}});
      return Response.json({ok: true, message: 'saved'});
    }
    if (path.endsWith('/api/sessions')) return Response.json(SHEET);
    return real(url, options);
  };
  xtermReady = Promise.resolve();
  window.Terminal = class { constructor() { this.cols = 80; this.rows = 24; } loadAddon() {} open() {} focus() {} onData() {} onBinary() {} onResize() {} write() {} dispose() {} };
  window.FitAddon = {FitAddon: class { fit() {} }};
  sessionSheet.open();
  for (let i = 0; i < 100 && !document.querySelector('.srow'); i++) await sleep(50);
  // a file has no host name, so the page thinks it is not on the Mac: the sheet is drawn again as on the Mac
  const list = document.getElementById('sesList');
  sessionSheet.draw(list, Object.assign({}, SHEET, {when, local: true})); bindButtons(list); await sleep(20);
  const out = {rows: []};
  for (const row of document.querySelectorAll('.srow')) {
    const entry = {name: row.querySelector('.sname').textContent, facts: row.querySelector('.sfacts').textContent, sent: {}};
    for (const [label, name] of [['Open terminal', 'term'], ['Export', 'export']]) {
      const button = [...row.querySelectorAll('button')].find(b => b.textContent === label);
      if (!button) { entry.sent[name] = null; continue; }
      calls.length = 0;
      button.click();
      for (let i = 0; i < 40 && !calls.length; i++) await sleep(25);
      entry.sent[name] = calls[0] ? calls[0].body.session : 'nothing sent';
      if (name === 'term') { closeTerminal(); await sleep(20); }
    }
    out.rows.push(entry);
  }
  return out;
"#;

    #[test]
    fn each_button_of_a_row_sends_its_own_id_and_a_plan_row_is_named_and_has_both() {
        let w = World::new(CONFIG);
        let (review, fix, plan) = (
            w.folder("review"),
            w.folder("fix"),
            w.folder("tickets/payouts-ABC-5012"),
        );
        let start = |tag: &str, kind: &str, at: &str, folder: &std::path::Path, more: &[&str]| {
            *w.now.borrow_mut() = at.into();
            let mut flags = vec!["--folder", folder.to_str().unwrap()];
            flags.extend_from_slice(more);
            w.start(tag, kind, &flags)["id"]
                .as_str()
                .unwrap()
                .to_string()
        };
        let pr = ["--repo", "orders", "--pr", "121"];
        start("r", "review", "2026-11-05T01:00:00Z", &review, &pr);
        start(
            "f",
            "fix",
            "2026-11-05T02:00:00Z",
            &fix,
            &[&pr[..], &["--ticket", "API-1"]].concat(),
        );
        let id = start(
            "p",
            "plan",
            "2026-11-05T03:00:00Z",
            &plan,
            &["--ticket", "ABC-5012"],
        );
        assert_eq!(id, "ABC-5012-plan");
        let server = Server::start(&w.s, &common::tag_env(&w.log("p-args"), &w.log("p")));
        // the page's origin is not the server's, so the page is handed the list
        let sheet = common::browser::body_of(server.api("GET", "/api/sessions", &json!({})));
        let script = format!("const SHEET = {sheet};{PRESS}");
        let Some(got) = common::browser::run(&server, "/", &script) else {
            return;
        };
        let rows = got["rows"].as_array().unwrap();
        let by = |part: &str| {
            rows.iter()
                .find(|r| r["name"].as_str().unwrap().contains(part))
                .unwrap_or_else(|| panic!("{part}: {got}"))
        };
        assert_eq!(
            by("plan session")["name"],
            "payouts ABC-5012 · plan session",
            "{got}"
        );
        for (part, id) in [
            ("review", REVIEW),
            ("fix session", FIX),
            ("plan session", "ABC-5012-plan"),
        ] {
            assert_eq!(
                by(part)["sent"],
                json!({"term": id, "export": id}),
                "{part}: {got}"
            );
        }
        server.stop();
    }
}

mod session_view {
    //! The page watches a session, part 2 (sessionlink.js, sessionview.js, sessions.js's rows): the one session link
    //! (`ui/sessionlink/`) opens the one viewer (`ui/sessionview/`) in a big dialog over the dimmed page, a bottom sheet
    //! under 820 px; the side column and the ticket chat stay; the Sessions sheet's rows are links; the page loads htmx for
    //! the card's refresh. The page is a local file in the test's Chrome, so the page's
    //! own requests are stood in for with what the server answers to the same asks.
    use crate::common::browser;
    use crate::common::server::Server;
    use crate::common::wait;

    use serde_json::json;
    use testkit::Sandbox;

    const LIVE: &str = "t1";
    const OVER: &str = "t2";

    fn host(s: &Sandbox, id: &str) {
        let tty = s.fake("fake-tty");
        let started = s.prw(&["host", id, "--job", "fix", "--", tty.to_str().unwrap()]);
        assert_eq!(started.code, 0, "{}", started.err);
    }

    /// The card once its screen shows `word`.
    fn card_with(server: &Server, id: &str, word: &str) -> String {
        let path = format!("/session/{id}/screen?t={}", server.token);
        let mut last = String::new();
        assert!(
            wait(|| {
                last = server.ask("GET", &path, &[("HX-Request", "true")], "").body;
                last.contains(word)
            }),
            "no {word:?} in the card: {last}"
        );
        last
    }

    /// Ends the sessions' programs when a failing test leaves them behind.
    struct Cleanup<'a>(&'a Sandbox);

    impl Drop for Cleanup<'_> {
        fn drop(&mut self) {
            self.0.prw(&["send", LIVE, "quit"]);
            self.0.prw(&["send", OVER, "quit"]);
        }
    }

    /// What the page asks the server for, answered as the server answers it.
    const STAND_IN: &str = r#"
  const real = window.fetch.bind(window);
  window.fetch = async (url, options = {}) => {
    const path = String(url).split('?')[0], card = path.match(/\/session\/([^/]+)\/screen$/);
    if (path.endsWith('/api/sessions')) return Response.json(SHEET);
    if (card) return new Response(CARDS[card[1]] || NONE, {status: CARDS[card[1]] ? 200 : 404, headers: {'Content-Type': 'text/html'}});
    return real(url, options);
  };
  const until = async (test, what) => { for (let i = 0; i < 650; i++) { const got = test(); if (got) return got; await sleep(30); } throw new Error('no ' + what); };
  const view = () => document.getElementById('sessionView');
  const shut = () => !view() || !view().classList.contains('open');
  const grid = document.querySelector('.grid');
"#;

    const OPEN: &str = r#"
  const out = {};
  let closes = 0;                                        // a stand-in for the chat, which loads on the My PRs tab: it must not be closed
  window.sideChat = {close: () => { closes++; }};
  sessionSheet.open();
  await until(() => document.querySelector('#sesList .srow'), 'row');
  const link = document.querySelector('#sesList .srow [data-session-view="t1"]');
  out.linkClass = link && link.className;
  out.rowName = link && link.closest('.sname').textContent;
  link.click();
  await until(() => view() && view().querySelector('.screen'), 'screen');
  out.sheetOpen = document.getElementById('sessionsPanel').classList.contains('open');
  out.open = !shut();
  out.viewing = grid.classList.contains('viewing');
  out.sideShown = getComputedStyle(document.querySelector('.grid > .side')).display !== 'none';
  out.chatClosed = closes;
  const box = view().querySelector('.sview').getBoundingClientRect();
  out.role = view().querySelector('.sview').getAttribute('role');
  out.modal = view().querySelector('.sview').getAttribute('aria-modal');
  out.veil = {position: getComputedStyle(view()).position, dim: getComputedStyle(view()).backgroundColor,
    wide: box.width / innerWidth, high: box.height / innerHeight, centre: Math.abs(box.left + box.width / 2 - innerWidth / 2)};
  out.head = view().querySelector('.svhead').innerText.replace(/\s+/g, ' ').trim();
  out.foot = view().querySelector('.svfoot').innerText.trim();
  out.text = view().querySelector('pre').innerText;
  out.typing = view().querySelectorAll('input, textarea, [contenteditable]').length;
  out.loaded = [...document.scripts].some(s => /vendor\/htmx\.js/.test(s.src));

  // another session's link switches the viewer to it; an ended one is greyed and says so
  const other = document.createElement('a');
  other.className = 'seslink'; other.dataset.sessionView = 't2'; other.innerHTML = '<span class="slname">Old one</span>';
  document.body.append(other);
  other.click();
  await until(() => view().querySelector('.screen.ended'), 'ended screen');
  out.endedHead = view().querySelector('.svhead').innerText.replace(/\s+/g, ' ').trim();
  out.endedFoot = view().querySelector('.svfoot').innerText.trim();
  out.endedText = view().querySelector('.screen-note').textContent;
  out.endedGrey = getComputedStyle(view().querySelector('.screen-text')).opacity;
  out.stillOne = document.querySelectorAll('#sessionView').length;

  // a session with no screen says so
  const none = document.createElement('a');
  none.className = 'seslink'; none.dataset.sessionView = 'zz'; none.innerHTML = '<span class="slname">Nothing</span>';
  document.body.append(none); none.click();
  await until(() => view().querySelector('.screen.none'), 'no screen');
  out.none = view().querySelector('.screen.none').textContent;

  // × closes it, and so do Escape and a press on the dim area, but not one inside the dialog
  view().querySelector('.svx').click();
  out.closedByX = shut();
  const mine = document.createElement('button');
  mine.type = 'button'; mine.className = 'seslink'; mine.dataset.sessionView = 't1'; mine.innerHTML = '<span class="slname">One</span>';
  document.body.append(mine);
  mine.click(); await until(() => !shut(), 'reopened');
  out.focusIn = view().contains(document.activeElement);
  press(document.body, 'Escape');
  out.closedByEsc = shut();
  out.focusBack = document.activeElement === mine;
  mine.click(); await until(() => !shut(), 'reopened again');
  view().querySelector('.svscreen').click();
  out.stayedInside = !shut();
  view().click();
  out.closedByDim = shut();
  out.focusBackDim = document.activeElement === mine;
  mine.click(); await until(() => !shut(), 'reopened a third time');
  mine.click();                                          // the same link again closes it, as the chat's button does
  out.closedBySame = shut();
  return out;
"#;

    fn setup() -> (Sandbox, Server, String) {
        let s = Sandbox::new(env!("CARGO_BIN_EXE_prw"));
        host(&s, LIVE);
        host(&s, OVER);
        let server = Server::start(&s, &[]);
        let live = card_with(&server, LIVE, "ready");
        s.prw(&["send", OVER, "hello"]);
        card_with(&server, OVER, "got: hello");
        s.prw(&["send", OVER, "quit"]);
        let over = card_with(&server, OVER, "last screen");
        let sheet = browser::body_of(server.api("GET", "/api/sessions", &json!({})));
        let esc = |text: &str| serde_json::to_string(text).unwrap().replace("</", "<\\/");
        let none = server
            .ask(
                "GET",
                &format!("/session/zz/screen?t={}", server.token),
                &[("HX-Request", "true")],
                "",
            )
            .body;
        let script = format!(
        "const SHEET = {sheet}, CARDS = {{{LIVE:?}: {live}, {OVER:?}: {over}}}, NONE = {none};{STAND_IN}",
        live = esc(&live),
        over = esc(&over),
        none = esc(&none),
    );
        (s, server, script)
    }

    #[test]
    fn the_sessions_sheets_rows_open_the_viewer_in_a_big_dialog() {
        let (s, server, stand_in) = setup();
        let _cleanup = Cleanup(&s);
        let Some(got) = browser::run(&server, "/", &format!("{stand_in}{OPEN}")) else {
            return;
        };
        assert_eq!(
            got["linkClass"], "seslink",
            "the row's name is the one part: {got}"
        );
        assert!(
            got["rowName"].as_str().unwrap_or("").contains(LIVE),
            "{got}"
        );
        assert_eq!(
            got["sheetOpen"], false,
            "the sheet gives way to the viewer: {got}"
        );
        assert_eq!(got["open"], true);
        assert_eq!(
            got["viewing"], false,
            "no grid class: the side column stays"
        );
        assert_eq!(got["sideShown"], true, "the side column stays: {got}");
        assert_eq!(got["chatClosed"], 0, "the ticket chat stays: {got}");
        assert_eq!(got["role"], "dialog", "{got}");
        assert_eq!(got["modal"], "true", "{got}");
        let veil = &got["veil"];
        assert_eq!(veil["position"], "fixed", "over the page: {got}");
        assert_ne!(veil["dim"], "rgba(0, 0, 0, 0)", "the page is dimmed: {got}");
        let near = |key: &str| (veil[key].as_f64().unwrap() - 0.8).abs() < 0.02;
        assert!(
            near("wide") && near("high"),
            "about 80% of the window: {got}"
        );
        assert!(
            veil["centre"].as_f64().unwrap() < 2.0,
            "in the middle: {got}"
        );
        assert!(
            got["head"].as_str().unwrap().contains("View only · live"),
            "{got}"
        );
        assert!(got["head"].as_str().unwrap().contains(LIVE), "{got}");
        assert_eq!(got["foot"], "Keys are not sent. Every 2 s while open.");
        assert!(
            got["text"].as_str().unwrap().contains("ready"),
            "its screen: {got}"
        );
        assert_eq!(got["typing"], 0, "no typing in the page");
        assert_eq!(got["loaded"], true, "the page loads htmx");
    }

    #[test]
    fn another_link_switches_it_an_ended_session_is_greyed_and_x_esc_and_the_dim_area_close_it() {
        let (s, server, stand_in) = setup();
        let _cleanup = Cleanup(&s);
        let Some(got) = browser::run(&server, "/", &format!("{stand_in}{OPEN}")) else {
            return;
        };
        assert!(
            got["endedHead"].as_str().unwrap().contains("Old one"),
            "{got}"
        );
        assert!(
            got["endedHead"]
                .as_str()
                .unwrap()
                .contains("View only · ended"),
            "{got}"
        );
        assert!(
            got["endedFoot"].as_str().unwrap().contains("last screen"),
            "{got}"
        );
        assert!(
            got["endedText"].as_str().unwrap().contains("Ended "),
            "{got}"
        );
        assert_eq!(got["endedGrey"], "0.55", "the last screen is greyed");
        assert_eq!(got["stillOne"], 1, "one viewer for the whole page");
        assert_eq!(got["none"], "No screen for this session.");
        assert_eq!(got["closedByX"], true, "{got}");
        assert_eq!(got["closedByEsc"], true, "{got}");
        assert_eq!(
            got["stayedInside"], true,
            "a press in the dialog keeps it: {got}"
        );
        assert_eq!(got["closedByDim"], true, "{got}");
        assert_eq!(got["closedBySame"], true, "{got}");
        assert_eq!(got["focusIn"], true, "focus goes into the dialog: {got}");
        assert_eq!(
            got["focusBack"], true,
            "Escape: focus back on the link: {got}"
        );
        assert_eq!(
            got["focusBackDim"], true,
            "the dim area: focus back on the link: {got}"
        );
    }

    #[test]
    fn under_820_px_the_viewer_is_a_bottom_sheet() {
        let (s, server, stand_in) = setup();
        let _cleanup = Cleanup(&s);
        let script = format!(
            r#"{stand_in}
  const link = document.createElement('a');
  link.className = 'seslink'; link.dataset.sessionView = 't1'; link.innerHTML = '<span class="slname">One</span>';
  document.body.append(link); link.click();
  await until(() => view() && view().querySelector('.screen'), 'screen');
  const css = getComputedStyle(view().querySelector('.sview')), box = view().querySelector('.sview').getBoundingClientRect();
  return {{position: css.position, veil: getComputedStyle(view()).display, sheet: document.body.classList.contains('viewsheet'),
    bottom: Math.round(box.bottom), height: innerHeight, wide: Math.round(box.width), room: innerWidth,
    sideways: getComputedStyle(view().querySelector('.screen')).overflowX}};"#
        );
        let Some(got) = browser::run_at(&server, "/", 700, &script) else {
            return;
        };
        assert_eq!(got["position"], "fixed", "{got}");
        assert_eq!(got["veil"], "contents", "no dim area on a phone: {got}");
        assert_eq!(got["sheet"], true, "the page makes room above it: {got}");
        assert_eq!(got["bottom"], got["height"], "it sits at the bottom: {got}");
        assert_eq!(got["wide"], got["room"], "the whole width: {got}");
        assert_eq!(
            got["sideways"], "auto",
            "the screen scrolls sideways: {got}"
        );
    }

    #[test]
    fn the_page_loads_htmx_from_its_own_address_for_the_viewer() {
        let s = Sandbox::new(env!("CARGO_BIN_EXE_prw"));
        let server = Server::start(&s, &[]);
        let page = server.page("/");
        assert!(page.body.contains("/vendor/htmx.js"), "the page names htmx");
        let script = server.api("GET", "/vendor/htmx.js", &json!({}));
        assert_eq!(script.code, 200);
        assert!(
            script
                .head
                .to_ascii_lowercase()
                .contains("content-type: text/javascript"),
            "{}",
            script.head
        );
        assert!(script.body.contains("htmx"), "the vendored file");
    }
}

mod settings_automation_ux {
    //! Settings › Automation after its ux-check (`dev/specs/settings-ux-check.md`): a link drawn as a button has a button's
    //! box. The `--btn-*` tokens of `dashboard/ui/tokens.css` reach `a.button` as they reach `button`. Runs in headless
    //! Chrome against the real server (`common/browser.rs`).
    use crate::common;

    use common::browser;
    use common::server::Server;
    use common::PRW;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}]}"#;

    fn started() -> (Sandbox, Server) {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let server = Server::start(&s, &[]);
        (s, server)
    }

    #[test]
    fn the_jira_link_beside_needs_jira_is_a_button() {
        let (_s, server) = started();
        let script = r#"
  const link = document.querySelector('.jira-line a.button'), style = getComputedStyle(link);
  return {edge: style.borderTopWidth, pad: style.paddingLeft, height: link.getBoundingClientRect().height,
    href: link.getAttribute('href')};"#;
        let Some(got) = browser::run_at(&server, "/settings/automation", 1240, script) else {
            return;
        };
        assert_eq!(got["edge"], "1px", "{got}");
        assert_eq!(got["pad"], "14px", "{got}");
        assert!(got["height"].as_f64().unwrap() >= 24.0, "{got}");
        assert!(
            got["href"].as_str().unwrap().contains("/settings/jira"),
            "{got}"
        );
    }
}

mod settings_check_in_page {
    //! A field's red text shows as you type, checked in the page with the server's own rules (`fields::page()`), and says
    //! what Save would say for the same value (`fields::broken`). Looks: `settingsframe.css`. Each runs in headless Chrome
    //! against the real server; the page's htmx is off there, so the text can only come from the page's own check.
    use crate::common;

    use common::browser;
    use common::server::Server;
    use common::PRW;
    use prw_settings::fields;
    use serde_json::json;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}], "check_interval": 90,
 "working_hours": {"on": true, "from": "07:00", "to": "23:59"}}"#;

    /// What a person types in a field, and what the form sends for it (the same text, but for an interval, whose number
    /// box sends its seconds).
    type Typed = (&'static str, &'static str, &'static str);

    /// Each text typed into its field, then the red text under it read in the same tick; it must be the one Save gives.
    fn same_words(section: &str, typed: &[Typed]) {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let server = Server::start(&s, &[]);
        let script = format!(
            r#"const cases = {};
  const out = [];
  for (const [name, text] of cases) {{
    const box = document.querySelector(`.timefield[data-key="${{name}}"] .tnum`) || document.querySelector(`[name="${{name}}"]`);
    if (!box) throw new Error('no field ' + name);
    box.value = text;
    box.dispatchEvent(new Event('input', {{bubbles: true}}));
    out.push(document.getElementById('e-' + name.replace(/\./g, '_')).textContent);
  }}
  return out;"#,
            json!(typed.iter().map(|(n, t, _)| [n, t]).collect::<Vec<_>>())
        );
        let got = browser::run(&server, &format!("/settings/{section}"), &script);
        server.stop();
        let Some(got) = got else { return };
        for ((name, text, sent), shown) in typed.iter().zip(got.as_array().unwrap()) {
            let said = fields::broken(fields::field(name).unwrap(), &json!(sent)).unwrap_or("");
            assert_eq!(shown, said, "{name} typed as {text:?}: {got}");
        }
    }

    #[test]
    fn the_red_text_shows_at_the_keystroke_with_the_words_save_gives() {
        same_words(
            "checking",
            &[
                ("working_hours.from", "08:00", "08:00"),
                ("working_hours.from", "8:00", "8:00"),
                ("working_hours.from", "25:00", "25:00"),
                ("working_hours.from", "x", "x"),
                ("errors.still_failing_minutes", "-1", "-1"),
                ("errors.still_failing_minutes", "0", "0"),
                ("errors.still_failing_minutes", "2.5", "2.5"),
                // more than Save's whole number can hold
                (
                    "errors.still_failing_minutes",
                    "99999999999999999999",
                    "99999999999999999999",
                ),
                ("errors.still_failing_minutes", "+5", "+5"),
                ("check_interval", "0.2", "12"),
                ("check_interval", "1", "60"),
            ],
        );
        same_words(
            "reviews",
            &[
                ("auto_review.at_once.prs", "0", "0"),
                ("auto_review.at_once.prs", "8", "8"),
                ("auto_review.at_once.prs", "9", "9"),
            ],
        );
        same_words("github", &[("me", "", ""), ("me", "someone", "someone")]);
    }
}

mod settings_checkboxes {
    //! Settings' switches in a group as IntelliJ-style checkboxes, one column at every width (the maintainer, 2026-11-07:
    //! "what if we replace toggles with checkboxes and make vertical spacing between labels smaller, tighter, like in
    //! intellij"; quiz pick "1: checkboxes, one column"). The group's title has a 1 px line running right from it; under
    //! it the rows are 29 px high, inset 20 px: a checkbox, the label, and the help line under the row. A click on the label
    //! flips the checkbox, a click on the help line does not. Its border is one thin neutral line, ticked or empty (the maintainer,
    //! 2026-11-07: "can checkbox border not be colored and thinner?"), the row under the pointer has a faint wash that covers
    //! only what clicks, and "Read my plan's usage" is a box row like the rest, its numbers under it. Each runs in headless Chrome against the real server (`common/browser.rs`).
    use crate::common;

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

    /// What the group of Automation with five switches ("Your PRs") looks like at this width.
    const SCRIPT: &str = r#"
  const head = [...document.querySelectorAll('.agroup')].find(h => h.textContent === 'Your PRs');
  const cells = [];
  for (let e = head.nextElementSibling; e && (e.classList.contains('swf') || e.classList.contains('fhelp')); e = e.nextElementSibling) if (e.classList.contains('swf')) cells.push(e);
  const box = cells.map(c => c.getBoundingClientRect());
  const input = c => c.querySelector('input[type=checkbox]');
  const out = {};
  out.main = Math.round(document.querySelector('.cfgmain').getBoundingClientRect().width);
  out.order = cells.map(c => c.dataset.name);
  out.checkboxes = cells.every(c => input(c) && !c.querySelector('.track, .switch'));
  out.height = box.map(b => Math.round(b.height));
  out.lines = cells.map(c => c.nextElementSibling.matches('.fhelp'));
  out.oneColumn = box.every(b => Math.abs(b.left - box[0].left) < 1);
  const sideLeft = head.getBoundingClientRect().left;
  out.inset = Math.round(input(cells[0]).getBoundingClientRect().left - sideLeft);
  const at = cells.map(c => [input(c), c.querySelector('.name')].map(e => e.getBoundingClientRect()));
  out.parts = at.every(([i, n]) => i.right <= n.left && i.width >= 13);
  out.weight = getComputedStyle(cells[0].querySelector('.name')).fontWeight;
  const line = getComputedStyle(head, '::after'), title = head.getBoundingClientRect();
  out.line = [line.height, line.backgroundColor !== 'rgba(0, 0, 0, 0)', Math.round(parseFloat(line.width)) > 100,
    Math.abs(title.right - document.querySelector('.cfgsec').getBoundingClientRect().right) < 1];
  const flat = list => list.flatMap(r => r.cssRules ? [r, ...flat([...r.cssRules])] : [r]);
  const colour = name => { const probe = document.createElement('i'); probe.style.color = `var(${name})`; document.body.append(probe); return getComputedStyle(probe).color; };
  const on = input(cells[0]), off = input(cells[1]); on.checked = true; off.checked = false;
  const green = colour('--primary-ink'), neutral = colour('--field-line'), onStyle = getComputedStyle(on), offStyle = getComputedStyle(off);
  out.box = {
    tick: getComputedStyle(on, '::after').borderRightColor === green,
    line: onStyle.borderTopColor === neutral && offStyle.borderTopColor === neutral,
    thin: flat([...document.styleSheets].flatMap(s => [...s.cssRules])).filter(r => ['.cb', '.cb:checked'].includes(r.selectorText)).every(r => /border[^;]*1px/.test(r.cssText) && !r.cssText.includes('1.5px')),
    darkFill: onStyle.backgroundColor === offStyle.backgroundColor && onStyle.backgroundColor !== green,
    emptyHasNoTick: getComputedStyle(off, '::after').content === 'none',
  };
  input(cells[1]).focus(); await sleep(30);
  const ring = getComputedStyle(input(cells[1]));
  out.ring = [ring.outlineStyle, ring.outlineWidth];
  const same = input(cells[2]), flipped = same.checked;
  cells[2].querySelector('.name').click();
  out.label = {flips: same.checked !== flipped, forAttr: cells[2].querySelector('label.name').htmlFor === same.id};
  const other = input(cells[3]), kept = other.checked;
  const help = cells[3].nextElementSibling, r = help.getBoundingClientRect();
  document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2).click();
  out.help = other.checked === kept;
  out.every = [...document.querySelectorAll('.field.swf')].map(c => [c.dataset.name, c.firstElementChild.classList.contains('controls') && !!c.querySelector('input.cb')]);
  return out;"#;

    fn check(width: u32) {
        let (_s, server) = started();
        let Some(got) = browser::run_at(&server, "/settings/automation", width, SCRIPT) else {
            return;
        };
        assert_eq!(got["checkboxes"], true, "a real checkbox, no switch: {got}");
        assert_eq!(
            got["order"],
            json!([
                "Private review",
                "Auto-fix",
                "Auto-push",
                "Auto-rebase",
                "Auto-merge"
            ]),
            "{got}"
        );
        assert_eq!(
            got["height"],
            json!([29, 29, 29, 29, 29]),
            "rows 29 px high: {got}"
        );
        assert_eq!(
            got["lines"],
            json!([true, true, true, true, true]),
            "each row has its help line right under it, never inside it: {got}"
        );
        assert_eq!(got["oneColumn"], true, "one column at {width} px: {got}");
        assert_eq!(got["inset"], 20, "rows inset 20 px under the title: {got}");
        assert_eq!(got["parts"], true, "checkbox, then label: {got}");
        assert_eq!(got["weight"], "400", "the label is regular weight: {got}");
        assert_eq!(
            got["line"],
            json!(["1px", true, true, true]),
            "a 1 px line runs right from the title to the content edge: {got}"
        );
        assert_eq!(
        got["box"],
        json!({"tick": true, "line": true, "thin": true, "darkFill": true, "emptyHasNoTick": true}),
        "a box, ticked or empty, has one thin neutral line (--field-line); the tick stays green: {got}"
    );
        assert_ne!(
            got["ring"][0], "none",
            "the focused checkbox has a ring: {got}"
        );
        assert_eq!(got["ring"], json!(["solid", "2px"]), "{got}");
        assert_eq!(
            got["label"],
            json!({"flips": true, "forAttr": true}),
            "a click on the label flips its checkbox: {got}"
        );
        assert_eq!(
            got["help"], true,
            "a click on the help line leaves the box as it was: {got}"
        );
        assert_eq!(
            got["every"],
            json!([
                ["Private review", true],
                ["Auto-fix", true],
                ["Auto-push", true],
                ["Auto-rebase", true],
                ["Auto-merge", true],
                ["Automatic review", true],
                ["Approve when clear", true],
                ["Ask for reviewers", true],
                ["Post every reply", true],
                ["Ask again after fixes", true],
                ["Solve conflicts by itself", true],
                ["Suggest conflict fixes", true],
                ["Look into failing checks", true],
            ]),
            "every toggle is a checkbox row, a lone one too: {got}"
        );
    }

    #[test]
    fn a_groups_switches_are_checkboxes_in_one_column_on_a_wide_page() {
        check(1240);
    }

    #[test]
    fn a_groups_switches_are_checkboxes_in_one_column_on_a_narrow_page() {
        check(720);
    }

    /// No section keeps a switch: the toggle in a row, a repo, the phone box and the Claude Code tools are checkboxes.
    #[test]
    fn no_settings_section_keeps_a_switch() {
        let (_s, server) = started();
        let script = r#"return {page: !!document.querySelector('.cfgsec'), switches: document.querySelectorAll('.switch, .track').length,
      boxes: document.querySelectorAll('input.cb').length, bare: [...document.querySelectorAll('.cfgsec input[type=checkbox]:not(.cb)')].map(i => i.name || i.id)};"#;
        for section in [
            "general",
            "github",
            "checking",
            "automation",
            "reviews",
            "usage",
            "tickets",
            "repos",
            "jira",
            "updates",
            "claude",
            "phone",
        ] {
            let Some(got) = browser::run_at(&server, &format!("/settings/{section}"), 1240, script)
            else {
                return;
            };
            assert_eq!(got["page"], true, "{section}: {got}");
            assert_eq!(got["switches"], 0, "{section} still has a switch: {got}");
            assert_eq!(
                got["bare"].as_array().map(Vec::len),
                Some(0),
                "{section}: {got}"
            );
        }
    }

    /// The rules a stylesheet has for `selector` that are :hover rules, as `[selectorText, cssText]`.
    const HOVER_RULES: &str = r#"
  const flat = list => list.flatMap(r => r.cssRules ? [r, ...flat([...r.cssRules])] : [r]);
  const rules = flat([...document.styleSheets].flatMap(s => [...s.cssRules])).filter(r => r.selectorText);
  const hover = word => rules.filter(r => r.selectorText.includes(':hover') && r.selectorText.includes(word));
  const wash = r => /color-mix\(in srgb, var\(--text\) 5%, transparent\)/.test(r.style.backgroundColor + r.style.background);
"#;

    /// The row under the pointer has a faint wash (the text colour at 5 %, as My PRs' rows) and the hand. On a checkbox row
    /// the wash covers only the box and the label, not the help line under it or the empty width; on a repo row the whole row.
    #[test]
    fn the_row_under_the_pointer_gets_a_faint_wash_and_the_hand() {
        let (_s, server) = started();
        let script = format!(
            r#"{HOVER_RULES}
  const head = [...document.querySelectorAll('.agroup')].find(h => h.textContent === 'Your PRs');
  const row = head.nextElementSibling, r = row.getBoundingClientRect(), box = row.querySelector('input.cb').getBoundingClientRect();
  const group = document.querySelector('.cfgsec').getBoundingClientRect();
  const hand = el => getComputedStyle(el).cursor;
  return {{rowWash: hover('.swf').some(wash), fits: r.width < group.width / 2 && r.left <= box.left,
    hand: [hand(row.querySelector('.name')), hand(row.querySelector('input.cb'))]}};"#
        );
        let Some(got) = browser::run_at(&server, "/settings/automation", 1240, &script) else {
            return;
        };
        assert_eq!(
            got["rowWash"], true,
            "a checkbox row has a faint wash on hover: {got}"
        );
        assert_eq!(
            got["fits"], true,
            "the wash covers the box and label only: {got}"
        );
        assert_eq!(
            got["hand"],
            json!(["pointer", "pointer"]),
            "the pointer hand: {got}"
        );

        let script = format!(
            r#"{HOVER_RULES}
  const row = document.querySelector('.repo-row'), r = row.getBoundingClientRect(), list = document.getElementById('repo-list').getBoundingClientRect();
  return {{rowWash: hover('.repo-row').some(wash), whole: Math.abs(r.width - list.width) < 3, hand: getComputedStyle(row.querySelector('summary.rhead')).cursor}};"#
        );
        let got = browser::run_at(&server, "/settings/repos", 1240, &script).expect("a browser");
        assert_eq!(
            got["rowWash"], true,
            "a repo row has the same wash on hover: {got}"
        );
        assert_eq!(got["whole"], true, "the whole row: {got}");
        assert_eq!(got["hand"], "pointer", "the row opens the repo: {got}");
    }

    /// "Read my plan's usage" is a box row like every other: its box left of its own title, on the one left edge of the
    /// rows, the numbers under it. Key, name of the field and its off value stay (`usage.read`, a hidden 0 before it).
    #[test]
    fn read_my_plans_usage_is_a_box_row_with_the_numbers_under_it() {
        let (_s, server) = started();
        let script = r#"
  const row = document.getElementById('read-my-plan-s-usage'), box = row.querySelector('input.cb'), name = row.querySelector('.name');
  const b = box.getBoundingClientRect(), n = name.getBoundingClientRect();
  const numbers = document.getElementById('usage-numbers').getBoundingClientRect();
  const edges = [...document.querySelectorAll('.field.swf input.cb')].map(i => Math.round(i.getBoundingClientRect().left));
  return {box: [row.classList.contains('swf'), box.name, box.type, row.querySelector('input[type=hidden]').name, name.tagName],
    left: b.right <= n.left && Math.abs((b.top + b.bottom) / 2 - (n.top + n.bottom) / 2) < 3,
    under: numbers.top >= n.bottom && numbers.left >= b.left,
    edge: edges.every(e => e === edges[0]), alone: row.querySelectorAll('.cb').length === 1, help: row.nextElementSibling.matches('.fhelp')};"#;
        let Some(got) = browser::run_at(&server, "/settings/usage", 1240, script) else {
            return;
        };
        assert_eq!(
            got["box"],
            json!([true, "usage.read", "checkbox", "usage.read", "LABEL"]),
            "{got}"
        );
        assert_eq!(got["left"], true, "the box is left of its own title: {got}");
        assert_eq!(got["under"], true, "the numbers sit under it: {got}");
        assert_eq!(got["edge"], true, "one left edge for every box: {got}");
        assert_eq!(got["alone"], true, "{got}");
        assert_eq!(got["help"], true, "its help line stays under it: {got}");
    }
}

mod settings_controls {
    //! Settings' controls as the old page had them (the maintainer, 2026-11-05: "check the old app, before htmx better ...
    //! the inputs, the buttons, dropdowns, hovering actions etc", "would be nice to have dropdown pickers with an
    //! underline, without the background"): our own list for a choice, shown as a word with an underline; an interval as
    //! "preset or number unit"; the Jira moves' statuses as a pick; a model and effort that name what runs; working hours as
    //! two 24 h text fields; Usage as a grid. Each runs in headless Chrome against the real server (`common/browser.rs`).
    use crate::common;

    use std::fs;

    use common::browser;
    use common::server::Server;
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}], "check_interval": 90, "review_level": "full",
 "working_hours": {"on": true, "from": "07:00", "to": "23:59"}}"#;

    fn started(config: &str) -> (Sandbox, Server) {
        let s = Sandbox::new(PRW);
        s.config(config);
        let server = Server::start(&s, &[]);
        (s, server)
    }

    /// The word of a field: what stands where its select was, and the helpers every test script uses.
    const WORDS: &str = r#"
  const field = name => document.querySelector(`[name="${name}"]`);
  const word = name => field(name).nextElementSibling;
  const rows = () => [...document.querySelectorAll('.dd [role=option]')].map(o => o.textContent);
  const open = async name => { word(name).querySelector('button').click(); await sleep(30); return rows(); };
"#;

    #[test]
    fn a_choice_is_a_word_with_an_underline_and_a_list_of_our_own_never_the_systems() {
        let (_s, server) = started(CONFIG);
        let script = format!(
            r#"{WORDS}
  const select = field('review_level'), wp = word('review_level'), button = wp.querySelector('button');
  const out = {{}};
  const style = getComputedStyle(wp);
  out.hidden = getComputedStyle(select).display === 'none';
  out.shown = wp.textContent.trim();
  out.underline = style.borderBottomStyle + ' ' + style.borderBottomWidth;
  out.box = [style.borderLeftWidth, style.borderTopWidth, style.backgroundColor];
  out.caret = getComputedStyle(wp, '::after').content;
  out.native = [...document.querySelectorAll('select')].filter(s => getComputedStyle(s).display !== 'none').length;
  out.hoverRule = [...document.styleSheets].some(s => [...s.cssRules].some(r => r.cssText.includes('.wp') && r.cssText.includes(':hover')));
  button.focus();
  out.focus = getComputedStyle(wp).borderBottomWidth + ' ' + getComputedStyle(wp).borderBottomStyle;
  let changes = 0; select.addEventListener('change', () => changes++);
  out.closed = rows();
  out.opened = await open('review_level');
  out.lit = document.querySelector('.dd .at')?.textContent;
  out.expanded = button.getAttribute('aria-expanded');
  press(button, 'ArrowDown'); out.next = document.querySelector('.dd .at')?.textContent;
  press(button, 'Escape'); await sleep(20);
  out.afterEsc = [rows().length, select.value, changes];
  press(button, 'ArrowDown'); await sleep(20);
  for (const k of 'Comm') press(button, k);
  out.narrowed = rows();
  press(button, 'Enter'); await sleep(20);
  out.picked = [select.value, wp.textContent.trim(), changes, rows().length];
  button.click(); await sleep(20);
  for (const k of 'zzz') press(button, k);
  out.none = document.querySelector('.dd-none')?.textContent;
  press(button, 'Escape');
  return out;"#
        );
        let Some(got) = browser::run(&server, "/settings/reviews", &script) else {
            return;
        };
        assert_eq!(
            got["hidden"], true,
            "the system's select is never shown: {got}"
        );
        assert_eq!(got["shown"], "Full review", "{got}");
        assert!(
            got["underline"].as_str().unwrap().starts_with("dotted 1"),
            "the value is text with a dotted underline: {got}"
        );
        assert_eq!(
            got["box"],
            json!(["0px", "0px", "rgba(0, 0, 0, 0)"]),
            "no box, no background: {got}"
        );
        assert_ne!(got["caret"], "none", "a small caret: {got}");
        assert_eq!(got["native"], 0, "no native select on the page: {got}");
        assert_eq!(got["hoverRule"], true, "hovering changes the word: {got}");
        assert_eq!(
            got["focus"], "2px dotted",
            "focus is a thicker accent line, no ring: {got}"
        );
        assert_eq!(got["closed"], json!([]), "{got}");
        assert_eq!(
            got["opened"],
            json!(["Full review", "Comments only", "Not reviewed"]),
            "{got}"
        );
        assert_eq!(
            got["lit"], "Full review",
            "the choice in force is lit: {got}"
        );
        assert_eq!(got["expanded"], "true", "{got}");
        assert_eq!(
            got["next"], "Comments only",
            "ArrowDown moves the light: {got}"
        );
        assert_eq!(
            got["afterEsc"],
            json!([0, "full", 0]),
            "Esc closes and picks nothing: {got}"
        );
        assert_eq!(
            got["narrowed"],
            json!(["Comments only"]),
            "typing narrows: {got}"
        );
        assert_eq!(
            got["picked"],
            json!(["comments", "Comments only", 1, 0]),
            "Enter picks, one change: {got}"
        );
        assert_eq!(got["none"], "No match for “zzz”", "{got}");
    }

    #[test]
    fn an_interval_is_a_preset_or_a_number_and_a_unit_and_keeps_seconds() {
        let (_s, server) = started(CONFIG);
        let script = format!(
            r#"{WORDS}
  const tf = document.querySelector('.timefield[data-key="check_interval"]');
  const kept = () => tf.querySelector('input[name="check_interval"]');
  const out = {{}};
  out.fields = [...document.querySelectorAll('.timefield')].length;
  out.start = [kept().value, tf.querySelector('.tnum').value, tf.querySelector('.tunit').value,
    tf.querySelector('.wp button').textContent, tf.querySelector('.or').textContent];
  // a preset: its seconds, the number emptied
  tf.querySelector('.tpick').value = '300'; tf.querySelector('.tpick').dispatchEvent(new Event('change', {{bubbles: true}}));
  out.preset = [kept().value, tf.querySelector('.tnum').value, tf.querySelector('.tpick + .wp button').textContent];
  // a number in minutes: Other, in seconds
  const number = tf.querySelector('.tnum');
  number.value = '7'; number.dispatchEvent(new Event('input', {{bubbles: true}}));
  out.minutes = [kept().value, tf.querySelector('.tpick + .wp button').textContent];
  // the unit: hours
  const unit = tf.querySelector('.tunit');
  unit.value = '3600'; unit.dispatchEvent(new Event('change', {{bubbles: true}}));
  out.hours = kept().value;
  // not a number
  number.value = '';
  number.dispatchEvent(new Event('input', {{bubbles: true}}));
  out.emptied = kept().value;
  // the five fields
  out.keys = [...document.querySelectorAll('.timefield')].map(f => f.dataset.key);
  return out;"#
        );
        let Some(got) = browser::run(&server, "/settings/checking", &script) else {
            return;
        };
        assert_eq!(
            got["start"],
            json!(["90", "1.5", "60", "Other", "or"]),
            "{got}"
        );
        assert_eq!(got["preset"], json!(["300", "", "5 min"]), "{got}");
        assert_eq!(got["minutes"], json!(["420", "Other"]), "{got}");
        assert_eq!(got["hours"], "25200", "{got}");
        assert_eq!(got["emptied"], "", "{got}");
        assert_eq!(
            got["keys"],
            json!(["check_interval", "after_hours_interval"]),
            "{got}"
        );
        // the other three live in other sections
        for (path, key) in [
            ("/settings/reviews", "auto_review.max_wait"),
            ("/settings/general", "merged_keep"),
            ("/settings/updates", "update_check_interval"),
        ] {
            let html = server.page(path).body;
            assert!(
                html.contains(&format!("class=\"timefield\" data-key=\"{key}\"")),
                "{key} is a time field: {html}"
            );
        }
    }

    #[test]
    fn working_hours_are_two_text_fields_on_one_line_that_step_with_the_arrows() {
        let (_s, server) = started(CONFIG);
        let script = format!(
            r#"{WORDS}
  const from = field('working_hours.from'), to = field('working_hours.to'), on = document.querySelector('input[type=checkbox][name="working_hours.on"]');
  const out = {{}};
  out.types = [from.type, to.type];
  out.max = [from.maxLength, to.maxLength];
  out.line = [from.getBoundingClientRect().top === to.getBoundingClientRect().top, from.getBoundingClientRect().width < 80];
  out.words = from.closest('.controls').textContent.replace(/\s+/g, ' ').trim();
  from.focus(); from.setSelectionRange(0, 0); from.click();
  out.hourPicked = [from.selectionStart, from.selectionEnd];
  let changes = 0; from.addEventListener('change', () => changes++);
  press(from, 'ArrowUp'); out.up = from.value;
  press(from, 'ArrowDown'); press(from, 'ArrowDown'); out.down = from.value;
  from.setSelectionRange(4, 4); from.click();
  press(from, 'ArrowDown'); out.minute = from.value;
  to.value = '23:59'; to.setSelectionRange(0, 0); to.click();
  press(to, 'ArrowUp'); out.wrap = to.value;
  press(from, 'Enter'); out.changes = changes;
  press(from, 'Escape'); out.escaped = from.value;
  out.enabled = [from.disabled, to.disabled];
  on.checked = false; on.dispatchEvent(new Event('change', {{bubbles: true}}));
  out.greyed = [from.disabled, to.disabled, getComputedStyle(from.closest('.control')).opacity < 1];
  return out;"#
        );
        let Some(got) = browser::run(&server, "/settings/checking", &script) else {
            return;
        };
        assert_eq!(
            got["types"],
            json!(["text", "text"]),
            "never a native time input: {got}"
        );
        assert_eq!(got["max"], json!([5, 5]), "{got}");
        assert_eq!(
            got["line"],
            json!([true, true]),
            "two compact fields on one line: {got}"
        );
        assert_eq!(got["words"], "From to", "From 07:00 to 23:59: {got}");
        assert_eq!(
            got["hourPicked"],
            json!([0, 2]),
            "a click picks the hour: {got}"
        );
        assert_eq!(got["up"], "08:00", "{got}");
        assert_eq!(got["down"], "06:00", "{got}");
        assert_eq!(
            got["minute"], "06:59",
            "the minutes step on their own: {got}"
        );
        assert_eq!(got["wrap"], "00:59", "{got}");
        assert_eq!(got["changes"], 1, "a stepped time is kept on Enter: {got}");
        assert_eq!(
            got["escaped"], "07:00",
            "Esc puts back the time in force: {got}"
        );
        assert_eq!(got["enabled"], json!([false, false]), "{got}");
        assert_eq!(
            got["greyed"],
            json!([true, true, true]),
            "grey while the switch is off: {got}"
        );
    }

    #[test]
    fn usage_is_a_grid_of_two_columns_greyed_while_the_read_is_off() {
        let (_s, server) = started(CONFIG);
        let html = server.page("/settings/usage").body;
        assert!(html.contains("class=\"ugrid\""), "{html}");
        let script = format!(
            r#"{WORDS}
  const grid = document.querySelector('.ugrid');
  const heads = [...grid.querySelectorAll('.uhead')].map(h => h.textContent.trim());
  const rowNames = [...grid.querySelectorAll('.urow > .uname')].map(h => h.firstChild.textContent.trim());
  const top = n => word(n).getBoundingClientRect().left;
  const out = {{heads, rowNames}};
  out.aligned = top('usage.window') === top('usage.stop_window') && top('usage.week') === top('usage.stop_week');
  out.apart = top('usage.week') > top('usage.window');
  const on = document.querySelector('input[type=checkbox][name="usage.read"]');
  out.before = field('usage.window').disabled;
  on.checked = true; on.dispatchEvent(new Event('change', {{bubbles: true}}));
  out.live = [field('usage.window').disabled, field('usage.stop_week').disabled];
  on.checked = false; on.dispatchEvent(new Event('change', {{bubbles: true}}));
  out.off = [field('usage.window').disabled, getComputedStyle(grid).opacity < 1];
  return out;"#
        );
        let Some(got) = browser::run(&server, "/settings/usage", &script) else {
            return;
        };
        assert_eq!(got["heads"], json!(["5-hour window", "Week"]), "{got}");
        assert_eq!(
            got["rowNames"],
            json!(["PR Watch may use", "Stop PR Watch when I'm at"]),
            "{got}"
        );
        assert_eq!(got["aligned"], true, "one column each: {got}");
        assert_eq!(got["apart"], true, "{got}");
        assert_eq!(got["before"], true, "the read is off at first: {got}");
        assert_eq!(got["live"], json!([false, false]), "{got}");
        assert_eq!(got["off"], json!([true, true]), "{got}");
    }

    #[test]
    fn a_model_and_an_effort_name_what_runs() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let claude = s.home().join(".claude");
        fs::create_dir_all(&claude).unwrap();
        fs::write(
        claude.join("settings.json"),
        json!({"effortLevel": "high", "modelSettings": {"claude-haiku-5-5": {"effortLevel": "low"}}}).to_string(),
    )
    .unwrap();
        let server = Server::start(&s, &[]);
        let html = server.page("/settings/reviews").body;
        assert!(
            html.contains("Default · Opus 5.5"),
            "no model chosen: the table's first: {html}"
        );
        assert!(
            html.contains("Default · High"),
            "settings.json's effort: {html}"
        );
        assert!(
            !html.contains("Default (recommended)")
                && !html.contains("Default (Claude Code&#x27;s)"),
            "{html}"
        );
        let script = format!(
            r#"{WORDS}
  const model = field('auto_review.models.full.model'), effort = field('auto_review.models.full.effort');
  const out = {{}};
  out.start = [word(model.name).textContent.trim(), word(effort.name).textContent.trim()];
  out.models = await open(model.name); word(model.name).querySelector('button').click();
  model.value = 'haiku'; model.dispatchEvent(new Event('change', {{bubbles: true}}));
  out.haiku = [word(model.name).textContent.trim(), word(effort.name).textContent.trim()];
  return out;"#
        );
        let Some(got) = browser::run(&server, "/settings/reviews", &script) else {
            return;
        };
        assert_eq!(
            got["start"],
            json!(["Default · Opus 5.5", "Default · High"]),
            "{got}"
        );
        assert_eq!(got["models"][0], "Default · Opus 5.5", "{got}");
        assert_eq!(
            got["haiku"],
            json!(["Haiku", "Default · Low"]),
            "the effort follows the model: {got}"
        );
        server.stop();
        // Claude Code's own model, as it picks it
        let server = Server::start(&s, &[("ANTHROPIC_MODEL", "claude-sonnet-5-5")]);
        let html = server.page("/settings/reviews").body;
        assert!(html.contains("Default · Sonnet 5.5"), "{html}");
        server.stop();
        let server = Server::start(&s, &[("ANTHROPIC_MODEL", "fable")]);
        let html = server.page("/settings/reviews").body;
        assert!(html.contains("Default · Fable 5.2"), "{html}");
    }

    #[test]
    fn the_jira_moves_statuses_are_picks_of_the_statuses_read_from_jira() {
        use common::chatworld::{jira_with_create, story};
        use common::ticketworld::{check, world_of, T0};
        let jira = jira_with_create(&[story("API-5121", "Add the void flag")]);
        let w = world_of(&jira, &[("acme/orders", "orders")]);
        check(&w, T0);
        let server = Server::start(&w.s, &[]);
        let part = common::browser::body_of(server.form("/settings/tickets/statuses/read", &[]));
        assert!(
            part.contains("data-names=\""),
            "the part carries the names for the lists: {part}"
        );
        let script = format!(
            r#"{WORDS}
  const name = 'tickets.jira_moves.start.status';
  const out = {{inputs: document.querySelectorAll(`input[name="${{name}}"]`).length}};
  const select = field(name);
  out.before = [...select.options].map(o => o.textContent);
  select.append(new Option('Old state', 'Old state')); select.value = 'Old state';   // a status the project no longer has, in force
  const box = document.createElement('div'); box.innerHTML = {part};
  document.querySelector('#jira-statuses').replaceWith(box.firstElementChild);
  await sleep(40);
  out.after = [...select.options].map(o => o.textContent);
  out.kept = [select.value, word(name).textContent.trim()];
  out.all = [...document.querySelectorAll('select[data-statuses]')].map(s => s.name);
  const options = await open(name);
  out.list = options;
  [...document.querySelectorAll('.dd [role=option]')].find(o => o.textContent === 'In Progress').click();
  await sleep(20);
  out.picked = [select.value, word(name).textContent.trim()];
  return out;"#,
            part = serde_json::to_string(&part).unwrap()
        );
        let Some(got) = browser::run(&server, "/settings/tickets", &script) else {
            return;
        };
        assert_eq!(got["inputs"], 0, "no text input for a status: {got}");
        assert_eq!(got["before"], json!(["— (no move)"]), "{got}");
        let after = got["after"].as_array().unwrap();
        for status in [
            "— (no move)",
            "To Do",
            "In Progress",
            "Pending",
            "Closed",
            "Old state · gone",
        ] {
            assert!(after.iter().any(|o| o == status), "{status}: {got}");
        }
        assert_eq!(
            got["kept"],
            json!(["Old state", "Old state · gone"]),
            "a gone status stays while in force: {got}"
        );
        assert_eq!(
            got["all"].as_array().unwrap().len(),
            5,
            "start, PR opened, merged, story done, a part by hand: {got}"
        );
        assert_eq!(
            got["picked"],
            json!(["In Progress", "In Progress"]),
            "{got}"
        );
    }

    #[test]
    fn the_type_scale_has_one_size_each_and_a_name_is_never_bigger_than_its_head() {
        let (_s, server) = started(CONFIG);
        let script = r#"
  const fold = document.querySelector('details.advanced'); if (fold) fold.open = true;
  const size = (el) => { const s = getComputedStyle(el); return [parseFloat(s.fontSize), Number(s.fontWeight)]; };
  const out = {};
  out.title = size(document.querySelector('.cfgsec > h1'));
  out.heads = [...document.querySelectorAll('.agroup')].map(size);
  out.labels = [...new Set([...document.querySelectorAll('.field:not(.wide) > .top .name')].map(e => size(e).join('/')))];
  out.controls = [...new Set([...document.querySelectorAll('.field input[type=number], .field .wp-w')].map(e => size(e).join('/')))];
  out.help = [...new Set([...document.querySelectorAll('.mhead span, .secsub, .plabel')].map(e => size(e).join('/')))];
  const head = document.querySelector('.agroup'), rows = [...document.querySelectorAll('.field.mrow .name')];
  out.rowsUnder = rows.length > 0 && rows.every(r => parseFloat(getComputedStyle(r).fontSize) <= parseFloat(getComputedStyle(head).fontSize));
  return out;"#;
        let Some(got) = browser::run(&server, "/settings/reviews", script) else {
            return;
        };
        assert_eq!(got["title"], json!([15.5, 650]), "{got}");
        assert_eq!(got["heads"], json!([[14, 650]]), "{got}");
        assert_eq!(
            got["labels"],
            json!(["13/600", "13/400"]),
            "a name is 13 px bold; a checkbox's label is regular weight: {got}"
        );
        assert_eq!(got["controls"], json!(["14/400"]), "{got}");
        assert_eq!(got["help"], json!(["12.5/400"]), "{got}");
        assert_eq!(
            got["rowsUnder"], true,
            "row labels are never bigger than their section's head: {got}"
        );
    }

    #[test]
    fn the_effort_default_names_the_effort_claude_code_runs_at_from_its_env_or_its_settings() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let claude = s.home().join(".claude");
        fs::create_dir_all(&claude).unwrap();
        fs::write(
            claude.join("settings.json"),
            json!({"effortLevel": "high"}).to_string(),
        )
        .unwrap();
        let server = Server::start(&s, &[]);
        let html = server.page("/settings/reviews").body;
        assert_eq!(
            html.matches("Default · High").count(),
            10,
            "one for each kind of session: {html}"
        );
        assert!(!html.contains("Default (Claude Code"), "{html}");
        server.stop();
        // the env variable wins, as in Claude Code
        let server = Server::start(&s, &[("CLAUDE_CODE_EFFORT_LEVEL", "xhigh")]);
        let html = server.page("/settings/reviews").body;
        assert_eq!(html.matches("Default · Extra high").count(), 10, "{html}");
    }
}

mod settings_fields {
    //! A one-line text or number field on Settings and setup is a value on a thin solid line (dotted is for a dropdown) (the
    //! maintainer, 2026-11-06: "build it now"): no fill and no box at rest, the rows' faint wash on hover with the line kept
    //! neutral and, while typing, no fill and a thicker line in the accent (the maintainer, 2026-11-07, quiz pick "Build B
    //! (Recommended)"), a grey example when empty, a click on the value side focuses it, and control text is 14 px. The
    //! search and a box of several lines keep their box. Each runs in headless Chrome against the real server
    //! (`common/browser.rs`).
    use crate::common;

    use common::browser;
    use common::server::Server;
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}], "check_interval": 90, "review_level": "full",
 "working_hours": {"on": true, "from": "07:00", "to": "23:59"}}"#;

    fn started() -> (Sandbox, Server) {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let server = Server::start(&s, &[]);
        (s, server)
    }

    /// What a script reads of a field: its box at rest, then its box once focused, and the example's colour.
    const READ: &str = r#"
  const rest = el => { const s = getComputedStyle(el); return {
    sides: [s.borderTopColor, s.borderLeftColor, s.borderRightColor], bottom: s.borderBottomStyle + ' ' + s.borderBottomWidth,
    fill: s.backgroundColor, size: s.fontSize, weight: s.fontWeight }; };
  const lit = el => { const high = el.getBoundingClientRect().height; el.focus(); const s = getComputedStyle(el);
    const got = { sides: [s.borderTopColor, s.borderLeftColor, s.borderRightColor], fill: s.backgroundColor, line: s.borderBottomStyle + ' ' + s.borderBottomWidth,
      colour: s.borderBottomColor, outline: s.outlineStyle, moved: el.getBoundingClientRect().height - high }; el.blur(); return got; };
  const quiet = el => !el.closest('.wp-in, #groupRows');
  const fields = () => [...document.querySelectorAll('main input[type=text], main input[type=number], main input[type=password]')].filter(quiet);
"#;

    /// What a page's one-line fields do, read in one run: at rest, focused, their size and their example, the click on a
    /// row's value side, the search and a box of several lines.
    fn script() -> String {
        format!(
            r#"{READ}
  document.querySelectorAll('details').forEach(d => {{ d.open = true; }});
  const out = {{}};
  const clear = 'rgba(0, 0, 0, 0)';
  const list = fields();
  out.names = list.map(el => el.name);
  out.boxed = list.filter(el => {{ const r = rest(el); return r.fill !== clear || r.sides.some(c => c !== clear) || !r.bottom.startsWith('solid 1'); }}).map(el => el.name);
  out.size = [...new Set(list.map(el => rest(el).size))];
  const accent = (() => {{ const i = document.createElement('i'); i.style.color = 'var(--hl)'; document.body.append(i); return getComputedStyle(i).color; }})();
  out.focus = list.filter(el => {{ const f = lit(el); return f.fill !== clear || f.sides.some(c => c !== clear) || f.line !== 'solid 2px' || f.colour !== accent || f.outline !== 'none' || f.moved !== 0; }}).map(el => el.name);
  const flat = l => [...l].flatMap(r => r.cssRules && !r.selectorText ? flat(r.cssRules) : [r]);
  const hovers = flat(document.styleSheets).filter(r => r.selectorText && r.selectorText.includes(':hover') && /input/.test(r.selectorText) && !r.selectorText.includes('.wp') && !r.selectorText.includes('.rsw'));
  out.hoverWash = hovers.some(r => r.cssText.includes('color-mix') && r.cssText.includes('var(--text) 5%'));
  out.hoverAccent = hovers.filter(r => r.cssText.includes('var(--hl)')).map(r => r.selectorText);
  const empty = list.filter(el => !el.value && el.type !== 'number');
  out.noExample = empty.filter(el => !el.placeholder).map(el => el.name);
  const probe = document.createElement('i'); probe.style.color = 'var(--muted)'; document.body.append(probe);
  out.grey = empty.filter(el => getComputedStyle(el, '::placeholder').color !== getComputedStyle(probe).color).map(el => el.name);
  const search = document.querySelector('input[type=search]');
  out.search = [getComputedStyle(search).borderTopWidth, getComputedStyle(search).backgroundColor];
  const side = list[0].closest('.field').querySelector('.controls');
  side.click();
  out.clicked = [list[0].name, document.activeElement.name];
  return out;"#
        )
    }

    #[test]
    fn a_one_line_field_is_a_value_on_a_solid_underline_with_a_faint_wash_on_hover_and_a_thick_accent_line_in_focus(
    ) {
        let (_s, server) = started();
        let Some(got) = browser::run(&server, "/settings/jira", &script()) else {
            return;
        };
        assert!(got["names"].as_array().unwrap().len() >= 3, "{got}");
        assert_eq!(
            got["boxed"],
            json!([]),
            "no box, no fill, a solid bottom line at rest: {got}"
        );
        assert_eq!(
        got["focus"],
        json!([]),
        "in focus: no fill, no box, a 2 px accent line, no ring, the field does not move: {got}"
    );
        assert_eq!(got["size"], json!(["14px"]), "control text is 14px: {got}");
        assert_eq!(
            got["hoverWash"], true,
            "hovering gives the rows' faint wash (the text colour at 5 %): {got}"
        );
        assert_eq!(
            got["hoverAccent"],
            json!([]),
            "the line stays neutral on hover, the accent is for typing: {got}"
        );
        assert_eq!(
            got["noExample"],
            json!([]),
            "an empty field shows an example: {got}"
        );
        assert_eq!(got["grey"], json!([]), "the example is grey: {got}");
        assert_eq!(got["search"][0], "1px", "the search keeps its box: {got}");
        assert_ne!(
            got["search"][1], "rgba(0, 0, 0, 0)",
            "the search keeps its fill: {got}"
        );
        assert_eq!(
            got["clicked"][0], got["clicked"][1],
            "a click on the value side focuses the field: {got}"
        );
    }

    #[test]
    fn an_interval_number_and_the_hours_are_underline_fields_too() {
        let (_s, server) = started();
        let Some(got) = browser::run(&server, "/settings/checking", &script()) else {
            return;
        };
        let names = got["names"].to_string();
        assert!(
            names.contains("working_hours.from") && names.contains("still_failing"),
            "{got}"
        );
        assert_eq!(got["boxed"], json!([]), "{got}");
        assert_eq!(got["focus"], json!([]), "{got}");
        assert_eq!(got["size"], json!(["14px"]), "{got}");
    }
}

mod settings_gated {
    //! A box that gates content greys it while it is off (the maintainer, 2026-11-07: "if a checkbox and text controls some
    //! content underneath, if checkbox is off, content is grayed out, for exaple for read my plan's usage"; quiz pick "B, hint
    //! stays bright (Recommended)"): everything the box controls (numbers, words, pickers, clock fields) is at half strength
    //! and takes no click, the rule a disabled box already has. The parts keep `disabled` for the keyboard, More stays
    //! live, and "Turn on the read to see your plan and this in %." stays bright. The boxes: "Read my plan's usage",
    //! "Working hours", and Resume with its Gap and "Outside the hours", which the same rule fits. Each runs in headless Chrome
    //! against the real server (`common/browser.rs`).
    use crate::common;

    use common::browser;
    use common::server::Server;
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    const OFF: &str = r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}],
 "usage": {"read": false, "resume": false}, "working_hours": {"on": false, "from": "08:30", "to": "16:00"}}"#;
    const ON: &str = r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}],
 "usage": {"read": true, "resume": true, "gap": 30}, "working_hours": {"on": true, "from": "08:30", "to": "16:00"}}"#;

    fn started(config: &str) -> (Sandbox, Server) {
        let s = Sandbox::new(PRW);
        s.config(config);
        let server = Server::start(&s, &[]);
        (s, server)
    }

    /// How a script reads an element: its strength, whether a click reaches it, and whether its parts are `disabled`.
    const READ: &str = r#"
  const dim = el => { const s = getComputedStyle(el); return [s.opacity, s.pointerEvents]; };
  const live = el => dim(el).join(' ') === '1 auto';
  const half = el => dim(el).join(' ') === '0.5 none';
  const shut = el => [...el.querySelectorAll('[data-gate]')].every(p => p.disabled);
  document.querySelectorAll('details').forEach(d => { d.open = true; });
"#;

    /// The numbers part as the page's own script would swap it in (the reply is chunked, its framing is cut away).
    fn numbers_of(server: &Server) -> String {
        let body = server.page("/settings/usage/numbers").body;
        let from = body
            .find("<div id=\"usage-numbers\"")
            .expect("the numbers part");
        let to = body.rfind("</div>").expect("its end") + "</div>".len();
        body[from..to].to_string()
    }

    fn usage_script(numbers: &str) -> String {
        let numbers = serde_json::to_string(numbers).unwrap();
        format!(
            r#"{READ}
  document.getElementById('usage-numbers').outerHTML = {numbers};
  const box = document.getElementById('f-usage_read'), grid = document.querySelector('.ugrid');
  const lines = [...document.querySelectorAll('.unums > div')];
  const hint = lines.find(l => l.textContent.startsWith('Turn on the read'));
  const out = {{}};
  out.grid = [dim(grid), shut(grid)];
  out.keyboard = [...grid.querySelectorAll('select')].map(s => s.disabled);
  out.help = [...grid.querySelectorAll('.fhelp .more')].map(h => getComputedStyle(h).pointerEvents);
  out.words = [...grid.querySelectorAll('.uname, .uhead, .wp')].map(e => dim(e)[1]);
  out.numbers = lines.filter(l => l !== hint).map(l => dim(l)[0]);
  out.hint = hint ? dim(hint) : null;
  out.boxRow = dim(document.getElementById('read-my-plan-s-usage'));
  box.checked = !box.checked; box.dispatchEvent(new Event('change', {{bubbles: true}})); await sleep(60);
  out.flipped = [dim(grid), grid.querySelector('select').disabled, lines.filter(l => l !== hint).map(l => dim(l)[0])];
  return out;"#
        )
    }

    #[test]
    fn usage_with_its_box_off_greys_its_numbers_and_pickers_but_not_the_hint_and_the_help_stays_live(
    ) {
        let (_s, server) = started(OFF);
        let numbers = numbers_of(&server);
        let Some(got) = browser::run(&server, "/settings/usage", &usage_script(&numbers)) else {
            return;
        };
        assert_eq!(
        got["grid"],
        json!([["0.5", "none"], true]),
        "the four pickers, their names and heads at half strength, no click, still disabled: {got}"
    );
        assert_eq!(got["keyboard"], json!([true, true, true, true]), "{got}");
        assert_eq!(
            got["help"],
            json!(["auto", "auto"]),
            "More still opens the rest of the help: {got}"
        );
        assert!(
            got["words"].as_array().unwrap().iter().all(|p| p == "none"),
            "{got}"
        );
        assert_eq!(
            got["numbers"],
            json!(["0.5"]),
            "the figures are at half strength: {got}"
        );
        assert_eq!(
            got["hint"],
            json!(["1", "auto"]),
            "the hint stays bright: {got}"
        );
        assert_eq!(
            got["boxRow"],
            json!(["1", "auto"]),
            "the box and its title stay bright: {got}"
        );
        assert_eq!(
            got["flipped"],
            json!([["1", "auto"], false, ["1"]]),
            "ticking the box wakes the pickers and the figures at once: {got}"
        );
    }

    #[test]
    fn usage_with_its_box_on_is_all_bright_and_live() {
        let (_s, server) = started(ON);
        let numbers = numbers_of(&server);
        let Some(got) = browser::run(&server, "/settings/usage", &usage_script(&numbers)) else {
            return;
        };
        assert_eq!(got["grid"], json!([["1", "auto"], false]), "{got}");
        assert!(
            got["numbers"].as_array().unwrap().iter().all(|o| o == "1"),
            "{got}"
        );
    }

    #[test]
    fn working_hours_greys_from_and_to_with_the_box_off_and_the_title_stays_bright() {
        let (_s, server) = started(OFF);
        let script = format!(
            r#"{READ}
  const f = document.getElementById('working-hours'), controls = [...f.querySelectorAll('.control')];
  const out = {{}};
  out.parts = controls.map(c => dim(c).join(' '));
  out.title = dim(f.querySelector('.top'));
  out.disabled = [...f.querySelectorAll('input.clock')].map(i => i.disabled);
  out.help = getComputedStyle(f.querySelector('.fhelp .more')).pointerEvents;
  const clock = f.querySelector('input.clock'), self = getComputedStyle(clock).opacity;
  out.once = self;
  const box = f.querySelector('input.cb'); box.checked = true; box.dispatchEvent(new Event('change', {{bubbles: true}})); await sleep(60);
  out.flipped = [controls.map(c => dim(c).join(' ')), f.querySelector('input.clock').disabled];
  return out;"#
        );
        let Some(got) = browser::run(&server, "/settings/checking", &script) else {
            return;
        };
        assert_eq!(
            got["parts"],
            json!(["1 auto", "0.5 none", "0.5 none"]),
            "the box stays, From and to go grey: {got}"
        );
        assert_eq!(got["title"], json!(["1", "auto"]), "{got}");
        assert_eq!(
            got["disabled"],
            json!([true, true]),
            "the fields keep `disabled`: {got}"
        );
        assert_eq!(got["help"], "auto", "{got}");
        assert_eq!(
            got["once"], "1",
            "a field is dimmed once, with its box, not twice: {got}"
        );
        assert_eq!(
            got["flipped"],
            json!([["1 auto", "1 auto", "1 auto"], false]),
            "{got}"
        );
    }

    #[test]
    fn outside_the_hours_is_grey_as_a_row_while_working_hours_is_off() {
        let (_s, server) = started(OFF);
        let script = format!(
            r#"{READ}
  const out = {{}};
  const after = document.getElementById('outside-the-hours');
  out.row = [dim(after).join(' '), shut(after), after.querySelectorAll('[data-gate="working_hours.on"]').length];
  out.words = [...after.querySelectorAll('.wp')].map(w => getComputedStyle(w).opacity);
  out.help = getComputedStyle(after.querySelector('.fhelp .more')).pointerEvents;
  const hours = document.getElementById('f-working_hours_on');
  hours.checked = true; hours.dispatchEvent(new Event('change', {{bubbles: true}})); await sleep(60);
  out.flipped = [dim(after).join(' '), shut(after)];
  return out;"#
        );
        let Some(got) = browser::run(&server, "/settings/checking", &script) else {
            return;
        };
        // the preset, the number and the unit are three parts of the row, each `disabled` while the hours are off
        assert_eq!(
            got["row"],
            json!(["0.5 none", true, 3]),
            "the row, its name and its three controls: {got}"
        );
        assert_eq!(
            got["words"],
            json!(["1", "1"]),
            "a word is dimmed once, with its row: {got}"
        );
        assert_eq!(got["help"], "auto", "{got}");
        assert_eq!(got["flipped"], json!(["1 auto", false]), "{got}");
    }

    #[test]
    fn the_gap_is_grey_while_resume_is_off_and_resume_stays_bright() {
        let (_s, server) = started(OFF);
        let script = format!(
            r#"{READ}
  const out = {{}};
  const gap = document.getElementById('resume-and-its-gap'), controls = [...gap.querySelectorAll('.control')];
  const number = gap.querySelector('input[type=number]');
  out.parts = controls.map(c => dim(c).join(' '));
  out.gap = [number.disabled, number.dataset.gate, getComputedStyle(number).opacity];
  out.title = dim(gap.querySelector('.top'));
  const resume = document.getElementById('f-usage_resume');
  resume.checked = true; resume.dispatchEvent(new Event('change', {{bubbles: true}})); await sleep(60);
  out.flipped = [controls.map(c => dim(c).join(' ')), number.disabled];
  return out;"#
        );
        let Some(got) = browser::run(&server, "/settings/usage", &script) else {
            return;
        };
        assert_eq!(
            got["parts"],
            json!(["1 auto", "0.5 none"]),
            "the box stays, the Gap goes grey: {got}"
        );
        assert_eq!(
            got["gap"],
            json!([true, "usage.resume", "1"]),
            "the Gap is gated by Resume, `disabled`, dimmed once: {got}"
        );
        assert_eq!(got["title"], json!(["1", "auto"]), "{got}");
        assert_eq!(
            got["flipped"],
            json!([["1 auto", "1 auto"], false]),
            "{got}"
        );
    }
}

mod settings_general_look {
    //! Settings › General, after the maintainer's look findings (2026-11-06, the dev chat's UX pass): the custom minutes field
    //! has its example, the bar sits at the bottom of the sheet, typed values and dropdown values start at one left edge,
    //! the sidebar has one, the page's fold is "More options", a typed field has a thin solid line reaching 3:1 that turns
    //! to the theme's accent in focus only (a dropdown keeps its dotted line), both number fields show their arrows
    //! alike, and Mode's chosen segment wears the accent. Each runs in headless Chrome against the real server.
    use crate::common;

    use common::browser;
    use common::server::Server;
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "title": "Team PR watch", "repos": [{"repo": "acme/api", "name": "api"}], "check_interval": 90}"#;

    fn started() -> (Sandbox, Server) {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let server = Server::start(&s, &[]);
        (s, server)
    }

    /// What the scripts share: a colour as numbers (a canvas reads `color-mix` too), the accent as the page's own tokens
    /// give it, the contrast of two colours (WCAG), and every style rule even inside a layer.
    const TOOLS: &str = r#"
  document.querySelectorAll('details').forEach(d => { d.open = true; });
  const px = c => { const k = document.createElement('canvas').getContext('2d'); k.fillStyle = '#000'; k.fillStyle = c; k.fillRect(0, 0, 1, 1); return [...k.getImageData(0, 0, 1, 1).data].slice(0, 3).join(','); };
  const token = (name, prop = 'color') => { const i = document.createElement('i'); i.style[prop] = 'var(--' + name + ')'; document.body.append(i); const c = getComputedStyle(i)[prop]; i.remove(); return px(c); };
  const lum = c => { const [r, g, b] = c.split(',').map(v => { v /= 255; return v <= .03928 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4; }); return .2126 * r + .7152 * g + .0722 * b; };
  const contrast = (a, b) => { const x = lum(a), y = lum(b); return (Math.max(x, y) + .05) / (Math.min(x, y) + .05); };
  const rules = list => [...list].flatMap(r => r.cssRules && !r.selectorText ? rules(r.cssRules) : [r]);
  const sheet = () => [...document.styleSheets].flatMap(s => rules(s.cssRules));
  const typed = () => [...document.querySelectorAll('main input[type=text], main input[type=number]')].filter(el => !el.closest('.wp-in, #groupRows'));
"#;

    #[test]
    fn the_custom_minutes_field_shows_a_grey_example() {
        let (_s, server) = started();
        let script = format!(
            r#"{TOOLS}
  const n = document.querySelector('.timefield .tnum');
  const grey = token('muted');
  return [n.placeholder, px(getComputedStyle(n, '::placeholder').color) === grey, n.value];"#
        );
        let Some(got) = browser::run(&server, "/settings/general", &script) else {
            return;
        };
        assert_eq!(got, json!(["custom", true, ""]), "{got}");
    }

    #[test]
    fn the_bar_is_at_the_bottom_of_the_sheet_and_the_path_says_what_it_is() {
        let (_s, server) = started();
        let script = format!(
            r#"{TOOLS}
  const bottom = el => el.getBoundingClientRect().bottom;
  const path = document.querySelector('.cfgmain .path');
  const file = path.lastElementChild || path;
  return {{ gap: bottom(document.querySelector('#settings')) - bottom(document.querySelector('.actions')),
    path: path.textContent.replace(/\s+/g, ' ').trim(), grey: px(getComputedStyle(file).color) === token('muted') }};"#
        );
        let Some(got) = browser::run(&server, "/settings/general", &script) else {
            return;
        };
        assert!(
            got["gap"].as_f64().unwrap().abs() < 1.0,
            "the bar ends the sheet: {got}"
        );
        assert!(
            got["path"].as_str().unwrap().starts_with("Config file ")
                && got["path"].as_str().unwrap().ends_with("config.json"),
            "{got}"
        );
        assert_eq!(got["grey"], true, "the path is grey: {got}");
    }

    #[test]
    fn typed_values_dropdown_values_and_the_sheets_other_controls_start_at_one_left_edge() {
        let (_s, server) = started();
        let script = format!(
            r#"{TOOLS}
  const left = el => el.getBoundingClientRect().left;
  const inner = el => {{ const s = getComputedStyle(el); return left(el) + parseFloat(s.borderLeftWidth) + parseFloat(s.paddingLeft); }};
  const words = el => {{ const r = document.createRange(); r.selectNodeContents(el); return r.getBoundingClientRect().left; }};
  const motion = document.querySelector('input[data-look=motion]').closest('.field');
  const edge = left(document.querySelector('.field .controls'));
  const at = {{
    title: inner(document.querySelector('input[name=title]')),
    keep: inner(document.querySelector('main input[type=number]:not(.tnum)')),
    dropdown: words(document.querySelector('.timefield .tpick + .wp .wp-w')),
    mode: words(document.querySelector('.tt-label')),
    tile: left(document.querySelector('.tt-tile')) }};
  const off = Object.entries(at).filter(([, x]) => Math.abs(x - edge) > .6);
  const nav = document.querySelector('.cfgnav a.here');
  const box = [nav, ...document.querySelectorAll('.cfgfoot a'), document.getElementById('cfgUninstall')].map(left);
  const label = [nav.querySelector('.nm'), ...document.querySelectorAll('.cfgfoot a')].map(words);
  const name = motion.querySelector('.name'), track = motion.querySelector('.cb');
  const mid = r => (r.top + r.bottom) / 2;
  const range = document.createRange(); range.selectNodeContents(name.firstChild);
  return {{ edge, off, checkbox: left(track) - left(document.querySelector('.field:not(.swf) .name')), box, label, toggle: mid(track.getBoundingClientRect()), name: mid(range.getBoundingClientRect()) }};"#
        );
        let Some(got) = browser::run(&server, "/settings/general", &script) else {
            return;
        };
        assert_eq!(
            got["off"],
            json!([]),
            "one left edge in the field column: {got}"
        );
        let same = |key: &str| {
            let all: Vec<f64> = got[key]
                .as_array()
                .unwrap()
                .iter()
                .map(|v| v.as_f64().unwrap())
                .collect();
            all.iter().all(|x| (x - all[0]).abs() < 0.6)
        };
        assert!(
        got["checkbox"].as_f64().unwrap().abs() < 0.6,
        "a toggle's checkbox is flush with the labels' left edge, ahead of its own label: {got}"
    );
        assert!(
            same("box"),
            "the pill, the links and Uninstall start together: {got}"
        );
        assert!(
            same("label"),
            "the labels and the links start together: {got}"
        );
        assert!(
            (got["toggle"].as_f64().unwrap() - got["name"].as_f64().unwrap()).abs() < 1.0,
            "the checkbox is level with its label's middle: {got}"
        );
    }

    #[test]
    fn the_pages_fold_is_more_options_and_the_sidebar_keeps_advanced() {
        let (_s, server) = started();
        let script = format!(
            r#"{TOOLS}
  return [document.querySelector('details.advanced > summary').textContent.trim(),
    document.querySelector('.cfgnav a[data-sec=advanced] .nm').textContent.trim()];"#
        );
        let Some(got) = browser::run(&server, "/settings/general", &script) else {
            return;
        };
        assert_eq!(got, json!(["More options", "Advanced"]), "{got}");
        // the fold's own answer, and another section's fold, are as before
        let page = |path: &str| {
            server
                .get(&format!(
                    "{path}{}t={}",
                    common::server::join(path),
                    server.token
                ))
                .body
        };
        assert!(page("/settings/checking").contains(">Advanced</summary>"));
        assert!(page("/settings/general").contains(">More options</summary>"));
    }

    #[test]
    fn a_typed_field_has_a_thin_solid_line_reaching_3_to_1_and_a_dropdown_keeps_its_dotted_one() {
        let (_s, server) = started();
        let script = format!(
            r#"{TOOLS}
  const themes = ['light', 'dark', 'githublight', 'githubdark', 'ocean', 'cosmic', 'steampunk', 'spring', 'springnight'];
  const out = {{ low: [], style: [], dotted: [] }};
  for (const t of themes) {{
    document.documentElement.dataset.theme = t;
    const panel = px(getComputedStyle(document.querySelector('.cfgsheet')).backgroundColor);
    for (const el of typed()) {{
      const s = getComputedStyle(el);
      if (s.borderBottomStyle !== 'solid' || s.borderBottomWidth !== '1px') out.style.push(t + ' ' + el.name);
      const c = contrast(px(s.borderBottomColor), panel);
      if (c < 3) out.low.push(t + ' ' + el.name + ' ' + c.toFixed(2));
      out.min = Math.min(out.min || 99, c);
    }}
    const wp = getComputedStyle(document.querySelector('.wp'));
    if (wp.borderBottomStyle !== 'dotted') out.dotted.push(t);
  }}
  out.count = typed().length;
  return out;"#
        );
        let Some(got) = browser::run(&server, "/settings/general", &script) else {
            return;
        };
        assert!(got["count"].as_u64().unwrap() >= 3, "{got}");
        assert_eq!(got["style"], json!([]), "a 1px solid line at rest: {got}");
        assert_eq!(
            got["low"],
            json!([]),
            "3:1 against the panel in every theme: {got}"
        );
        assert_eq!(
            got["dotted"],
            json!([]),
            "a dropdown keeps its dotted line: {got}"
        );
    }

    #[test]
    fn only_focus_takes_the_themes_accent_for_a_typed_field_and_a_dropdown_and_hover_is_a_wash() {
        let (_s, server) = started();
        let script = format!(
            r#"{TOOLS}
  const out = {{}};
  const hovers = (has) => sheet().filter(r => r.selectorText && r.selectorText.includes(':hover') && has(r.selectorText));
  out.accentOnHover = hovers(s => /input|\.wp/.test(s) && !s.includes('.rsw') && !s.includes('.swf')).filter(r => r.cssText.includes('var(--hl)')).map(r => r.selectorText);
  out.washField = hovers(s => /input/.test(s) && !s.includes('.wp')).some(r => r.cssText.includes('var(--text) 5%'));
  out.washWord = hovers(s => /\.wp/.test(s)).some(r => r.cssText.includes('var(--text) 5%'));
  const wp = document.querySelector('.wp'), button = wp.querySelector('button');
  for (const t of ['spring', 'springnight', 'steampunk']) {{
    document.documentElement.dataset.theme = t;
    const accent = token('hl');
    const bad = typed().filter(el => {{ el.focus(); const s = getComputedStyle(el); const ok = px(s.borderBottomColor) === accent && s.borderBottomWidth === '2px' && s.borderBottomStyle === 'solid'; el.blur(); return !ok; }});
    out['focus ' + t] = bad.map(el => el.name);
    button.focus(); const w = getComputedStyle(wp);
    out['word ' + t] = [px(w.borderBottomColor) === accent, w.borderBottomWidth, w.borderBottomStyle, w.outlineStyle];
    button.blur();
    const on = document.querySelector('.tseg > label.on');
    out['mode ' + t] = [px(getComputedStyle(on).color) === accent, px(getComputedStyle(on).backgroundColor) === token('hl-bg', 'backgroundColor')];
  }}
  return out;"#
        );
        let Some(got) = browser::run(&server, "/settings/general", &script) else {
            return;
        };
        assert_eq!(
            got["accentOnHover"],
            json!([]),
            "hovering a field or a dropdown never shows the accent: {got}"
        );
        assert_eq!(
            got["washField"], true,
            "hovering a field shows the faint wash: {got}"
        );
        assert_eq!(
            got["washWord"], true,
            "hovering a dropdown shows the same wash: {got}"
        );
        for theme in ["spring", "springnight", "steampunk"] {
            assert_eq!(
                got[format!("focus {theme}")],
                json!([]),
                "focus is a 2 px accent line in {theme}: {got}"
            );
            assert_eq!(
                got[format!("word {theme}")],
                json!([true, "2px", "dotted", "none"]),
                "a dropdown in focus has a 2 px dotted accent line and no ring in {theme}: {got}"
            );
            assert_eq!(
                got[format!("mode {theme}")],
                json!([true, true]),
                "Mode's chosen segment is the accent in {theme}: {got}"
            );
        }
    }

    #[test]
    fn both_number_fields_hide_their_arrows_at_rest_and_show_them_on_hover_and_focus() {
        let (_s, server) = started();
        let script = format!(
            r#"{TOOLS}
  const numbers = [...document.querySelectorAll('main input[type=number]')];
  const arrows = pick => sheet().filter(r => r.selectorText && r.selectorText.includes('spin-button') && pick(r.selectorText));
  const shown = (r, opacity) => r.style.opacity === opacity && numbers.every(el => el.matches(r.selectorText.replace(/::?[-\w]*spin-button/g, '').replace(/:(hover|focus)/g, '')));
  return {{ kinds: numbers.map(el => el.classList.contains('tnum') ? 'tnum' : el.name),
    hidden: arrows(s => !/:(hover|focus)/.test(s)).some(r => shown(r, '0')),
    shown: ['hover', 'focus'].map(on => arrows(s => s.includes(':' + on)).some(r => shown(r, '1'))),
    appearance: numbers.map(el => getComputedStyle(el).appearance) }};"#
        );
        let Some(got) = browser::run(&server, "/settings/general", &script) else {
            return;
        };
        assert_eq!(got["kinds"].as_array().unwrap().len(), 2, "{got}");
        assert_eq!(got["hidden"], true, "no arrows at rest, in both: {got}");
        assert_eq!(
            got["shown"],
            json!([true, true]),
            "arrows on hover and on focus, in both: {got}"
        );
        assert_eq!(got["appearance"][0], got["appearance"][1], "{got}");
    }

    #[test]
    fn the_theme_tiles_are_wide_three_to_a_line_with_the_swatch_flush_to_the_top_and_sides() {
        let (_s, server) = started();
        let script = format!(
            r#"{TOOLS}
  const out = {{}};
  for (const t of ["light", "steampunk"]) {{
    document.documentElement.dataset.theme = t;
    const tiles = [...document.querySelectorAll('.tt-tile')];
    const tops = [...new Set(tiles.map(el => Math.round(el.getBoundingClientRect().top)))];
    const tile = tiles[0], r = tile.getBoundingClientRect(), s = getComputedStyle(tile);
    const sw = tile.querySelector('.tsw').getBoundingClientRect();
    const words = el => {{ const g = document.createRange(); g.selectNodeContents(el); return g.getBoundingClientRect().left; }};
    const nm = tile.querySelector('.tt-name'), n = nm.getBoundingClientRect(), ns = getComputedStyle(nm);
    const bw = parseFloat(s.borderLeftWidth);
    const on = document.querySelector('.tt-tile.on');
    out[t] = {{ count: tiles.length, lines: tops.length,
      wide: r.width > 100 && Math.abs(document.querySelector('.tt-tiles').getBoundingClientRect().right - tiles[2].getBoundingClientRect().right) < 1,
      flush: [sw.top - r.top - bw, sw.left - r.left - bw, r.right - bw - sw.right].map(Math.abs).every(v => v < .6),
      height: sw.height,
      name: [ns.textAlign, parseFloat(ns.paddingLeft) > 0, parseFloat(ns.paddingBottom) > 0, words(nm) > sw.left + 1, Math.abs(n.top - sw.bottom) < 1],
      picked: px(getComputedStyle(on).borderTopColor) === token('focus') }};
  }}
  return out;"#
        );
        let Some(got) = browser::run(&server, "/settings/general", &script) else {
            return;
        };
        for theme in ["light", "steampunk"] {
            let g = &got[theme];
            assert_eq!(g["count"], 6, "six families in {theme}: {got}");
            assert_eq!(
                g["lines"], 2,
                "three to a line, two lines in {theme}: {got}"
            );
            assert_eq!(
                g["wide"], true,
                "wide tiles reach the field's edge in {theme}: {got}"
            );
            assert_eq!(
                g["flush"], true,
                "the swatch meets the tile's top and sides in {theme}: {got}"
            );
            assert_eq!(g["height"], 40, "{got}");
            assert_eq!(
                g["name"],
                json!(["left", true, true, true, true]),
                "the name sits under it, padded, at the left in {theme}: {got}"
            );
            assert_eq!(
                g["picked"], true,
                "the picked tile has the accent border in {theme}: {got}"
            );
        }
    }
}

mod settings_general_ux {
    //! Settings › General after its ux-check (2026-11-11): on a phone each field's name stands above its control
    //! (`dashboard/ui/settingsframe/settingsframe.css`), a look PR Watch did not keep says so under its row and the form's
    //! check leaves that line alone, and the Reduce animations box says when nothing is kept, so the page can follow macOS.
    use crate::common;

    use common::browser;
    use common::server::Server;
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "title": "Team PR watch", "repos": [{"repo": "acme/api", "name": "api"}], "check_interval": 90}"#;

    fn started() -> (Sandbox, Server) {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let server = Server::start(&s, &[]);
        (s, server)
    }

    /// settingsframe.css: under 700 px a field is one column, and its help line stays in it. A help line left in column 2
    /// made a second column that took the whole width, and the name's box had none.
    #[test]
    fn on_a_phone_each_field_name_stands_above_its_control() {
        let (_s, server) = started();
        let script = r#"
  document.querySelectorAll('details').forEach(d => { d.open = true; });
  const box = el => el.getBoundingClientRect();
  return [...document.querySelectorAll('main .field:not(.swf)')].map(field => {
    const top = box(field.querySelector('.top')), controls = box(field.querySelector('.controls'));
    return { id: field.id, above: top.bottom <= controls.top + 0.5, wide: top.width >= box(field).width / 2 };
  });"#;
        let Some(got) = browser::run_at(&server, "/settings/general", 520, script) else {
            return;
        };
        let fields = got.as_array().unwrap();
        assert_eq!(fields.len(), 4, "{got}");
        for field in fields {
            assert_eq!(field["above"], true, "the name is above: {field}");
            assert_eq!(field["wide"], true, "the name has room: {field}");
        }
    }

    #[test]
    fn a_theme_pick_that_is_not_kept_says_so_and_a_kept_one_clears_it() {
        let (_s, server) = started();
        let script = r#"
  const says = () => document.querySelector('#e-ui_theme').textContent;
  window.fetch = () => Promise.reject(new Error('no answer'));
  document.querySelector('.tt-tile input[value=cosmic]').click();
  await sleep(50);
  const lost = says();
  window.fetch = async () => ({ok: true});
  document.querySelector('.tt-tile input[value=github]').click();
  await sleep(50);
  return [lost, says()];"#;
        let Some(got) = browser::run(&server, "/settings/general", script) else {
            return;
        };
        assert_eq!(
            got,
            json!(["Not kept. PR Watch did not answer, so pick it again.", ""]),
            "{got}"
        );
    }

    #[test]
    fn the_reduce_animations_box_says_when_nothing_is_kept() {
        let (_s, server) = started();
        let motion_box = |html: &str| {
            let at = html.find("data-look=\"motion\"").expect("the motion box");
            let end = at + html[at..].find('>').unwrap();
            html[at..end].to_string()
        };
        let unset = motion_box(&server.page("/settings/general").body);
        assert!(unset.contains("data-unset"), "{unset}");

        let kept = server.api("POST", "/api/ui", &json!({"motion": "full"}));
        assert_eq!(kept.json()["ok"], true, "{}", kept.body);
        let set = motion_box(&server.page("/settings/general").body);
        assert!(!set.contains("data-unset"), "{set}");
    }

    #[test]
    fn a_reduce_animations_pick_that_is_not_kept_says_so_under_its_row() {
        let (_s, server) = started();
        let script = r#"
  const box = el => el.getBoundingClientRect();
  const motion = document.querySelector('input[data-look="motion"]'), line = document.querySelector('#e-ui_motion');
  window.fetch = () => Promise.reject(new Error('no answer'));
  motion.click();
  await sleep(50);
  const name = box(document.querySelector('#reduce-animations .name'));
  return { says: line.textContent, beside: name.top < box(motion).bottom && name.left > box(motion).right,
    under: box(line).top >= Math.max(name.bottom, box(motion).bottom) - 0.5 };"#;
        let Some(got) = browser::run(&server, "/settings/general", script) else {
            return;
        };
        assert_eq!(
            got,
            json!({"says": "Not kept. PR Watch did not answer, so pick it again.", "beside": true, "under": true}),
            "{got}"
        );
    }

    /// The form's check answers every change on the page, a look's pick too, with each field's red line. A look's line
    /// is the page's own (`look.js`): the check must not send it, or its empty line would wipe "Not kept".
    #[test]
    fn the_forms_check_leaves_a_looks_red_line_alone() {
        let (_s, server) = started();
        let reply = server.form("/settings/general/check", &[("title", "Team PR watch")]);
        assert!(reply.body.contains("id=\"e-title\""), "{}", reply.body);
        for line in ["id=\"e-ui_theme\"", "id=\"e-ui_motion\""] {
            assert!(!reply.body.contains(line), "{line}: {}", reply.body);
        }
    }
}

mod settings_github_ux {
    //! Settings › GitHub after its ux-check (2026-11-11): Check GitHub access reads the form's values, not the saved ones,
    //! and names each problem as the page names it (`table::named`); a press says "Checking…" and locks the button until
    //! the answer; an edit empties the old answer (`settings.js`).
    use crate::common;

    use std::fs;

    use common::browser;
    use common::server::Server;
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}, {"repo": "acme/gone", "name": "gone"}]}"#;

    fn world(s: &Sandbox) {
        s.world(
            &json!({"answers": [
                {"args": ["api", "user"], "stdout": "me\n"},
                {"args": ["api", "repos/acme/orders"], "stdout": "{\"n\": \"acme/orders\"}"},
                {"args": ["api", "repos/acme/billing"], "stdout": "{\"n\": \"acme/billing\"}"},
            ]})
            .to_string(),
        );
    }

    fn started(config: &str) -> (Sandbox, Server) {
        let s = Sandbox::new(PRW);
        s.config(config);
        world(&s);
        let server = Server::start(&s, &[]);
        (s, server)
    }

    #[test]
    fn check_github_access_reads_the_form_and_names_each_problem() {
        let (s, server) = started(CONFIG);
        let reply = server.form(
            "/settings/github/access",
            &[("github_host", "github.com"), ("me", "other")],
        );
        assert_eq!(reply.code, 200, "{}", reply.body);
        // the page escapes a repo's slash
        let said = reply.body.replace("&#x2f;", "/");
        assert!(
            said.contains("Your login: gh is logged in as me, not other"),
            "{said}"
        );
        assert!(said.contains("acme/gone: not readable with gh"), "{said}");
        assert!(!said.contains("repos.1"), "{said}");
        // Check saves nothing
        let kept: Value =
            serde_json::from_str(&fs::read_to_string(s.state().join("config.json")).unwrap())
                .unwrap();
        assert_eq!(kept["me"], "me", "{kept}");
        server.stop();

        let (_s, server) = started(
            r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}, {"repo": "acme/billing", "name": "billing"}]}"#,
        );
        let reply = server.form(
            "/settings/github/access",
            &[("github_host", "github.com"), ("me", "me")],
        );
        assert!(
            reply
                .body
                .contains("GitHub access is fine. gh is logged in as me, and 2 repos read."),
            "{}",
            reply.body
        );
        server.stop();
    }

    /// A host that does not answer is named in grey: never "fine", never a red problem.
    #[test]
    fn a_check_while_github_does_not_answer_says_so_for_the_host() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        s.world(
            &json!({"answers": [
                {"args": [], "stderr": "error connecting to github.com", "code": 1},
            ]})
            .to_string(),
        );
        let server = Server::start(&s, &[]);
        let reply = server.form(
            "/settings/github/access",
            &[("github_host", "github.com"), ("me", "other")],
        );
        let said = reply.body;
        assert!(
            said.contains("github.com: GitHub does not answer"),
            "{said}"
        );
        assert!(!said.contains("GitHub access is fine"), "{said}");
        assert!(!said.contains(r#"class="err""#), "{said}");
        server.stop();
    }

    /// The script's start: `login` typed in Your login, a press on Check and the wait for its answer. The page is a local
    /// file here, so htmx's own post never reaches the server (`common/browser.rs`): the test posts the form itself, and
    /// each send keeps what it was given (`sent`) and answers with that reply 200 ms later, unless it is stopped first.
    fn press_check(server: &Server, login: &str) -> String {
        let reply = browser::body_of(server.form("/settings/github/access", &[("me", login)]));
        format!(
            r#"
  const reply = {}, sent = [];
  XMLHttpRequest.prototype.send = function (body) {{
    sent.push(String(body));
    this.late = setTimeout(() => {{
      const answer = {{status: 200, response: reply, responseText: reply, responseURL: '', getAllResponseHeaders: () => '', getResponseHeader: () => null}};
      Object.entries(answer).forEach(([name, value]) => Object.defineProperty(this, name, {{value}}));
      this.onload();
    }}, 200);
  }};
  XMLHttpRequest.prototype.abort = function () {{ clearTimeout(this.late); this.onabort(); }};
  const button = document.querySelector('#f-github_access'), answer = document.querySelector('#a-github_access');
  const login = document.querySelector('#f-me');
  const type = (text) => {{ login.value = text; login.dispatchEvent(new Event('input', {{bubbles: true}})); }};
  login.value = {};
  const check = async () => {{
    button.click();
    await sleep(50);
    const during = [answer.textContent, button.disabled];
    for (let i = 0; i < 60 && answer.textContent === during[0]; i++) await sleep(50);
    return during;
  }};
"#,
            json!(reply),
            json!(login)
        )
    }

    fn in_the_page(script: &str) -> Option<Value> {
        let (_s, server) = started(CONFIG);
        let got = browser::run(
            &server,
            "/settings/github",
            &format!("{}{script}", press_check(&server, "other")),
        );
        server.stop();
        got
    }

    #[test]
    fn pressing_check_says_checking_and_then_the_answer() {
        let Some(got) = in_the_page(
            "const during = await check();
  return {during, sent, after: [answer.textContent, button.disabled]};",
        ) else {
            return;
        };
        assert_eq!(got["during"], json!(["Checking…", true]), "{got}");
        // the button sends the form: what is typed, not what is saved
        let sent = got["sent"][0].as_str().unwrap();
        assert!(
            sent.contains("me=other") && sent.contains("github_host="),
            "{got}"
        );
        let said = got["after"][0].as_str().unwrap();
        assert!(said.contains("acme/gone: not readable with gh"), "{got}");
        assert_eq!(got["after"][1], false, "the button is live again: {got}");
    }

    #[test]
    fn an_edit_clears_the_old_answer() {
        let Some(got) = in_the_page(
            "await check();
  const answered = answer.textContent;
  type('again');
  return {answered, after: answer.textContent};",
        ) else {
            return;
        };
        let answered = got["answered"].as_str().unwrap();
        assert!(
            answered.contains("acme/gone: not readable with gh"),
            "{got}"
        );
        assert_eq!(got["after"], "", "{got}");
    }

    /// An answer for the old values never lands beside the new ones: the edit stops the asking.
    #[test]
    fn an_edit_while_github_is_asked_drops_the_late_answer() {
        let Some(got) = in_the_page(
            "button.click();
  await sleep(50);
  const during = answer.textContent;
  type('again');
  await sleep(400);
  return {during, after: [answer.textContent, button.disabled]};",
        ) else {
            return;
        };
        assert_eq!(got["during"], "Checking…", "{got}");
        assert_eq!(got["after"], json!(["", false]), "{got}");
    }

    #[test]
    fn a_check_pr_watch_does_not_answer_says_so_and_frees_the_button() {
        let Some(got) = in_the_page(
            "XMLHttpRequest.prototype.send = function () { setTimeout(() => this.onerror(), 0); };
  button.click();
  await sleep(100);
  return [answer.textContent, button.disabled];",
        ) else {
            return;
        };
        assert_eq!(
            got,
            json!(["PR Watch did not answer. Press Check again.", false]),
            "{got}"
        );
    }

    /// The red box at the top of a page holds the problems of other pages: each by its setting's or its repo's name.
    #[test]
    fn the_red_box_names_the_setting_and_the_repo_not_their_keys() {
        let (_s, server) = started(
            r#"{"me": "me", "check_interval": -5, "repos": [{"repo": "acme/orders", "name": "orders"}, {"repo": "nope", "name": "gone"}, {"repo": "", "name": "blank"}]}"#,
        );
        let reply = server.form("/settings/general/check", &[]);
        server.stop();
        let said = reply.body.replace("&#x2f;", "/");
        let at = said.find("id=\"strays-general\"").expect("the red box");
        let said = &said[at..at + said[at..].find("</div></div>").unwrap_or(said.len() - at)];
        assert!(said.contains("<div>Check PRs every: "), "{said}");
        assert!(said.contains("<div>nope: "), "{said}");
        // a row with no repo yet goes by its place
        assert!(said.contains("<div>Repo 3: "), "{said}");
        assert!(
            !said.contains("check_interval") && !said.contains("repos.1"),
            "{said}"
        );
    }
}

mod settings_help {
    //! The help of Settings: a section's grey line sits behind a "?" after its name, with its More link at the tooltip's
    //! end; a field's help is one dim line under it, with a More that opens the rest of its docs in place (the maintainer,
    //! 2026-11-08). The page loads the one script that places a tooltip. Looks: `settingsframe.css`. `prw serve` runs as a
    //! program in a sandbox with the fake gh.
    use crate::common;

    use std::fs;

    use common::server::Server;
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    const SECTIONS: [(&str, &str); 14] = [
        ("general", "general"),
        ("github", "github"),
        ("checking", "checking"),
        ("automation", "automation"),
        ("reviews", "reviews"),
        ("usage", "usage"),
        ("mine", "my-prs"),
        ("tickets", "tickets"),
        ("repos", "repos-and-rules"),
        ("jira", "jira"),
        ("updates", "updates"),
        ("claude", "claude-code"),
        ("phone", "phone"),
        ("advanced", "advanced"),
    ];

    /// A server whose copy of PR Watch is an app of the repo `acme/pr-watch` on `github.example`, or one that is
    /// nowhere (an empty release folder).
    fn started(place: Option<&str>) -> (Sandbox, Server) {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "repos": []}"#);
        s.world(&json!({"answers": [{"args": ["api", "user"], "stdout": "me\n"}]}).to_string());
        let release = s.root().join("Help.app/Contents/Resources/pr-watch");
        fs::create_dir_all(&release).unwrap();
        if let Some(place) = place {
            fs::write(release.join("VERSION"), "1.0.0\n").unwrap();
            fs::write(release.join("UPSTREAM"), format!("{place}\n")).unwrap();
        }
        let release = release.to_string_lossy().into_owned();
        let server = Server::start(&s, &[("PRW_RELEASE_DIR", release.as_str())]);
        (s, server)
    }

    /// The words of each tooltip on a page, with the More link they end in kept as it is written.
    fn tips(html: &str) -> Vec<&str> {
        html.split("<span class=\"tip\">")
            .skip(1)
            .map(|rest| rest.split("</span>").next().unwrap())
            .collect()
    }

    #[test]
    fn every_section_names_what_it_is_for_behind_a_question_mark_with_more_at_its_end() {
        let (_s, server) = started(Some("github.example/acme/pr-watch"));
        for (key, docs) in SECTIONS {
            let html = server.page(&format!("/settings/{key}")).body;
            assert!(
                !html.contains("class=\"about\"") && !html.contains("<details class=\"why\""),
                "{key}: a grey line is still on the page: {html}"
            );
            let first = tips(&html)
                .into_iter()
                .next()
                .unwrap_or_else(|| panic!("{key}: no tooltip: {html}"));
            let more = format!(
            "<a class=\"more\" href=\"https://github.example/acme/pr-watch/blob/main/docs/configuration/{docs}/README.md\" target=\"_blank\" rel=\"noopener\">More</a>"
        );
            assert!(
                first.ends_with(&more),
                "{key}: More ends the tooltip: {first}"
            );
            assert!(
                html.contains("<h1>")
                    && html.split("<h1>").nth(1).is_some_and(|h| h
                        .split("</h1>")
                        .next()
                        .unwrap()
                        .contains("class=\"swhelp\"")),
                "{key}: the ? sits in the heading: {html}"
            );
        }
    }

    /// The part of the page from the field named `name` to the next field.
    fn field_of<'a>(html: &'a str, name: &str) -> &'a str {
        let from = html
            .find(&format!("data-name=\"{name}\""))
            .unwrap_or_else(|| panic!("no field {name}: {html}"));
        let rest = &html[from..];
        rest.split("<div class=\"field").next().unwrap()
    }

    #[test]
    fn every_field_shows_its_help_as_a_line_under_it_and_no_question_mark() {
        let (_s, server) = started(Some("github.example/acme/pr-watch"));
        for (key, _) in SECTIONS {
            let html = server.page(&format!("/settings/{key}")).body;
            let form = html.split("<form id=\"form-").nth(1).unwrap_or("");
            let form = form.split("</form>").next().unwrap();
            // the "?" stays only on the heading, and on the instructions' "What these may never do"
            let left = usize::from(key == "claude");
            assert!(
                form.contains("class=\"fhelp\"")
                    && form.matches("class=\"swhelp\"").count() == left,
                "{key}: a field's help is a line, never a ?: {form}"
            );
        }
        let checking = server.page("/settings/checking").body;
        let every = field_of(&checking, "Check PRs every");
        assert!(
        every.contains("<div class=\"fhelp\">How often PR Watch looks at GitHub for new PR events. Manual: only when you press Check now. <button"),
        "{every}"
    );
        assert!(
            every
                .split("class=\"fhelp-rest\"")
                .nth(1)
                .is_some_and(|rest| rest.contains("checks never overlap")),
            "{every}"
        );
        let hours = field_of(&checking, "Working hours");
        assert!(
            hours
                .split("class=\"fhelp-rest\"")
                .nth(1)
                .is_some_and(|rest| rest.contains("across midnight")),
            "{hours}"
        );
        // the docs' markdown reads as HTML: a heading that ends in (…) names its field, and *italics* are not stars
        let reviews = server.page("/settings/reviews").body;
        assert!(
            field_of(&reviews, "Auto review up to (lines)").contains("class=\"linkbtn more\""),
            "{reviews}"
        );
        // a switch says what Off does, on its line and behind More
        let background = field_of(&reviews, "Review in the background");
        assert!(
            background.contains("Off: only Review now starts one.")
                && background
                    .split("class=\"fhelp-rest\"")
                    .nth(1)
                    .is_some_and(|rest| rest.contains("Review now still starts one")),
            "{background}"
        );
        let automation = server.page("/settings/automation").body;
        let reply = field_of(&automation, "Post every reply");
        assert!(
            reply.contains("<i>&quot;waits for lena to read your reply&quot;</i>")
                && !reply.contains("*&quot;"),
            "{reply}"
        );
        // a field the docs do not name has its line and no More
        let repos = server.page("/settings/repos").body;
        let effective = field_of(&repos, "Effective settings");
        assert!(
            effective.contains("class=\"fhelp\"") && !effective.contains("class=\"linkbtn more\""),
            "{effective}"
        );
    }

    #[test]
    fn more_opens_the_rest_of_a_fields_help_in_place() {
        let (_s, server) = started(Some("github.example/acme/pr-watch"));
        let script = r#"
  const field = document.querySelector('.field[data-name="Check PRs every"]');
  const more = field.querySelector('.fhelp .more'), rest = document.getElementById(more.getAttribute('aria-controls'));
  const out = {before: [rest.hidden, more.getAttribute('aria-expanded')]};
  more.click();
  out.open = [rest.hidden, more.getAttribute('aria-expanded'), rest.textContent];
  more.click();
  out.closed = [rest.hidden, more.getAttribute('aria-expanded')];
  return out;"#;
        let Some(got) = common::browser::run(&server, "/settings/checking", script) else {
            return;
        };
        assert_eq!(got["before"], json!([true, "false"]), "{got}");
        assert_eq!(
            (&got["open"][0], &got["open"][1]),
            (&json!(false), &json!("true")),
            "{got}"
        );
        assert!(
            got["open"][2].as_str().unwrap().contains("never overlap"),
            "{got}"
        );
        assert_eq!(got["closed"], json!([true, "false"]), "{got}");
    }

    #[test]
    fn without_a_known_place_the_tooltip_has_its_words_and_no_dead_more_link() {
        let (_s, server) = started(None);
        let html = server.page("/settings/general").body;
        assert!(
        tips(&html).contains(
            &"Your dashboard's name, how PR Watch looks, and how long merged PRs and logs stay."
        ),
        "{html}"
    );
        assert!(!html.contains("<a class=\"more\""), "{html}");
    }

    #[test]
    fn the_pages_load_the_script_that_places_a_tooltip_and_opens_it_on_a_tap() {
        let (_s, server) = started(None);
        let html = server.page("/settings/general").body;
        assert!(
            html.contains(&format!("<script src=\"/tip.js?t={}\"", server.token)),
            "{html}"
        );
        let script = server.page("/tip.js");
        assert_eq!(script.code, 200, "{}", script.body);
        // placed inside the window (above where it has no room), opened by a tap, closed by Escape or a tap elsewhere
        for part in ["getBoundingClientRect", "innerHeight", "click", "Escape"] {
            assert!(script.body.contains(part), "no {part}: {}", script.body);
        }
        let style = server.page("/look.css").body + &html;
        assert!(
            style.contains(".swhelp:hover .tip"),
            "the tooltip stays open while the pointer is on it"
        );
        assert!(!html.contains("<summary title=\"What this does\">"));
    }
}

mod settings_repo_card {
    //! A watched repo's card in Settings › Repos & rules, in headless Chrome: the whole head row opens it (a chevron on the
    //! left, no "..." button), the Auto review switch is its own control and never opens it, and Stop watching is a red
    //! button on one line. Without Google Chrome these tests say so and pass.
    use crate::common;

    use common::browser;
    use common::server::Server;
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}, {"repo": "acme/billing", "name": "billing"}], "check_interval": 90}"#;

    fn started() -> (Sandbox, Server) {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        s.world(&json!({"answers": [{"args": ["api", "user"], "stdout": "me\n"}]}).to_string());
        let server = Server::start(&s, &[]);
        (s, server)
    }

    #[test]
    fn the_whole_head_row_opens_the_card_and_the_switch_never_does() {
        let (_s, server) = started();
        let script = r#"
  const row = document.querySelector('.repo-row');
  const card = row.querySelector('details');
  const head = card.querySelector('summary');
  const box = head.getBoundingClientRect();
  const at = (x) => document.elementFromPoint(x, box.top + box.height / 2);
  const out = {};
  out.moreButton = !!row.querySelector('.rmore');
  out.inputInHead = head.querySelectorAll('input, button, label').length;
  out.chevron = getComputedStyle(head, '::before').display;
  out.start = [...card.children].map((c) => c.tagName)[0];
  // a point in the empty middle of the head row
  const middle = at(box.left + box.width * 0.55);
  out.middleIsHead = head.contains(middle);
  middle.click();
  out.afterOneClick = card.open;
  at(box.left + box.width * 0.55).click();
  out.afterTwoClicks = card.open;
  // the name and the chevron open it too
  head.querySelector('.rname').click();
  out.afterName = card.open;
  head.querySelector('.rname').click();
  // the Auto review switch is its own control, outside the summary
  const sw = row.querySelector('.rsw input[type=checkbox]');
  const label = sw.closest('label');
  const lbox = label.getBoundingClientRect();
  const hit = document.elementFromPoint(lbox.left + lbox.width / 2, lbox.top + lbox.height / 2);
  out.switchHit = label.contains(hit) && !head.contains(hit);
  const was = sw.checked;
  hit.click();
  out.switchFlipped = sw.checked !== was;
  out.openAfterSwitch = card.open;
  // the name never runs under the switch
  out.noOverlap = head.querySelector('.rid').getBoundingClientRect().right <= lbox.left;
  return out;"#;
        let Some(got) = browser::run(&server, "/settings/repos", script) else {
            return;
        };
        assert_eq!(got["moreButton"], false, "the ... button is gone: {got}");
        assert_eq!(got["inputInHead"], 0, "the head holds no control: {got}");
        assert_ne!(got["chevron"], "none", "the shared caret shows: {got}");
        assert_eq!(got["middleIsHead"], true, "{got}");
        assert_eq!(
            got["afterOneClick"], true,
            "a click on the row opens it: {got}"
        );
        assert_eq!(
            got["afterTwoClicks"], false,
            "a second click closes it: {got}"
        );
        assert_eq!(got["afterName"], true, "{got}");
        assert_eq!(got["switchHit"], true, "{got}");
        assert_eq!(got["switchFlipped"], true, "{got}");
        assert_eq!(
            got["openAfterSwitch"], false,
            "the switch never opens it: {got}"
        );
        assert_eq!(
            got["noOverlap"], true,
            "the name stays clear of the switch: {got}"
        );
        server.stop();
    }

    #[test]
    fn stop_watching_is_a_red_button_on_one_line_that_waits_for_save() {
        let (_s, server) = started();
        let script = r#"
  const row = document.querySelector('.repo-row');
  const card = row.querySelector('details');
  card.open = true;
  const stop = row.querySelector('[data-stop-repo]');
  const out = {};
  out.text = stop.textContent.trim();
  out.danger = stop.classList.contains('danger');
  out.oneLine = stop.getBoundingClientRect().height < 40;
  out.inValueColumn = stop.getBoundingClientRect().left >= row.querySelector('input[name="repos.name"]').getBoundingClientRect().left - 1;
  // a new repo says its own name
  document.getElementById('repo-find').value = 'acme/ledger';
  document.getElementById('repo-add').click();
  const rows = document.querySelectorAll('#repo-list .repo-row');
  out.added = rows[rows.length - 1].querySelector('[data-stop-repo]').textContent.trim();
  // pressing it greys the row, closes the card and asks nothing
  stop.click();
  out.stopped = row.classList.contains('stopped');
  out.closed = !card.open;
  out.undo = !!row.querySelector('[data-undo-stop]');
  out.headInert = getComputedStyle(row.querySelector('summary')).pointerEvents;
  return out;"#;
        let Some(got) = browser::run(&server, "/settings/repos", script) else {
            return;
        };
        assert_eq!(got["text"], "Stop watching orders", "{got}");
        assert_eq!(got["danger"], true, "{got}");
        assert_eq!(got["oneLine"], true, "{got}");
        assert_eq!(got["inValueColumn"], true, "{got}");
        assert_eq!(got["added"], "Stop watching ledger", "{got}");
        assert_eq!(got["stopped"], true, "{got}");
        assert_eq!(got["closed"], true, "{got}");
        assert_eq!(got["undo"], true, "{got}");
        assert_eq!(
            got["headInert"], "none",
            "a stopped row's head is inert: {got}"
        );
        server.stop();
    }

    #[test]
    fn a_phone_card_has_no_sideways_scroll_with_the_switch_on_its_own_line() {
        let (_s, server) = started();
        let script = r#"
  const row = document.querySelector('.repo-row');
  row.querySelector('details').open = true;
  const sw = row.querySelector('.rsw');
  const head = row.querySelector('summary').getBoundingClientRect();
  return {scroll: document.documentElement.scrollWidth <= document.documentElement.clientWidth,
    below: sw.getBoundingClientRect().top >= head.bottom - 1, position: getComputedStyle(sw).position};"#;
        let Some(got) = browser::run_at(&server, "/settings/repos", 390, script) else {
            return;
        };
        assert_eq!(got["scroll"], true, "{got}");
        assert_eq!(got["position"], "static", "{got}");
        assert_eq!(got["below"], true, "{got}");
        server.stop();
    }

    #[test]
    fn every_label_in_the_card_stays_on_one_line() {
        let (_s, server) = started();
        let script = r#"
  const card = document.querySelector('.repo-row details');
  card.open = true;
  return [...card.querySelectorAll('.rfields > label')].map((label) => {
    const range = document.createRange();
    range.selectNodeContents(label.firstChild);
    return [label.firstChild.textContent.trim(), range.getClientRects().length];
  });"#;
        let Some(got) = browser::run(&server, "/settings/repos", script) else {
            return;
        };
        let labels = got.as_array().unwrap();
        assert_eq!(labels.len(), 4, "{got}");
        for one in labels {
            assert_eq!(one[1], 1, "{} wraps: {got}", one[0]);
        }
        server.stop();
    }

    /// The Auto review box in a repo row is the same box as every other Settings checkbox (`.cb`): not the browser's own.
    #[test]
    fn the_repo_rows_checkbox_looks_like_the_checkboxes_of_a_group() {
        let (_s, server) = started();
        let script = r#"
  const box = [...document.querySelectorAll('input.cb:checked')][0];
  const look = getComputedStyle(box);
  const after = getComputedStyle(box, '::after');
  return {found: !!box, look: ['appearance', 'width', 'height', 'borderTopWidth', 'borderTopColor', 'borderRadius', 'backgroundColor']
    .map((key) => look[key]), tick: [after.content, after.borderRightColor, after.transform]};"#;
        let (Some(row), Some(group)) = (
            browser::run(&server, "/settings/repos", script),
            browser::run(&server, "/settings/automation", script),
        ) else {
            return;
        };
        assert_eq!(row["found"], true, "{row}");
        assert_eq!(group["found"], true, "{group}");
        assert_eq!(row["look"][0], "none", "not the browser's own box: {row}");
        assert_eq!(row["look"], group["look"], "{row} / {group}");
        assert_eq!(row["tick"], group["tick"], "{row} / {group}");
        server.stop();
    }
}

mod ticket_expand {
    //! Expand on My tickets (`ui/ticketside/ticketside.js`, `ui/viewdialog/viewdialog.js`, `ui/mytickets/mytickets.js`,
    //! `ui/ticketmenu/ticketmenu.js`, `ui/jiracomments/jiracomments.js`): the side column's Expand and the row's ⋯ line "Expand"
    //! open the whole ticket in the big dialog, closed by Escape with the focus back; a reply sits under its first comment in
    //! the column and in the dialog, and an orphan reply draws top level. `ui/sessionview/sessionview.js` shares the dialog
    //! (its own test: `session_view.rs`). Runs in headless Chrome against the real server.
    use crate::common;

    use common::browser;
    use common::server::Server;
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}]}"#;

    #[test]
    fn expand_opens_the_ticket_in_a_dialog_with_replies_under_their_first_comment() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let server = Server::start(&s, &[]);
        let later = browser::body_of(server.api("GET", "/api/later?name=mytickets", &json!({})));
        let script = format!(
            r#"
  const LATER = {later}, real0 = window.fetch.bind(window);
  window.fetch = async (url, options = {{}}) => String(url).split('?')[0].endsWith('/api/later') ? Response.json(LATER) : real0(url, options);
  await later('mytickets');
  const doc = text => ({{type: 'doc', version: 1, content: [{{type: 'paragraph', content: [{{type: 'text', text}}]}}]}});
  const comment = (id, who, parent) => Object.assign({{key: 'API-1', id, who, ago: '', full: '2026-11-0' + id, url: '#', body: doc('said by ' + who)}}, parent ? {{parent}} : {{}});
  const readComments = async () => ({{ok: true, rows: [comment('1', 'Root'), comment('2', 'Reply', '1'), comment('3', 'Orphan', '9')]}});
  const row = {{key: 'API-1', title: 'A ticket', url: '#', status: 'In Progress', tone: 'prog', points: '', priority: '= Medium', ptone: 'medium',
    hover: '', now: null, button: null, menu: [], jira: null, side: {{type: 'Story', decisions: null}}, subtasks: []}};
  const answer = {{login: true, lastRead: '', note: '', stale: false, refused: false, count: 1, points: true, flow: {{plan: true}},
    groups: [{{id: 'open', title: '', note: '', rows: [row], fold: false}}]}};
  document.querySelector('.grid').classList.add('wide');
  myTickets.draw(document.getElementById('prs'), {{answer, local: true, readComments}});
  await sleep(100);
  ticketSide.choose('API-1');
  const wait = async what => {{ for (let i = 0; i < 60 && !what(); i++) await sleep(50); }};
  const who = (root, name) => [...root.querySelectorAll('.cm')].find(c => c.querySelector('b').textContent === name);
  const under = (root, name) => !!(who(root, name) && who(root, name).closest('.jcreplies'));
  const out = {{}};
  const side = document.getElementById('ticketSide');
  await wait(() => who(side, 'Reply'));
  out.sideReply = under(side, 'Reply'); out.sideRoot = !under(side, 'Root'); out.sideOrphan = !under(side, 'Orphan');
  const button = side.querySelector('.tsexpand');
  button.focus(); button.click();
  const view = document.getElementById('ticketView');
  await wait(() => view && view.classList.contains('open') && who(view, 'Reply'));
  out.opened = !!view && view.classList.contains('open');
  out.key = !!view.querySelector('.svhead a'); out.noHead = !view.querySelector('.tshead');
  out.viewReply = under(view, 'Reply'); out.viewOrphan = !under(view, 'Orphan'); out.sideStays = !side.hidden && !!side.querySelector('.tstitle');
  window.dispatchEvent(new KeyboardEvent('keydown', {{key: 'Escape', bubbles: true}}));
  out.closed = !view.classList.contains('open'); out.focusBack = document.activeElement === button;
  document.querySelector('.cbmorebtn').click();
  await wait(() => document.querySelector('.cbmenu'));
  [...document.querySelectorAll('.cbmenu button')].find(b => b.textContent === 'Expand').click();
  await wait(() => view.classList.contains('open'));
  out.menuOpens = view.classList.contains('open');
  window.dispatchEvent(new KeyboardEvent('keydown', {{key: 'Escape', bubbles: true}}));
  out.menuFocusBack = document.activeElement === document.querySelector('.cbmorebtn');
  const other = viewDialog.made('otherView', () => viewDialog.card('<b>Other</b>'));
  viewDialog.open(other, null);
  ticketSide.hide();
  out.otherStays = other.classList.contains('open');
  return out;"#
        );
        let Some(got) = browser::run(&server, "/", &script) else {
            return;
        };
        for field in [
            "sideReply",
            "sideRoot",
            "sideOrphan",
            "opened",
            "key",
            "noHead",
            "viewReply",
            "viewOrphan",
            "sideStays",
            "closed",
            "focusBack",
            "menuOpens",
            "menuFocusBack",
            "otherStays",
        ] {
            assert_eq!(got[field], true, "{field}: {got}");
        }
    }
}

mod ticket_row_chat {
    //! Chat on the opened My tickets row (`ui/ticketside/ticketside.js`, `ui/ticketchat/ticketchat.js`): every ticket's side
    //! column has it, it opens the Ticket chat with its box on while the chat has not ended, and Send posts the message
    //! (the server starts the session). Runs in headless Chrome against the real server, the chat's calls answered by the test.
    use crate::common;

    use common::browser;
    use common::server::Server;
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/api", "name": "api"}]}"#;

    #[test]
    fn chat_on_the_opened_row_opens_the_ticket_chat_and_send_posts_to_a_stopped_chat() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let server = Server::start(&s, &[]);
        let later = browser::body_of(server.api("GET", "/api/later?name=mytickets", &json!({})));
        let script = format!(
            r#"
  const LATER = {later}, real0 = window.fetch.bind(window);
  window.fetch = async (url, options = {{}}) => String(url).split('?')[0].endsWith('/api/later') ? Response.json(LATER) : real0(url, options);
  await later('mytickets');
  let state = 'stopped', hold = '';
  const sends = [], real = window.fetch.bind(window);
  window.fetch = async (url, options = {{}}) => {{
    const path = String(url).split('?')[0];
    if (path.endsWith('/api/chat/open')) return Response.json({{ok: true, chat: {{id: 'c1'}}}});
    if (path.endsWith('/api/chat/send')) {{ sends.push(JSON.parse(options.body)); return Response.json({{ok: true}}); }}
    if (path.endsWith('/api/chat/seen')) return Response.json({{ok: true}});
    if (path.endsWith('/api/ticketchat')) return Response.json({{ok: true, chats: {{}}}});
    if (path.endsWith('/api/chat')) return Response.json({{ok: true, chat: {{id: 'c1', spec: 'Ticket', state, hold, view: '', settles: [], buttons: {{}}}}, messages: [], live: null, noAnswer: false, seen: 0}});
    return real(url, options);
  }};
  const row = (key, status, now) => ({{key, title: 'A ticket ' + key, url: '#', status, tone: 'prog', priority: '= Medium', ptone: 'medium', onPrs: now ? '#my-prs' : '',
    side: {{type: 'Story', decisions: null}}, subtasks: []}});
  const rows = [row('API-1', 'In Progress', true), row('API-2', 'In Progress', false), row('API-3', 'Testing', false)];
  document.querySelector('.grid').classList.add('wide');
  ticketSide.place(document.getElementById('prs'), {{groups: [{{rows}}], login: true, again() {{}}, onDecide: async () => ({{ok: true}}), stamp: '', readComments: async () => ({{ok: true, rows: []}})}});
  const out = {{shows: {{}}}};
  const wait = async what => {{ for (let i = 0; i < 60 && !what(); i++) await sleep(50); }};
  const box = () => document.querySelector('#sideChat textarea');
  const openIt = async key => {{ ticketSide.choose(key); await sleep(20); const b = document.querySelector('#ticketSide .tschat'); out.shows[key] = !!b; if (b) b.click(); await wait(box); await sleep(150); }};
  for (const key of ['API-1', 'API-2', 'API-3']) {{ await openIt(key); out.shows[key + 'box'] = box() ? !box().disabled : null; ticketSide.choose('API-1'); ticketSide.choose(key); sideChat.close(); }}
  await openIt('API-2');
  const area = box(); area.value = 'hello'; area.dispatchEvent(new Event('input', {{bubbles: true}})); await sleep(50);
  document.querySelector('#sideChat .cht-send').click(); await sleep(200);
  out.sends = sends;
  ticketSide.choose('API-3'); await sleep(50);
  out.closedByAnother = !document.getElementById('sideChat') || document.getElementById('sideChat').hidden;
  state = 'ended'; await openIt('API-3'); await sleep(100); out.endedBox = !!box();
  ticketSide.choose('API-1'); state = 'stopped'; hold = 'moving'; await openIt('API-1'); await wait(() => box() && box().disabled); out.moving = [!!box() && box().disabled, box() && box().placeholder];
  return out;"#
        );
        let Some(got) = browser::run(&server, "/", &script) else {
            return;
        };
        let shows = &got["shows"];
        for key in ["API-1", "API-2", "API-3"] {
            assert_eq!(shows[key], true, "Chat shows for {key}: {got}");
            assert_eq!(shows[format!("{key}box")], true, "its box is on: {got}");
        }
        assert_eq!(got["sends"].as_array().map(Vec::len), Some(1), "{got}");
        assert_eq!(got["sends"][0]["id"], "c1", "{got}");
        assert_eq!(got["sends"][0]["text"], "hello", "{got}");
        assert_eq!(got["closedByAnother"], true, "{got}");
        assert_eq!(got["endedBox"], false, "an ended chat has no box: {got}");
        assert_eq!(
            got["moving"],
            json!([true, "Its session starts in the new repo"]),
            "{got}"
        );
    }

    /// The side pane (`ui/sidechat/sidechat.js`) keeps an open chat while the address stays on My tickets or My PRs, and
    /// closes it when the address leaves both.
    #[test]
    fn an_open_chat_stays_on_my_tickets_and_closes_on_another_tab() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let server = Server::start(&s, &[]);
        let later = browser::body_of(server.api("GET", "/api/later?name=mytickets", &json!({})));
        let script = r#"
  const LATER = __LATER__, real = window.fetch.bind(window);
  window.fetch = async (url, options = {}) => {
    const path = String(url).split('?')[0];
    if (path.endsWith('/api/later')) return Response.json(LATER);
    if (path.endsWith('/api/chat/open')) return Response.json({ok: true, chat: {id: 'c1'}});
    if (path.endsWith('/api/chat/seen')) return Response.json({ok: true});
    if (path.endsWith('/api/ticketchat')) return Response.json({ok: true, chats: {}});
    if (path.endsWith('/api/chat')) return Response.json({ok: true, chat: {id: 'c1', spec: 'Ticket', state: 'stopped', hold: '', view: '', settles: [], buttons: {}}, messages: [], live: null, noAnswer: false, seen: 0});
    return real(url, options);
  };
  await later('mytickets');
  const out = {};
  const at = async hash => { if (!sideChat.openKey()) sideChat.open('API-2'); location.hash = hash; await sleep(300); return sideChat.openKey(); };
  out.tickets = await at('#my-tickets');
  out.prs = await at('#my-prs');
  out.other = await at('#recent');
  return out;"#
        .replace("__LATER__", &later);
        let Some(got) = browser::run(&server, "/", &script) else {
            return;
        };
        assert_eq!(got["tickets"], "API-2", "it stays on My tickets: {got}");
        assert_eq!(got["prs"], "API-2", "it stays on My PRs: {got}");
        assert_eq!(got["other"], "", "another tab closes it: {got}");
    }
}

mod title_rename {
    //! A double-click on the dashboard's title turns it into a field in place (the maintainer, 2026-11-06: "double click
    //! from main page on the title should make it an input, editable with an underline, but keep the font style and size as
    //! it was when not editable, out would be like a preview before hitting enter and saving"). The field has the title's
    //! font, size, weight and colour and the solid underline of the typed fields. Enter and a click away save through
    //! Settings' save (the Title setting), Escape restores, an empty title keeps the old one (the maintainer, 2026-11-06:
    //! "no keep it as in finder"). Each runs in headless Chrome against the real server (`common/browser.rs`).
    use crate::common;

    use common::browser;
    use common::server::Server;
    use common::PRW;
    use serde_json::json;
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "title": "Team PR watch", "repos": [{"repo": "acme/api", "name": "api"}], "check_interval": 90}"#;

    /// The page asks nothing of a server in a test (its origin is a file's): the saves are kept, the rest never answers.
    const SCRIPT: &str = r#"
  const calls = [];
  window.fetch = (url, options = {}) => {
    if (!String(url).includes('/settings/')) return new Promise(() => {});
    calls.push([String(url).replace(/[?&]t=\w+/, ''), options.body ? String(options.body) : '']);
    return Promise.resolve({ ok: true, text: async () => '<main></main>', json: async () => ({ ok: true }) });
  };
  const h1 = document.getElementById('title');
  h1.textContent = 'Team PR watch';
  const look = el => { const s = getComputedStyle(el); return [s.fontSize, s.fontWeight, s.fontFamily, s.color, s.letterSpacing, s.lineHeight]; };
  const field = () => h1.querySelector('input');
  const open = () => h1.dispatchEvent(new MouseEvent('dblclick', { bubbles: true, cancelable: true }));
  const type = text => { const f = field(); f.value = text; f.dispatchEvent(new Event('input', { bubbles: true })); };
  const out = { hover: h1.title, before: look(h1) };

  open(); await sleep(20);
  out.field = !!field();
  const s = getComputedStyle(field());
  out.during = look(field());
  out.underline = [s.borderBottomStyle, s.borderBottomWidth, s.borderTopStyle === 'none' || s.borderTopColor === 'rgba(0, 0, 0, 0)'];
  const probe = document.createElement('i'); probe.style.color = 'var(--hl)'; document.body.append(probe);
  out.accent = [document.activeElement === field(), s.borderBottomColor === getComputedStyle(probe).color];
  out.start = field().value;
  type('Harbour PR watch'); await sleep(20);
  out.preview = [field().value, calls.length];

  press(field(), 'Enter'); await sleep(50);
  out.saved = [!!field(), h1.textContent, document.title, calls.slice()];

  open(); await sleep(20); type('Not this'); press(field(), 'Escape'); await sleep(20);
  out.escaped = [!!field(), h1.textContent, calls.length];

  open(); await sleep(20); type('   '); press(field(), 'Enter'); await sleep(20);
  out.empty = [!!field(), h1.textContent, calls.length];

  open(); await sleep(20); field().focus(); type('Away PR watch'); field().blur(); await sleep(50);
  out.away = [!!field(), h1.textContent, calls.length, calls[calls.length - 1]];
  return out;"#;

    #[test]
    fn a_double_click_on_the_title_edits_it_in_place_and_enter_or_a_click_away_saves() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let server = Server::start(&s, &[]);
        let Some(got) = browser::run(&server, "/", SCRIPT) else {
            return;
        };
        assert_eq!(got["hover"], "Double-click to rename", "{got}");
        assert_eq!(got["field"], true, "a double-click makes a field: {got}");
        assert_eq!(
            got["during"], got["before"],
            "same font, size, weight and colour: {got}"
        );
        assert_eq!(
            got["underline"],
            json!(["solid", "1px", true]),
            "a solid underline, no box: {got}"
        );
        assert_eq!(
            got["accent"],
            json!([true, true]),
            "its line is the theme's accent while it is focused: {got}"
        );
        assert_eq!(got["start"], "Team PR watch", "{got}");
        assert_eq!(
            got["preview"],
            json!(["Harbour PR watch", 0]),
            "typing saves nothing: {got}"
        );
        let save = json!(["/settings/general/save", "title=Harbour+PR+watch"]);
        assert_eq!(
            got["saved"],
            json!([
                false,
                "Harbour PR watch",
                "Harbour PR watch",
                [save.clone()]
            ]),
            "Enter saves once and shows the title: {got}"
        );
        assert_eq!(
            got["escaped"],
            json!([false, "Harbour PR watch", 1]),
            "Escape restores: {got}"
        );
        assert_eq!(
            got["empty"],
            json!([false, "Harbour PR watch", 1]),
            "an empty title keeps the old one: {got}"
        );
        assert_eq!(
            got["away"],
            json!([
                false,
                "Away PR watch",
                2,
                ["/settings/general/save", "title=Away+PR+watch"]
            ]),
            "a click away saves: {got}"
        );
        // the request the page sent is what Settings' own save takes. A config that does not check is refused whole and the
        // answer shows its problems (the page then puts the old title back); a healthy one lands in config.json, and Undo
        // last save lists the old title
        let post = || {
            server.ask(
                "POST",
                &format!("/settings/general/save?t={}", server.token),
                &[
                    ("Origin", &format!("http://127.0.0.1:{}", server.port)),
                    ("Content-Type", "application/x-www-form-urlencoded"),
                ],
                "title=Harbour+PR+watch",
            )
        };
        let title = || -> String {
            let text = std::fs::read_to_string(s.state().join("config.json")).unwrap();
            serde_json::from_str::<serde_json::Value>(&text).unwrap()["title"]
                .as_str()
                .unwrap()
                .into()
        };
        let refused = post();
        assert!(
            refused.body.contains("role=\"alert\"><div>"),
            "problems shown: {}",
            refused.body
        );
        assert_eq!(title(), "Team PR watch", "a refused save writes nothing");
        s.world(
            &json!({"answers": [
                {"args": ["api", "user"], "stdout": "me\n"},
                {"args": ["api", "repos/acme/api"], "stdout": "{\"n\": \"acme/api\"}"},
            ]})
            .to_string(),
        );
        let sent = post();
        assert_eq!(sent.code, 200, "{}", sent.body);
        assert!(
            !sent.body.contains("role=\"alert\"><div>"),
            "no problems: {}",
            sent.body
        );
        assert_eq!(title(), "Harbour PR watch");
        let undo = server.page("/settings/general/undo");
        assert!(
            undo.body.contains("Team PR watch"),
            "Undo last save lists the old title: {}",
            undo.body
        );
    }
}
