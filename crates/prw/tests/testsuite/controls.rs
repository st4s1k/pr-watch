//! The controls list (the switch, part 1): `dev/notes/controls-list.md` has a line for every address and every action
//! word the page sends, each line names a test that exists, and `prw serve` answers each one. The controls the switch
//! built (`hours`, `thread-autopush`, `conflict-solve` and the two words that went with the LaunchAgent) work. `prw`
//! runs as a program in the testkit's sandbox; the test reads `dashboard/` and the list as files.
use crate::common;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use common::ghworld::{answer, mine, open_prs, open_prs_with};
use common::gitworld::{remote, BRANCH};
use common::server::Server;
use common::{World, PRW};
use serde_json::{json, Value};
use testkit::Sandbox;

/// What prw serve says for an address it does not have (`routes::not_yet`).
const NOT_YET: &str = "not built into this prw yet";

/// The switches: the page sends each stem with `-on` or `-off` (ui/mineswitches, ui/mineflow, the header and Repos).
const SWITCHES: [&str; 11] = [
    "notify",
    "auto-review",
    "repo-auto-review",
    "auto-rebase",
    "mine-review",
    "auto-fix",
    "auto-push",
    "auto-merge",
    "ticket-plan",
    "ticket-build",
    "ticket-full",
];

/// Words the page sends from a variable (`{action}`), so no call names them.
const VARIABLE: [&str; 2] = ["reveal-logs", "support-bundle"];

/// Words that are a chat message's own button, drawn and handled by the page: they send nothing to `/api/action`.
const PAGE_ONLY: [&str; 2] = ["send-again", "start-and-send"];

/// An address the page ends with a word it adds (`PATH + "/draft"`): the list names the whole addresses.
const PREFIXED: [&str; 1] = ["/api/newticket"];

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every file of the page that can send: its scripts and its html, but not the vendored libraries.
fn page_files() -> Vec<PathBuf> {
    fn walk(folder: &Path, into: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(folder)
            .expect("a folder of the page")
            .flatten()
        {
            let path = entry.path();
            let name = entry.file_name().to_string_lossy().into_owned();
            if path.is_dir() {
                if !["vendor", "fonts", "img"].contains(&name.as_str()) {
                    walk(&path, into);
                }
            } else if name.ends_with(".js") || name.ends_with(".html") {
                into.push(path);
            }
        }
    }
    let mut files = Vec::new();
    walk(&repo().join("dashboard"), &mut files);
    files.sort();
    files
}

/// The characters of `text` from `from` on while `keep` says so.
fn word_at(text: &str, from: usize, keep: impl Fn(char) -> bool) -> String {
    text[from..].chars().take_while(|c| keep(*c)).collect()
}

/// The addresses (`/api/...` in quotes; one the page ends with a key keeps its `/`) and the action words the page
/// sends, read from `dashboard/` as it is.
fn sent() -> (BTreeSet<String>, BTreeSet<String>) {
    let (mut addresses, mut words) = (BTreeSet::new(), BTreeSet::new());
    let mut everything = String::new();
    for file in page_files() {
        let text = fs::read_to_string(&file).expect("a page file");
        let mut at = 0;
        while let Some(found) = text[at..].find("/api/") {
            let start = at + found;
            at = start + 5;
            let quoted = text[..start]
                .chars()
                .next_back()
                .is_some_and(|c| "\"'`".contains(c));
            let address = word_at(&text, start, |c| {
                c.is_ascii_alphanumeric() || "/_-.".contains(c)
            });
            if quoted && address != "/api/" {
                addresses.insert(address);
            }
        }
        for opener in ["act(\"", "act('", "{action: \"", "{action:\""] {
            let mut at = 0;
            while let Some(found) = text[at..].find(opener) {
                let start = at + found + opener.len();
                let own = !text[..at + found]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
                at = start;
                let word = word_at(&text, start, |c| c.is_ascii_lowercase() || c == '-');
                if own && !word.is_empty() {
                    words.insert(word);
                }
            }
        }
        everything.push_str(&text);
    }
    for word in VARIABLE {
        assert!(everything.contains(word), "the page no longer sends {word}");
        words.insert(word.to_string());
    }
    for stem in SWITCHES {
        assert!(everything.contains(stem), "the page no longer names {stem}");
        words.insert(format!("{stem}-on"));
        words.insert(format!("{stem}-off"));
    }
    for word in PAGE_ONLY {
        words.remove(word);
    }
    (addresses, words)
}

