//! Settings' fields as htmx (part 4 of the first run, Settings and install), end to end: `prw` runs as a program in the
//! sandbox with the fake gh. Each field shows what is saved, is checked as you type, and Save shows only after a
//! change; a refused save opens its fold and writes nothing; Search keeps the matching fields; Jira waits behind one
//! line; Undo puts the last save back; the look is kept in the page's memory, not in config.json.
use crate::common;

use std::fs;

use common::server::{Reply, Server};
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

const FORM: (&str, &str) = ("Content-Type", "application/x-www-form-urlencoded");
const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders", "auto_review": false}], "check_interval": 90}"#;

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

fn started() -> (Sandbox, Server) {
    let s = Sandbox::new(PRW);
    s.config(CONFIG);
    world(&s);
    let server = Server::start(&s, &[]);
    (s, server)
}

fn page(server: &Server, path: &str) -> Reply {
    server.get(&format!(
        "{path}{}t={}",
        common::server::join(path),
        server.token
    ))
}

fn encode(text: &str) -> String {
    text.bytes()
        .map(|b| match b {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'.' | b'_' | b'-' => {
                char::from(b).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

/// A post as htmx sends a form: from the page's own origin, with the fields as pairs.
fn post(server: &Server, path: &str, fields: &[(&str, &str)]) -> Reply {
    let origin = format!("http://127.0.0.1:{}", server.port);
    let path = format!("{path}?t={}", server.token);
    let body: Vec<String> = fields
        .iter()
        .map(|(k, v)| format!("{}={}", encode(k), encode(v)))
        .collect();
    let headers = [("Origin", origin.as_str()), ("HX-Request", "true"), FORM];
    server.ask("POST", &path, &headers, &body.join("&"))
}

fn config(s: &Sandbox) -> Value {
    serde_json::from_str(&fs::read_to_string(s.state().join("config.json")).unwrap()).unwrap()
}

fn is_open(html: &str) -> bool {
    html.split_once("<details class=\"advanced\"")
        .is_some_and(|(_, fold)| fold.split('>').next().unwrap().contains(" open"))
}

/// The names a page shows as fields.
fn fields(html: &str) -> Vec<String> {
    html.split("<div class=\"field")
        .skip(1)
        .filter_map(|field| field.split("data-name=\"").nth(1))
        .map(|name| name.split('"').next().unwrap().to_string())
        .collect()
}

#[test]
fn a_field_shows_what_is_saved_is_checked_as_you_type_and_save_shows_after_a_change() {
    let (_s, server) = started();
    let reply = page(&server, "/settings/checking");
    assert_eq!(reply.code, 200, "{}", reply.body);
    // What is saved is chosen; a value no preset has reads Other, with its number; help is a line under the field.
    assert!(
        reply
            .body
            .contains(r#"<option value="other" selected>Other</option>"#)
            && reply.body.contains(r#"<input type="hidden" name="check_interval" value="90">"#)
            && reply.body.contains(r#"class="tnum" placeholder="custom" min="0" step="any" aria-label="Check PRs every, a number" value="1.5""#),
        "{}",
        reply.body
    );
    assert!(reply
        .body
        .contains(r#"<div class="fhelp">How often PR Watch looks at GitHub for new PR events."#));
    assert!(reply.body.contains(r#"name="notifications.on""#));
    assert!(
        !reply.body.contains("id=\"save-checking\""),
        "no Save before a change"
    );
    assert!(!reply.body.contains("localStorage"));

    let same = post(
        &server,
        "/settings/checking/check",
        &[
            ("check_interval", "90"),
            ("notifications.on", "0"),
            ("notifications.on", "1"),
        ],
    );
    assert_eq!(same.code, 200, "{}", same.body);
    assert!(same.body.contains("hx-swap-oob"), "{}", same.body);
    assert!(!same.body.contains("id=\"save-checking\""), "{}", same.body);

    let changed = post(
        &server,
        "/settings/checking/check",
        &[("check_interval", "300")],
    );
    assert!(
        changed.body.contains("id=\"save-checking\""),
        "{}",
        changed.body
    );
    assert!(
        changed
            .body
            .contains("hx-post=\"/settings/checking/save?t="),
        "{}",
        changed.body
    );

    let wrong = post(
        &server,
        "/settings/checking/check",
        &[("check_interval", "10")],
    );
    assert!(
        wrong.body.contains(
            r#"id="e-check_interval" hx-swap-oob="true">at least half a minute, or Manual</div>"#
        ),
        "{}",
        wrong.body
    );
    server.stop();
}

#[test]
fn save_writes_config_json_and_undo_puts_the_last_save_back() {
    let (s, server) = started();
    let saved = post(
        &server,
        "/settings/checking/save",
        &[
            ("check_interval", "300"),
            ("notifications.on", "0"),
            ("working_hours.on", "0"),
            ("working_hours.from", "08:00"),
            ("working_hours.to", "19:00"),
        ],
    );
    assert_eq!(saved.code, 200, "{}", saved.body);
    assert!(saved.body.contains("Saved."), "{}", saved.body);
    let after = config(&s);
    assert_eq!(after["check_interval"], json!(300));
    assert_eq!(after["notifications"]["on"], json!(false));
    assert!(s.state().join("config.json.bak").exists());
    assert!(
        !saved.body.contains("id=\"save-checking\""),
        "saved: nothing left to save"
    );
    assert!(
        saved.body.contains("id=\"undo-checking\""),
        "{}",
        saved.body
    );

    let undone = post(&server, "/settings/checking/undo", &[]);
    assert_eq!(undone.code, 200, "{}", undone.body);
    assert!(undone.body.contains("Undone"), "{}", undone.body);
    assert_eq!(config(&s)["check_interval"], json!(90));
    // A save that changes nothing says so and writes nothing.
    let before = fs::read_to_string(s.state().join("config.json")).unwrap();
    let nothing = post(
        &server,
        "/settings/checking/save",
        &[("check_interval", "90")],
    );
    assert!(
        nothing.body.contains("Nothing changed."),
        "{}",
        nothing.body
    );
    assert_eq!(
        fs::read_to_string(s.state().join("config.json")).unwrap(),
        before
    );
    server.stop();
}

#[test]
fn a_custom_interval_saved_once_stays_in_its_list_after_a_preset_is_picked() {
    let (_s, server) = started();
    for seconds in ["420", "300"] {
        let saved = post(
            &server,
            "/settings/checking/save",
            &[("check_interval", seconds)],
        );
        assert!(saved.body.contains("Saved."), "{}", saved.body);
    }
    let checking = page(&server, "/settings/checking").body;
    assert!(
        checking.contains(r#"<option value="420" title="">7 min</option>"#)
            && checking.contains(r#"<option value="other" hidden>Other</option>"#),
        "{checking}"
    );
    for seconds in ["7200", "3600"] {
        let saved = post(
            &server,
            "/settings/general/save",
            &[("merged_keep", seconds)],
        );
        assert!(saved.body.contains("Saved."), "{}", saved.body);
    }
    let general = page(&server, "/settings/general").body;
    assert!(
        general.contains(r#"<option value="7200" title="">2 h</option>"#),
        "{general}"
    );
    server.stop();
}

#[test]
fn a_list_remembers_the_last_three_custom_values_and_never_the_after_hours_one() {
    let (_s, server) = started();
    for seconds in ["420", "450", "480", "510"] {
        post(
            &server,
            "/settings/checking/save",
            &[("check_interval", seconds), ("after_hours_interval", "540")],
        );
    }
    let checking = page(&server, "/settings/checking").body;
    let listed =
        |seconds: &str| checking.contains(&format!(r#"<option value="{seconds}" title="""#));
    assert!(
        !listed("420") && listed("450") && listed("480") && listed("510"),
        "{checking}"
    );
    // The after-hours list keeps the presets only.
    assert_eq!(
        checking.matches(r#"<option value="540""#).count(),
        0,
        "{checking}"
    );
    server.stop();
}

#[test]
fn a_refused_save_from_under_advanced_opens_the_fold_and_writes_nothing() {
    let (s, server) = started();
    let before = fs::read_to_string(s.state().join("config.json")).unwrap();
    let refused = post(
        &server,
        "/settings/reviews/save",
        &[("auto_review.quiet_minutes", "abc")],
    );
    assert_eq!(refused.code, 200, "{}", refused.body);
    assert!(is_open(&refused.body), "{}", refused.body);
    assert!(
        refused
            .body
            .contains("a whole number of minutes, 0 or more"),
        "{}",
        refused.body
    );
    assert!(
        refused.body.contains(r#"value="abc""#),
        "what was typed stays"
    );
    assert_eq!(
        fs::read_to_string(s.state().join("config.json")).unwrap(),
        before
    );
    server.stop();
}

#[test]
fn search_keeps_the_matching_fields_and_opens_the_fold_they_sit_in() {
    let (_s, server) = started();
    let found = page(&server, "/settings/reviews?find=Goes+first");
    assert_eq!(
        fields(&found.body),
        ["Goes first after waiting"],
        "{}",
        found.body
    );
    assert!(is_open(&found.body), "a match under Advanced opens it");
    assert!(
        found.body.contains("find=Goes%20first"),
        "the links keep the search"
    );
    assert!(found.body.contains(r#"<span class="hits">1</span>"#));

    let shown = page(&server, "/settings/general?find=theme");
    assert_eq!(fields(&shown.body), ["Theme"]);
    assert!(!is_open(&shown.body));
    let none = page(&server, "/settings/general?find=zzzz");
    assert!(
        none.body.contains("No setting here matches"),
        "{}",
        none.body
    );
    assert!(fields(&none.body).is_empty());
    server.stop();
}

#[test]
fn a_search_for_auto_merge_or_squash_finds_the_merge_method() {
    let (_s, server) = started();
    for word in ["auto-merge", "squash"] {
        let found = page(&server, &format!("/settings/mine?find={word}"));
        assert_eq!(
            fields(&found.body),
            ["Merge my PRs with"],
            "{word}: {}",
            found.body
        );
    }
    let none = page(&server, "/settings/mine?find=zzzz");
    assert!(fields(&none.body).is_empty(), "{}", none.body);
    server.stop();
}

#[test]
fn a_search_for_clone_finds_update_from_branch() {
    let (_s, server) = started();
    let found = page(&server, "/settings/advanced?find=clone");
    assert_eq!(
        fields(&found.body),
        ["Update from branch"],
        "{}",
        found.body
    );
    server.stop();
}

#[test]
fn jira_waits_behind_one_line_until_it_is_connected() {
    let s = Sandbox::new(PRW);
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "jira_site": "https://acme.example"}"#);
    world(&s);
    let server = Server::start(&s, &[]);
    for (section, line, gone) in [
        ("automation", "Your tickets", "Plan by itself"),
        ("tickets", "Jira moves", "tickets.jira_moves.start.status"),
    ] {
        let body = page(&server, &format!("/settings/{section}")).body;
        assert!(
            body.contains(&format!(
                r#"class="field jira-line" id="{}""#,
                line.to_lowercase().replace(' ', "-")
            )),
            "{section}: {body}"
        );
        assert!(body.contains("href=\"/settings/jira?t="), "{section}");
        assert!(!body.contains(gone), "{section}");
    }
    server.stop();

    s.jira_login();
    let server = Server::start(&s, &[]);
    let automation = page(&server, "/settings/automation").body;
    assert!(
        fields(&automation).contains(&"Plan by itself".to_string()),
        "{automation}"
    );
    assert!(fields(&automation).contains(&"Finish in Jira".to_string()));
    assert!(!automation.contains("field jira-line"));
    let tickets = page(&server, "/settings/tickets").body;
    assert!(
        tickets.contains(r#"name="tickets.jira_moves.start.status""#),
        "{tickets}"
    );
    server.stop();
}

/// The headings and the field names of Automation under its fold, in the order drawn: a heading as `# Name`.
fn fold_order(html: &str) -> Vec<String> {
    let fold = html
        .split_once("<details class=\"advanced\"")
        .expect("a fold")
        .1;
    let mut order = vec![];
    let mut rest = fold;
    while let Some(at) = rest.find(['a', 'd']) {
        rest = &rest[at..];
        if let Some(after) = rest.strip_prefix("agroup\">") {
            order.push(format!(
                "# {}",
                after.split('<').next().unwrap().replace("&#x27;", "'")
            ));
        } else if let Some(after) = rest.strip_prefix("data-name=\"") {
            order.push(after.split('"').next().unwrap().to_string());
        }
        rest = &rest[1..];
    }
    order
}

#[test]
fn automation_under_the_fold_groups_its_switches_by_what_they_act_on() {
    let s = Sandbox::new(PRW);
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "jira_site": "https://acme.example"}"#);
    world(&s);
    // Not connected: Finish in Jira waits behind the line, the rest keeps its heading.
    let server = Server::start(&s, &[]);
    let order = fold_order(&page(&server, "/settings/automation").body);
    assert_eq!(
        order,
        [
            "# Your tickets",
            "Ask for reviewers",
            "# Your PRs",
            "Post every reply",
            "Ask again after fixes",
            "Solve conflicts by itself",
            "# Teammates' PRs",
            "Suggest conflict fixes",
            "Look into failing checks",
        ],
        "not connected"
    );
    server.stop();

    s.jira_login();
    let server = Server::start(&s, &[]);
    let order = fold_order(&page(&server, "/settings/automation").body);
    assert_eq!(
        order,
        [
            "# Your tickets",
            "Finish in Jira",
            "Ask for reviewers",
            "# Your PRs",
            "Post every reply",
            "Ask again after fixes",
            "Solve conflicts by itself",
            "# Teammates' PRs",
            "Suggest conflict fixes",
            "Look into failing checks",
        ],
        "connected"
    );
    server.stop();
}

#[test]
fn the_repos_and_groups_lists_keep_what_a_row_or_a_line_does_not_say() {
    let (s, server) = started();
    let saved = post(
        &server,
        "/settings/repos/save",
        &[
            ("repos.rows", "1"),
            ("repos.repo", "acme/orders"),
            ("repos.auto_review", "0"),
            ("repos.name", "orders"),
            ("repos.host", ""),
            ("repos.folder", ""),
            ("repos.rebase_check", ""),
            ("repos.repo", "acme/billing"),
            ("repos.auto_review", "0"),
            ("repos.auto_review", "1"),
            ("repos.name", ""),
            ("repos.host", ""),
            ("repos.folder", ""),
            ("repos.rebase_check", ""),
            ("groups", "team: @alice, bob"),
        ],
    );
    assert_eq!(saved.code, 200, "{}", saved.body);
    assert!(saved.body.contains("Saved."), "{}", saved.body);
    let after = config(&s);
    assert_eq!(
        after["repos"][0]["auto_review"],
        json!(false),
        "the repo's other keys stay"
    );
    assert_eq!(after["repos"][1]["repo"], json!("acme/billing"));
    assert_eq!(after["groups"], json!({"team": ["alice", "bob"]}));
    let again = page(&server, "/settings/repos").body;
    assert!(again.contains("team: alice, bob"), "{again}");
    server.stop();
}

#[test]
fn a_config_that_does_not_read_shows_only_the_problem_and_undo() {
    let (s, server) = started();
    fs::write(s.state().join("config.json"), "{ not json").unwrap();
    let body = page(&server, "/settings/checking").body;
    assert!(body.contains("config.json does not parse"), "{body}");
    assert!(body.contains("id=\"undo-checking\""));
    assert!(!body.contains("id=\"form-checking\""), "no form to edit");
    assert!(fields(&body).is_empty());
    server.stop();
}

#[test]
fn the_look_is_kept_in_the_pages_memory_and_not_in_config_json() {
    let (s, server) = started();
    let before = fs::read_to_string(s.state().join("config.json")).unwrap();
    // a pick of the tiles or the switch is kept at once with the app, as the page posts it; Save has no part in it
    let kept = server.api(
        "POST",
        "/api/ui",
        &json!({"theme": "cosmic", "motion": "reduce"}),
    );
    assert_eq!(kept.json()["ok"], true, "{}", kept.body);
    assert_eq!(
        fs::read_to_string(s.state().join("config.json")).unwrap(),
        before
    );
    let body = page(&server, "/settings/general").body;
    assert!(body.contains(r#"data-theme="cosmic""#), "{body}");
    assert!(body.contains(r#"data-current="cosmic""#), "{body}");
    assert!(
        body.contains(r#"data-look="motion" aria-label="Reduce animations" checked"#),
        "{body}"
    );
    // neither is a field of the form: a save sends neither
    assert!(
        !body.contains(r#"name="ui.theme""#) && !body.contains(r#"name="ui.motion""#),
        "{body}"
    );
    server.stop();
}

#[test]
fn check_github_access_names_what_gh_cannot_read() {
    let s = Sandbox::new(PRW);
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}, {"repo": "acme/gone", "name": "gone"}]}"#);
    world(&s);
    let server = Server::start(&s, &[]);
    assert!(page(&server, "/settings/github")
        .body
        .contains("Check GitHub access"));
    let reply = post(&server, "/settings/github/access", &[]);
    assert_eq!(reply.code, 200, "{}", reply.body);
    // the repo by its name (a slash is escaped), not by its key `repos.1`
    assert!(reply.body.contains("acme&#x2f;gone: "), "{}", reply.body);
    server.stop();

    s.config(CONFIG);
    let server = Server::start(&s, &[]);
    assert!(post(&server, "/settings/github/access", &[])
        .body
        .contains("GitHub access is fine"));
    server.stop();
}

/// Part 1 of "Settings in Rust": the page wears the dashboard's look and leads back to it.
#[test]
fn settings_wears_the_dashboards_look_and_leads_back_to_it() {
    let (_s, server) = started();
    let general = page(&server, "/settings/general");
    // the dashboard's stylesheet, as a link
    let link = format!(
        r#"<link rel="stylesheet" href="/look.css?t={}">"#,
        server.token
    );
    assert!(general.body.contains(&link), "{}", general.body);
    let look = page(&server, "/look.css");
    assert_eq!(look.code, 200, "{}", look.body);
    assert!(
        look.head.to_lowercase().contains("text/css"),
        "{}",
        look.head
    );
    for part in [
        "button.primary {",
        "button.linkbtn {",
        "summary::-webkit-details-marker",
        "header {",
    ] {
        assert!(look.body.contains(part), "the look has {part}");
    }
    assert!(
        look.body.contains("--space-m:"),
        "the look has the dashboard's tokens"
    );
    assert!(
        !general.body.contains("--space-m:"),
        "and the page does not copy them"
    );
    // the way back sits in the page's header
    let back = format!(r#"<a id="back-to-dashboard" href="/?t={}""#, server.token);
    assert!(general.body.contains(&back), "{}", general.body);
    assert!(general.body.contains("<header"), "{}", general.body);
    // a plain button is the look's own (button.css styles `button` itself), and no page draws a marker of its own
    assert!(
        look.body.contains("button, a.button { font: inherit;"),
        "the base button"
    );
    let sent = [("title", "Reviews of mine")];
    let saved = post(&server, "/settings/general/save", &sent);
    assert_eq!(saved.code, 200, "{}", saved.body);
    for html in [
        &general.body,
        &saved.body,
        &page(&server, "/settings/claude").body,
    ] {
        assert!(
            !html.contains('▸') && !html.contains('▶'),
            "a marker of its own"
        );
        assert!(html.contains("<button"), "the page has buttons to style");
    }
    server.stop();
}

#[test]
fn generals_name_field_is_shown_first_and_instructions_are_in_claude_code() {
    let (s, server) = started();
    let general = page(&server, "/settings/general");
    let shown = general
        .body
        .split("<details class=\"advanced\"")
        .next()
        .unwrap();
    assert!(
        shown.contains("name=\"title\""),
        "the name is not under Advanced: {shown}"
    );
    let sent = [("title", "Reviews of mine")];
    assert_eq!(post(&server, "/settings/general/save", &sent).code, 200);
    assert_eq!(config(&s)["title"], "Reviews of mine");

    // Claude Code holds the instructions (its Advanced fold) and says so; Tickets does not
    let claude = page(&server, "/settings/claude");
    assert_eq!(
        fields(&claude.body).len(),
        fields(&claude.body)
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
    );
    assert!(fields(&claude.body).contains(&"Your instructions".to_string()));
    assert!(claude.body.contains(r#"id="your-instructions""#));
    assert!(claude.body.contains(
        "The skills Claude works with, what a session you open yourself gets, and your instructions for PR Watch's sessions on your tickets"
    ));
    let tickets = page(&server, "/settings/tickets");
    assert!(!fields(&tickets.body).contains(&"Your instructions".to_string()));
    assert!(
        !tickets.body.contains("Your instructions"),
        "{}",
        tickets.body
    );
    // the search lands in Claude Code with the row shown and its fold open
    let found = page(&server, "/settings/claude?find=instructions");
    assert_eq!(fields(&found.body), ["Your instructions"], "{}", found.body);
    assert!(is_open(&found.body));
    let elsewhere = page(&server, "/settings/tickets?find=instructions");
    assert!(
        elsewhere.body.contains("No setting here matches"),
        "{}",
        elsewhere.body
    );
    assert!(
        elsewhere.body.contains(&format!(
            r#"href="/settings/claude?t={}&amp;find=instructions""#,
            server.token
        )),
        "Claude Code is in the list with a hit: {}",
        elsewhere.body
    );
    server.stop();
}

#[test]
fn open_groups_up_to_waits_for_jira_and_a_save_without_it_keeps_the_saved_status() {
    let s = Sandbox::new(PRW);
    s.config(
        r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "jira_site": "https://acme.example",
        "tickets": {"open_up_to": "Ready to Test"}}"#,
    );
    world(&s);
    let server = Server::start(&s, &[]);
    let tickets = page(&server, "/settings/tickets").body;
    assert!(
        !tickets.contains(r#"name="tickets.open_up_to""#),
        "not drawn until Jira is connected: {tickets}"
    );
    let saved = post(
        &server,
        "/settings/tickets/save",
        &[
            ("tickets.testing_statuses", ""),
            ("tickets.at_once", "2"),
            ("tickets.remind_hours", "4"),
            ("tickets_dir", "~/tickets"),
        ],
    );
    assert_eq!(saved.code, 200, "{}", saved.body);
    let kept = config(&s);
    assert_eq!(kept["tickets"]["at_once"], 2, "{kept}");
    assert_eq!(kept["tickets"]["open_up_to"], "Ready to Test", "{kept}");
    server.stop();
}
