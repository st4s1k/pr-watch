//! Settings' rows (part 2 of "Settings in Rust"), end to end: `prw` runs as a program in the sandbox with the fake gh.
//! Each repo is a row (Auto review, Short name, Host, Local folder, Auto-rebase check), each kind of session has a Model
//! and an Effort row, a repo is found by search, and Phone shows its address, Copy, QR and what blocks it. What a row
//! saves is what the old Save wrote for the same input (bin/settings/save.py and savecheck.py at v1.272.0).
use crate::common;

use std::fs;

use common::pages::{page, post};
use common::server::Server;
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

const LIST: &str =
    "user/repos?per_page=100&sort=pushed&affiliation=owner,collaborator,organization_member";
const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders", "auto_review": false, "review_level": "comments"}], "check_interval": 90}"#;
/// What a list of repos answers: one `owner/name<TAB>private` line each.
const SEEN: &str = "acme/orders\tfalse\nacme/billing\ttrue\nother/ledger\tfalse\n";
/// Save asks gh for each host's login and each repo at once, each call within gh's 20 s. The fake answers at once, but
/// in a loaded full run a start can take longer and the save is refused: here the limit is 50 s, within the client's 60.
const GH_LIMIT: (&str, &str) = ("PRW_GH_LIMIT_MS", "50000");

fn started() -> (Sandbox, Server) {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    s.world(
        &json!({"answers": [
            {"args": ["api", "user"], "stdout": "me\n"},
            {"args": ["api", LIST], "stdout": SEEN},
            {"args": ["api", "repos/acme/orders"], "stdout": "{\"n\": \"acme/orders\"}"},
            {"args": ["api", "repos/acme/billing"], "stdout": "{\"n\": \"acme/billing\"}"},
        ]})
        .to_string(),
    );
    let server = Server::start(&s, &[GH_LIMIT]);
    (s, server)
}

fn config(s: &Sandbox) -> Value {
    serde_json::from_str(&fs::read_to_string(s.state().join("config.json")).unwrap()).unwrap()
}

/// One repo's fields as the page posts them: the hidden repo, Auto review (off first, on when ticked) and the details.
fn row<'a>(repo: &'a str, review: bool, details: [&'a str; 4]) -> Vec<(&'static str, &'a str)> {
    let mut sent = vec![("repos.repo", repo), ("repos.auto_review", "0")];
    if review {
        sent.push(("repos.auto_review", "1"));
    }
    sent.extend(
        [
            "repos.name",
            "repos.host",
            "repos.folder",
            "repos.rebase_check",
        ]
        .into_iter()
        .zip(details),
    );
    sent
}

fn rows<'a>(list: Vec<Vec<(&'static str, &'a str)>>) -> Vec<(&'static str, &'a str)> {
    let mut sent = vec![("repos.rows", "1")];
    sent.extend(list.into_iter().flatten());
    sent
}

#[test]
fn each_repo_is_a_row_with_its_details_and_the_list_has_a_search() {
    let (_s, server) = started();
    let html = page(&server, "/settings/repos").body;
    assert!(
        !html.contains("<textarea id=\"f-repos\""),
        "no plain text area for repos"
    );
    for field in [
        "repos.repo",
        "repos.auto_review",
        "repos.name",
        "repos.host",
        "repos.folder",
        "repos.rebase_check",
    ] {
        assert!(
            html.contains(&format!("name=\"{field}\"")),
            "{field}: {html}"
        );
    }
    for label in [
        "Auto review",
        "Short name",
        "Host",
        "Local folder",
        "Auto-rebase check",
    ] {
        assert!(html.contains(label), "{label}");
    }
    // saved as off: the switch is not ticked
    assert!(
        !html.contains(
            "name=\"repos.auto_review\" value=\"1\" aria-label=\"Auto review acme/orders\" checked"
        ),
        "{html}"
    );
    assert!(html.contains("id=\"repo-find\"") && html.contains("id=\"repo-add\""));
    assert!(
        html.contains("id=\"repo-blank\""),
        "a blank row to add from"
    );
    server.stop();
}