/// The list file, its text.
fn list() -> String {
    fs::read_to_string(repo().join("dev/notes/controls-list.md"))
        .expect("dev/notes/controls-list.md")
}

/// The text of one `## <name>` section of the list.
fn section(text: &str, name: &str) -> String {
    let from = text
        .find(&format!("\n## {name}"))
        .unwrap_or_else(|| panic!("the list has no section {name}"));
    let rest = &text[from + 1..];
    let end = rest[3..].find("\n## ").map_or(rest.len(), |at| at + 3);
    rest[..end].to_string()
}

/// What the lines of a section send: the backticked `GET /api/x`, `POST /api/x` and `POST /api/action word`.
fn tokens(text: &str) -> (BTreeSet<String>, BTreeSet<String>) {
    let (mut addresses, mut words) = (BTreeSet::new(), BTreeSet::new());
    for part in text.split('`').skip(1).step_by(2) {
        let Some((method, rest)) = part.split_once(' ') else {
            continue;
        };
        if !["GET", "POST"].contains(&method) || !rest.starts_with("/api/") {
            continue;
        }
        match rest.strip_prefix("/api/action ") {
            Some(word) => words.insert(word.trim().to_string()),
            None => addresses.insert(rest.trim().to_string()),
        };
    }
    (addresses, words)
}

#[test]
fn the_list_has_a_line_for_every_control_the_page_sends() {
    let (addresses, words) = sent();
    let text = list();
    for name in ["Cards", "Replaced", "Missing", "Built"] {
        section(&text, name);
    }
    let (listed, said) = tokens(&text);
    let replaced = section(&text, "Replaced");
    let mut lacking = Vec::new();
    for address in &addresses {
        let prefix = address.ends_with('/') || PREFIXED.contains(&address.as_str());
        let listed_it = listed.contains(address)
            || (prefix && listed.iter().any(|one| one.starts_with(address.as_str())))
            || replaced.contains(address.as_str());
        if address != "/api/action" && !listed_it {
            lacking.push(address.clone());
        }
    }
    for word in &words {
        if !said.contains(word) {
            lacking.push(format!("action {word}"));
        }
    }
    assert!(lacking.is_empty(), "no line in the list for: {lacking:#?}");
}

#[test]
fn nothing_the_page_needs_is_missing() {
    let missing: Vec<String> = section(&list(), "Missing")
        .lines()
        .filter(|line| line.starts_with("- "))
        .map(String::from)
        .collect();
    assert!(
        missing.is_empty(),
        "the switch does not ship while Missing holds a line: {missing:#?}"
    );
}

/// Whether a family file of `tests` holds `mod <name> {` (a merged test file keeps its old name as a block)
fn is_a_block(tests: &Path, name: &str) -> bool {
    let block = format!("mod {name} {{");
    fs::read_dir(tests).is_ok_and(|dir| {
        dir.filter_map(Result::ok)
            .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "rs"))
            .any(|entry| fs::read_to_string(entry.path()).is_ok_and(|text| text.contains(&block)))
    })
}

#[test]
fn each_line_names_a_test_that_exists() {
    let text = list();
    let tests = repo().join("crates/prw/tests/testsuite");
    let mut lines = 0;
    for line in section(&text, "Cards")
        .lines()
        .chain(section(&text, "Replaced").lines())
    {
        if !line.starts_with("- ") || !line.contains('`') {
            continue;
        }
        lines += 1;
        let name = line
            .split("test: ")
            .nth(1)
            .map(|rest| {
                rest.split_whitespace()
                    .next()
                    .unwrap_or_default()
                    .trim_end_matches(['.', ','])
            })
            .unwrap_or_default();
        assert!(
            tests.join(format!("{name}.rs")).is_file() || is_a_block(&tests, name),
            "{line}\n  names no test file or `mod` block of crates/prw/tests/testsuite"
        );
    }
    assert!(
        lines > 100,
        "{lines} lines with a request: the list is not there"
    );
}

