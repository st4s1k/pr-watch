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
        serde_json::from_str(&fs::read_to_string(s.state().join("config.json")).unwrap()).unwrap();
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