#[test]
fn a_repo_row_saves_the_keys_the_old_save_wrote() {
    let (s, server) = started();
    let work = s.home().join("orders-clone");
    fs::create_dir_all(work.join(".git")).unwrap();
    let work = work.to_string_lossy().into_owned();
    let sent = rows(vec![
        // Auto review on again (no key written), a short name, a host, a folder, a check
        row(
            "acme/orders",
            true,
            ["ord", "ghe.example", &work, "make test"],
        ),
        // a repo added: only its name is written
        row("acme/billing", true, ["", "", "", ""]),
    ]);
    let saved = post(&server, "/settings/repos/save", &sent);
    assert_eq!(saved.code, 200, "{}", saved.body);
    assert!(saved.body.contains("Saved."), "{}", saved.body);
    let after = config(&s);
    assert_eq!(
        after["repos"],
        json!([
            {"repo": "acme/orders", "name": "ord", "review_level": "comments", "auto_rebase": {"check": "make test"},
             "folder": work, "host": "ghe.example"},
            {"repo": "acme/billing", "name": "billing"},
        ])
    );

    // Auto review off writes `false`; a host equal to the default is not written; a cleared check and folder go
    let sent = rows(vec![
        row("acme/orders", false, ["ord", "github.com", "", ""]),
        row("acme/billing", true, ["", "", "", ""]),
    ]);
    assert!(post(&server, "/settings/repos/save", &sent)
        .body
        .contains("Saved."));
    assert_eq!(
        config(&s)["repos"][0],
        json!({"repo": "acme/orders", "name": "ord", "review_level": "comments", "auto_review": false})
    );

    // Stop watching one: it is gone from the list, the other stays
    let sent = rows(vec![row("acme/billing", true, ["", "", "", ""])]);
    assert!(post(&server, "/settings/repos/save", &sent)
        .body
        .contains("Saved."));
    assert_eq!(
        config(&s)["repos"],
        json!([{"repo": "acme/billing", "name": "billing"}])
    );
    server.stop();
}

#[test]
fn a_repo_row_that_breaks_a_rule_is_refused_under_its_row_and_nothing_is_written() {
    let (s, server) = started();
    let before = fs::read_to_string(s.state().join("config.json")).unwrap();
    let nowhere = s.home().join("not-a-clone");
    let nowhere = nowhere.to_string_lossy().into_owned();
    let cases = [
        (
            row("acme/orders", true, ["orders", "", &nowhere, ""]),
            "is not a git folder",
            "folder",
        ),
        (
            row("acme/orders", true, ["bad name!", "", "", ""]),
            "short name must be unique",
            "name",
        ),
        (
            row("acme/orders", true, ["orders", "not a host", "", ""]),
            "host must be a host name",
            "host",
        ),
        (
            row("orders", true, ["orders", "", "", ""]),
            "owner/name",
            "",
        ),
    ];
    for (one, said, _) in cases {
        let refused = post(&server, "/settings/repos/save", &rows(vec![one]));
        assert_eq!(refused.code, 200, "{}", refused.body);
        assert!(refused.body.contains(said), "{said}: {}", refused.body);
        assert!(refused.body.contains("id=\"e-repo-0\""), "{}", refused.body);
        assert!(
            refused.body.contains("rdetails\" open") || said == "owner/name",
            "details open: {}",
            refused.body
        );
    }
    // no repo left is refused too
    let none = post(&server, "/settings/repos/save", &rows(vec![]));
    assert!(none.body.contains("add at least one repo"), "{}", none.body);
    assert_eq!(
        fs::read_to_string(s.state().join("config.json")).unwrap(),
        before
    );
    server.stop();
}

