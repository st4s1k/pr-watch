//! A Sessions row's buttons act on that row's own session: the page sends the row's record id as `session`, and the
//! terminal and the export take exactly that record, not the newest session of its PR and not a Claude id.
use crate::common;

use common::server::Server;
use common::World;
use serde_json::json;

const CONFIG: &str = r#"{"repos": [{"repo": "acme/orders"}], "me": "me", "session_list": true}"#;
const REVIEW: &str = "review-orders-121";
const FIX: &str = "fix-API-1-orders-121";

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
    assert_eq!(id, "plan-ABC-5012");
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
        ("plan session", "plan-ABC-5012"),
    ] {
        assert_eq!(
            by(part)["sent"],
            json!({"term": id, "export": id}),
            "{part}: {got}"
        );
    }
    server.stop();
}