fn started() -> (Sandbox, Server) {
    let s = Sandbox::new(PRW);
    s.config(
        r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0}"#,
    );
    let server = Server::start(&s, &[]);
    (s, server)
}

#[test]
fn prw_serve_answers_every_listed_control() {
    let text = list();
    let (addresses, words) = tokens(&section(&text, "Cards"));
    let (_s, server) = started();
    let not_built =
        |reply: &common::server::Reply| reply.code == 404 && reply.body.contains(NOT_YET);
    let mut lacking = Vec::new();
    for address in &addresses {
        // an address that takes a POST answers a GET with 405: it is there; one it lacks answers 404 with its line
        let reply = server.api("GET", address, &json!({}));
        if not_built(&reply) {
            lacking.push(address.clone());
        }
    }
    for word in words
        .iter()
        .filter(|word| !["shutdown", "power-on"].contains(&word.as_str()))
    {
        let reply = server.api("POST", "/api/action", &json!({"action": word}));
        if not_built(&reply) {
            lacking.push(format!("action {word}"));
        }
    }
    assert!(lacking.is_empty(), "prw serve lacks: {lacking:#?}");
}

const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}],
    "solve_conflicts": {"on": false}, "check_interval": 0}"#;

#[test]
fn the_controls_built_for_the_switch_work() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    remote.main_moves(&w.s, "b.txt", "main's version\n");
    open_prs(
        &w.s,
        &[mine(167, (&remote.head, BRANCH, "main"), "conflict")],
    );
    let run = w.s.prw(&["check", "--once"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let server = Server::start(&w.s, &[]);
    let press = |body: Value| server.api("POST", "/api/action", &body);
    let config = || -> Value {
        serde_json::from_str(&fs::read_to_string(w.s.state().join("config.json")).unwrap()).unwrap()
    };
    let card = || server.api("GET", "/api/status", &json!({})).json()["myPrs"][0].clone();

    // Working hours: the times and the switch, a wrong time refused with nothing saved
    let set = press(json!({"action": "hours", "from": "09:00", "to": "17:30", "on": true}));
    assert_eq!(set.code, 200, "{}", set.body);
    assert_eq!(
        config()["working_hours"],
        json!({"on": true, "from": "09:00", "to": "17:30"})
    );
    let off = press(json!({"action": "hours", "from": "09:00", "to": "17:30", "on": false}));
    assert_eq!(off.code, 200, "{}", off.body);
    assert_eq!(config()["working_hours"]["on"], false);
    assert_eq!(config()["working_hours"]["from"], "09:00", "the times stay");
    let wrong = press(json!({"action": "hours", "from": "9 o'clock", "to": "17:30"}));
    assert_eq!(wrong.code, 400, "{}", wrong.body);
    assert_eq!(config()["working_hours"]["from"], "09:00", "nothing saved");

    // Auto-push: the card's own switch, which needs the card's Auto-fix
    let fix_on =
        press(json!({"action": "thread-autofix", "repo": "orders", "pr": 167, "on": true}));
    assert_eq!(fix_on.code, 200, "{}", fix_on.body);
    let pushed =
        press(json!({"action": "thread-autopush", "repo": "orders", "pr": 167, "on": false}));
    assert_eq!(pushed.code, 200, "{}", pushed.body);
    assert_eq!(card()["fixPush"]["on"], false);
    let fix_off =
        press(json!({"action": "thread-autofix", "repo": "orders", "pr": 167, "on": false}));
    assert_eq!(fix_off.code, 200, "{}", fix_off.body);
    let refused =
        press(json!({"action": "thread-autopush", "repo": "orders", "pr": 167, "on": true}));
    assert_eq!(refused.json()["ok"], false, "{}", refused.body);
    assert_eq!(card()["fixPush"]["on"], false, "refused: it stays off");
    let nobody =
        press(json!({"action": "thread-autopush", "repo": "orders", "pr": 999, "on": true}));
    assert_eq!(nobody.json()["ok"], false);

    // Solve on a conflict's row: the conflict session starts, once, though the global switch is off
    assert!(w.session("ORD-5-orders-167-conflict").is_none());
    let solve = press(json!({"action": "conflict-solve", "repo": "orders", "pr": 167}));
    assert_eq!(solve.code, 200, "{}", solve.body);
    let session = w
        .session("ORD-5-orders-167-conflict")
        .expect("the conflict session");
    assert_eq!(session["pr"], "orders#167");
    let again = press(json!({"action": "conflict-solve", "repo": "orders", "pr": 167}));
    assert_eq!(again.code, 200, "{}", again.body);
    assert_eq!(w.sessions().len(), 1, "one conflict session, not two");
    let none = press(json!({"action": "conflict-solve", "repo": "orders", "pr": 999}));
    assert_eq!(none.json()["ok"], false);

    // A copy of the watcher elsewhere and the note of an older pause have no meaning in prw: answered, nothing to do
    for word in ["take-watcher", "pause-note-seen"] {
        let said = press(json!({"action": word}));
        assert_eq!(said.code, 200, "{word}: {}", said.body);
        assert_eq!(said.json()["ok"], true);
    }
}

#[test]
fn a_failing_check_is_a_row_and_its_rerun_runs_the_failed_jobs_once() {
    let w = World::new(CONFIG);
    let remote = remote(&w.s);
    let (number, mut node) = mine(167, (&remote.head, BRANCH, "main"), "clean");
    let run = "https://github.com/acme/orders/actions/runs/777/job/9";
    node["commits"] = json!({"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": [
        {"__typename": "CheckRun", "name": "build", "detailsUrl": run, "completedAt": "2026-10-31T08:00:00Z",
         "status": "COMPLETED", "conclusion": "FAILURE", "isRequired": true},
        {"__typename": "StatusContext", "context": "ci/legacy", "targetUrl": "https://ci.example/1",
         "state": "FAILURE", "isRequired": true}]}}}}]});
    open_prs_with(
        &w.s,
        &[(number, node)],
        vec![answer(&["run", "rerun"], &[], String::new())],
    );
    assert_eq!(w.s.prw(&["check", "--once"]).code, 0);
    let server = Server::start(&w.s, &[]);
    let rows =
        server.api("GET", "/api/status", &json!({})).json()["myPrs"][0]["ci"]["failing"].clone();
    assert_eq!(rows.as_array().map(Vec::len), Some(2), "{rows}");
    assert_eq!(rows[0]["name"], "build");
    assert_eq!(rows[0]["url"], run);
    assert_eq!(rows[0]["run"], "777", "an Actions run has a Re-run");
    assert_eq!(rows[0]["required"], true);
    assert_eq!(rows[1]["name"], "ci/legacy");
    assert_eq!(
        rows[1]["run"],
        Value::Null,
        "a status from elsewhere has none"
    );

    let reruns = |w: &World| {
        w.s.gh_calls()
            .iter()
            .filter(|call| {
                call.iter().any(|arg| arg == "rerun") && call.iter().any(|arg| arg == "777")
            })
            .count()
    };
    let before = reruns(&w);
    let press = |check: &str| {
        server.api(
            "POST",
            "/api/action",
            &json!({"action": "check-rerun", "repo": "orders", "pr": 167, "check": check}),
        )
    };
    let done = press("build");
    assert_eq!(done.code, 200, "{}", done.body);
    assert_eq!(reruns(&w), before + 1, "{:?}", w.s.gh_calls());
    for other in ["ci/legacy", "nope", ""] {
        let said = press(other);
        assert_eq!(said.code, 400, "{other}: {}", said.body);
        assert_eq!(said.json()["ok"], false);
    }
    assert_eq!(reruns(&w), before + 1, "a refusal runs nothing");
}