#[test]
fn the_search_finds_your_repos_by_name_and_a_failed_ask_says_why() {
    let (_s, server) = started();
    let found = page(&server, "/settings/repos/search?q=bill").body;
    assert!(found.contains("data-repo=\"acme&#x2f;billing\""), "{found}");
    assert!(found.contains("private"), "{found}");
    assert!(
        !found.contains("acme/orders") && !found.contains("other/ledger"),
        "{found}"
    );
    let none = page(&server, "/settings/repos/search?q=").body;
    assert!(!none.contains("data-repo"), "{none}");
    server.stop();

    // gh cannot list: the reason is shown
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    s.world(&json!({"answers": [{"args": ["api", LIST], "code": 1, "stderr": "HTTP 401: Bad credentials"}]}).to_string());
    let server = Server::start(&s, &[]);
    let said = page(&server, "/settings/repos/search?q=bill").body;
    assert!(said.contains("Bad credentials"), "{said}");
    server.stop();
}

#[test]
fn a_search_that_finds_nothing_says_so_and_how_to_add_the_repo() {
    let (_s, server) = started();
    let nothing = page(&server, "/settings/repos/search?q=zzz").body;
    assert!(nothing.contains("No repo of yours has"), "{nothing}");
    assert!(nothing.contains("zzz"), "{nothing}");
    assert!(!nothing.contains("data-repo"), "{nothing}");
    // a search that finds one, and an empty box, say nothing of it
    for asked in ["bill", ""] {
        let said = page(&server, &format!("/settings/repos/search?q={asked}")).body;
        assert!(!said.contains("No repo of yours"), "{asked:?}: {said}");
    }
    server.stop();

    // gh cannot list: only the reason is shown, never "no repo"
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    s.world(&json!({"answers": [{"args": ["api", LIST], "code": 1, "stderr": "HTTP 401: Bad credentials"}]}).to_string());
    let server = Server::start(&s, &[]);
    let said = page(&server, "/settings/repos/search?q=zzz").body;
    assert!(said.contains("Bad credentials"), "{said}");
    assert!(!said.contains("No repo of yours"), "{said}");
    server.stop();
}

const KINDS: [&str; 10] = [
    "full",
    "recheck",
    "mine_first",
    "mine_recheck",
    "description",
    "conflict",
    "checks",
    "channel",
    "planning",
    "building",
];

#[test]
fn each_kind_of_session_has_a_model_and_an_effort_row_saved_under_its_own_key() {
    let (s, server) = started();
    let html = page(&server, "/settings/reviews").body;
    for kind in KINDS {
        for field in ["model", "effort"] {
            assert!(
                html.contains(&format!("name=\"auto_review.models.{kind}.{field}\"")),
                "{kind} {field}"
            );
        }
    }
    for label in [
        "Full review of others' PRs",
        "Failing-check pass",
        "Planning a ticket",
        "Building a ticket",
    ] {
        assert!(
            html.contains(&label.replace('\'', "&#x27;")) || html.contains(label),
            "{label}"
        );
    }
    assert!(
        html.contains("Default · Opus 5.5")
            && html.contains("Default · Claude Code&#x27;s")
            && html.contains("Fable")
            && html.contains("Extra high")
    );

    // posted as the page does, the unchanged rows at "default": only the two changed are written
    let mut sent: Vec<(String, &str)> = Vec::new();
    for kind in KINDS {
        let (model, effort) = match kind {
            "conflict" => ("opus", "high"),
            "planning" => ("sonnet", "default"),
            _ => ("default", "default"),
        };
        sent.push((format!("auto_review.models.{kind}.model"), model));
        sent.push((format!("auto_review.models.{kind}.effort"), effort));
    }
    let sent: Vec<(&str, &str)> = sent.iter().map(|(k, v)| (k.as_str(), *v)).collect();
    let saved = post(&server, "/settings/reviews/save", &sent);
    assert!(saved.body.contains("Saved."), "{}", saved.body);
    let models = config(&s)["auto_review"]["models"].clone();
    assert_eq!(
        models["conflict"],
        json!({"model": "opus", "effort": "high"})
    );
    assert_eq!(models["planning"]["model"], json!("sonnet"));
    assert!(
        models["full"].is_null(),
        "an unchanged kind keeps Claude Code's own: {models}"
    );
    // what a session reads for them (Claude Code's own for a row left at default)
    let again = page(&server, "/settings/reviews").body;
    assert!(
        again.contains("<option value=\"opus\" selected>Opus</option>"),
        "{again}"
    );
    server.stop();
}

/// A Wi-Fi network this computer is on, as `PRW_NETWORK` names it.
const WIFI: &str = r#"{"ip": "::1", "cidr": "::1/128", "kind": "Wi-Fi", "local_name": ""}"#;

/// A server whose local network is `network` (the JSON `PRW_NETWORK` stands for), and that lets this computer in as a phone.
fn phone_server(s: &Sandbox, network: &str) -> Server {
    let file = s.state().join("network.json");
    fs::write(&file, network).unwrap();
    let file = file.to_string_lossy();
    Server::start(
        s,
        &[("PRW_NETWORK", &file), ("PRW_PHONE_CLIENTS", "::1/128")],
    )
}

#[test]
fn phone_shows_its_address_copy_and_qr_when_on_and_what_blocks_it_when_not() {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    let server = phone_server(&s, WIFI);
    let off = page(&server, "/settings/phone").body;
    assert!(
        off.contains("id=\"phone-box\"") && !off.contains("id=\"phone-url\""),
        "{off}"
    );

    let on = post(&server, "/settings/phone/switch", &[("on", "1")]);
    assert_eq!(on.code, 200, "{}", on.body);
    assert!(
        on.body.contains("id=\"phone-url\"") && on.body.contains(&format!("t={}", server.token)),
        "{}",
        on.body
    );
    assert!(on.body.contains("id=\"phone-copy\""), "{}", on.body);
    assert!(on.body.contains("<svg"), "the QR code: {}", on.body);
    assert!(on.body.contains("Listening on"), "{}", on.body);
    assert_eq!(config(&s)["phone_access"], json!(true));
    assert!(page(&server, "/settings/phone")
        .body
        .contains("id=\"phone-url\""));

    let off = post(&server, "/settings/phone/switch", &[("on", "0")]);
    assert!(!off.body.contains("id=\"phone-url\""), "{}", off.body);
    assert_eq!(config(&s)["phone_access"], json!(false));
    server.stop();

    // no network: the switch says what blocks it and nothing changes
    let server = phone_server(&s, r#"{"ip": ""}"#);
    let blocked = post(&server, "/settings/phone/switch", &[("on", "1")]);
    assert!(
        blocked.body.contains("no Wi-Fi or network address"),
        "{}",
        blocked.body
    );
    assert!(!blocked.body.contains("id=\"phone-url\""));
    assert_eq!(config(&s)["phone_access"], json!(false));
    server.stop();
}

#[test]
fn a_refused_phone_switch_keeps_its_reason_until_the_next_press() {
    const ASKS_AGAIN: &str = "hx-trigger=\"every 5s\"";
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    // no network: the box with the reason stops asking for its state, which would draw it again without the reason
    let server = phone_server(&s, r#"{"ip": ""}"#);
    let refused = post(&server, "/settings/phone/switch", &[("on", "1")]);
    assert!(
        refused.body.contains("no Wi-Fi or network address"),
        "{}",
        refused.body
    );
    assert!(!refused.body.contains(ASKS_AGAIN), "{}", refused.body);
    server.stop();

    // on: it follows the listener, and has the red line a press with no answer writes into
    let server = phone_server(&s, WIFI);
    let on = post(&server, "/settings/phone/switch", &[("on", "1")]);
    assert!(on.body.contains(ASKS_AGAIN), "{}", on.body);
    assert!(
        on.body.contains("class=\"err\" role=\"alert\""),
        "{}",
        on.body
    );
    // off: nothing to follow
    let off = post(&server, "/settings/phone/switch", &[("on", "0")]);
    assert!(!off.body.contains(ASKS_AGAIN), "{}", off.body);
    server.stop();
}
