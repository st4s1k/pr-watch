//! `prw serve` end to end (part 1): the page as it is, its token, the saved port, the event stream and the phone's
//! listener. `prw` runs as a program in the testkit's sandbox; the test speaks plain HTTP to it.
use crate::common;

use std::path::Path;
use std::time::Duration;

use common::server::{request, stops_listening, Server};
use common::shape::reads;
use common::PRW;
use serde_json::{json, Value};
use testkit::Sandbox;

const TOKEN_FREE: &str = "/fonts/ubuntu-sans-latin-variable.woff2";

/// The ui files the page inlines, by the `/* ui/<name> */` mark before each, in the page's order.
fn inlined(html: &str) -> Vec<String> {
    html.split("/* ui/")
        .skip(1)
        .filter_map(|rest| rest.split_once(" */"))
        .map(|(name, _)| format!("ui/{name}"))
        .collect()
}

#[test]
fn prw_serve_serves_the_page() {
    let s = Sandbox::new(PRW);
    s.config(r#"{"title": "Test <PR> Watch"}"#);
    let first = Server::start(&s, &[]);

    // The token: every address needs it, but the fonts.
    assert_eq!(first.ask("GET", "/", &[], "").code, 403);
    assert_eq!(
        first.ask("GET", "/api/later?name=mytickets", &[], "").code,
        403
    );
    assert_eq!(first.get(TOKEN_FREE).code, 200);
    // A POST needs the page's own Origin.
    let theme = json!({"theme": "cosmic"});
    let url = format!("/api/ui?t={}", first.token);
    let other = [("Origin", "http://evil.example")];
    assert_eq!(
        first.ask("POST", &url, &other, &theme.to_string()).code,
        403
    );
    assert_eq!(first.ask("POST", &url, &[], &theme.to_string()).code, 403);
    assert_eq!(first.api("POST", "/api/ui", &theme).json()["ok"], true);
    assert_eq!(
        first
            .api("POST", "/api/ui", &json!({"theme": "No Good"}))
            .code,
        400
    );

    // The page: each ui file inlined in its order, the saved theme, the title (escaped), no mark left.
    let home = first.api("GET", "/", &json!({}));
    assert_eq!(home.code, 200, "{}", home.head);
    let marked = inlined(&home.body);
    let (css, js): (Vec<_>, Vec<_>) = marked.iter().partition(|name| name.ends_with(".css"));
    assert!(
        js.len() > 100 && css.len() > 50,
        "{} js, {} css inlined",
        js.len(),
        css.len()
    );
    let dashboard = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dashboard");
    for name in &marked {
        assert!(
            dashboard.join(name).is_file(),
            "{name} is inlined but not in dashboard/"
        );
    }
    assert!(
        home.body.contains(r#"{"theme":"cosmic"}"#),
        "the saved theme"
    );
    assert!(
        home.body.contains("<title>Test &lt;PR&gt; Watch</title>"),
        "the title"
    );
    assert!(!home.body.contains("/*{{"), "a mark is left in the page");
    for path in ["/panel", "/setup", "/ui-kit"] {
        assert_eq!(first.api("GET", path, &json!({})).code, 200, "{path}");
    }
    assert_eq!(first.api("GET", "/vendor/xterm.css", &json!({})).code, 200);
    assert_eq!(first.api("GET", "/vendor/nothing.js", &json!({})).code, 404);
    let later = first
        .api("GET", "/api/later?name=mytickets", &json!({}))
        .json();
    assert!(later["js"]
        .as_str()
        .unwrap()
        .contains("/* ui/mytickets/mytickets.js */"));
    assert_eq!(
        first.api("GET", "/api/later?name=nothing", &json!({})).code,
        404
    );
    let nothing = first.api("GET", "/api/nothing-yet", &json!({}));
    assert_eq!(nothing.code, 404);
    assert!(nothing.json()["message"].as_str().unwrap().len() > 3);

    // The same port and token after a stop, and after prw quit.
    let line = first.line.clone();
    first.stop();
    let again = Server::start(&s, &[]);
    assert_eq!(again.line, line);
    let quit = s.prw(&["quit"]);
    assert_eq!(quit.code, 0, "{}", quit.err);
    let mut again = again;
    assert!(
        again.child.wait().unwrap().success(),
        "prw quit ends prw serve"
    );
    // A port still taken after the wait stops serve with one line naming the port.
    // (something else holds the port while no prw serve runs)
    let port = line
        .split(':')
        .nth(2)
        .and_then(|rest| rest.split('/').next())
        .unwrap();
    let holder = std::net::TcpListener::bind(format!("127.0.0.1:{port}")).unwrap();
    let mut taken = s.command(Path::new(PRW));
    let run = taken
        .env("PRW_PORT_WAIT_SECS", "1")
        .args(["serve"])
        .output()
        .expect("runs");
    let said = String::from_utf8_lossy(&run.stderr);
    assert!(!run.status.success() && said.contains(port), "{said}");
    drop(holder);

    let third = Server::start(&s, &[]);
    assert_eq!(third.line, line);

    // The stream: one small event per change another process makes.
    let event = third.heard_after(false, "", || {
        let body =
            json!({"pictures": [{"key": "orders#1", "mine": true, "head": "h", "base": "main"}]});
        let run = s.prw_with(&[], &body.to_string(), &["state", "pictures", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
    });
    assert!(event.contains(r#""kind":"pr""#), "{event}");
    third.stop();

    phone(&s);
}

/// The phone's listener: this computer's local address (::1 stands for it here), a private client in its range.
fn phone(s: &Sandbox) {
    let network = s.state().join("network.json");
    std::fs::write(
        &network,
        r#"{"ip": "::1", "cidr": "::1/128", "kind": "Wi-Fi", "local_name": ""}"#,
    )
    .unwrap();
    let net = network.to_string_lossy().into_owned();
    let env = [
        ("PRW_NETWORK", net.as_str()),
        ("PRW_PHONE_CLIENTS", "::1/128"),
        ("PRW_PHONE_EVERY", "0.2"),
    ];
    let server = Server::start(s, &env);
    assert_eq!(
        server.api("GET", "/api/phone", &json!({})).json()["status"],
        "off"
    );
    let on = server.api("POST", "/api/phone", &json!({"on": true}));
    assert_eq!(on.code, 200, "{}", on.body);
    let phone = server.api("GET", "/api/phone", &json!({})).json();
    assert_eq!(phone["status"], "listening", "{phone}");
    let url = phone["url"].as_str().unwrap();
    assert_eq!(
        url,
        format!("http://[::1]:{}/?t={}", server.port, server.token)
    );
    assert!(
        phone["qr"].as_str().unwrap().contains("<svg"),
        "the QR code"
    );

    let to = format!("[::1]:{}", server.port);
    let host = to.as_str();
    let token = format!("/?t={}", server.token);
    assert_eq!(request(&to, host, "GET", &token, &[], "").code, 200);
    let setup = format!("/setup?t={}", server.token);
    assert_eq!(
        request(&to, host, "GET", &setup, &[], "").code,
        403,
        "the setup is for the computer only"
    );
    assert_eq!(
        request(&to, "evil.example", "GET", &token, &[], "").code,
        403
    );
    assert_eq!(
        request(&to, host, "GET", "/", &[], "").code,
        403,
        "no token, no cookie"
    );
    let cookie = request(&to, host, "GET", &token, &[], "").head;
    assert!(
        cookie.contains("HttpOnly") && cookie.contains("SameSite=Strict"),
        "{cookie}"
    );
    let name = cookie
        .split("set-cookie: ")
        .nth(1)
        .or_else(|| cookie.split("Set-Cookie: ").nth(1))
        .unwrap();
    let pair = name.split(';').next().unwrap();
    let back = request(&to, host, "GET", "/", &[("Cookie", pair)], "");
    assert_eq!(
        back.code, 302,
        "the phone's cookie brings it back with the token"
    );
    server.stop();

    // A client outside a private range is refused, with the switch still on after a restart.
    let env = [("PRW_NETWORK", net.as_str()), ("PRW_PHONE_EVERY", "0.2")];
    let server = Server::start(s, &env);
    std::thread::sleep(Duration::from_millis(800));
    assert_eq!(
        request(&to, host, "GET", &token, &[], "").code,
        403,
        "a public address"
    );
    let off = server.api("POST", "/api/phone", &json!({"on": false}));
    assert_eq!(off.json()["phone"]["status"], "off");
    assert!(stops_listening(&to), "the listener is stopped");
    server.stop();
}

// ---------- part 2: the cards from the kept states ----------

const T0: &str = "2026-11-02T10:00:00Z";

fn node(number: u32, author: &str, title: &str, extra: Value) -> Value {
    let mut node = json!({
        "number": number, "title": title, "headRefName": format!("feature/x-{number}"), "baseRefName": "main",
        "headRefOid": format!("h{number}"), "isDraft": false, "merged": false, "closed": false,
        "mergeable": "MERGEABLE", "mergeStateStatus": "CLEAN", "additions": 10, "deletions": 2,
        "author": {"login": author, "name": format!("Name of {author}")},
        "reviewRequests": {"nodes": []}, "reviews": {"nodes": []}, "reviewThreads": {"nodes": []},
        "commits": {"nodes": [{"commit": {"statusCheckRollup": {"contexts": {"nodes": []}}}}]},
    });
    for (name, value) in extra.as_object().expect("extra") {
        node[name] = value.clone();
    }
    node
}

fn answer(args: &[&str], has: &[&str], stdout: String) -> Value {
    json!({"args": args, "has": has, "stdout": stdout})
}

/// Three PRs: yours with two findings (orders#167), yours behind main (orders#170), one to review (auth#9).
fn world(s: &Sandbox) {
    s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}, {"repo": "acme/auth", "name": "auth"}], "check_interval": 0,
        "auto_review": {"on": false}}"#);
    let thread = |resolved: bool| json!({"isResolved": resolved, "comments": {"nodes": [{"author": {"login": "me"}}]}});
    let said = |id: &str, by: &str| {
        json!({"id": id, "isResolved": false, "isOutdated": false, "path": "src/a.rs", "line": 7,
        "comments": {"nodes": [{"author": {"login": by, "name": format!("Name of {by}")}, "body": "Why?", "url": format!("https://x/{id}"), "createdAt": "2026-10-30T09:00:00Z"}]}})
    };
    let review = json!({"nodes": [{"author": {"login": "me"}, "state": "COMMENTED", "commit": {"oid": "h167"}}]});
    let orders = json!({"data": {"repository": {
        "pr167": node(167, "me", "ORD-5 Add the thing", json!({"reviews": review, "reviewThreads": {"nodes": [thread(false), thread(false), thread(true),
            said("T1", "lena"), said("T2", "omar"), said("T3", "lena")]}})),
        "pr170": node(170, "me", "Move it", json!({"mergeStateStatus": "BEHIND"})),
    }}});
    let auth = json!({"data": {"repository": {"pr9": node(9, "dana", "Fix the auth thing", json!({"headRefName": "bugfix/auth-12-x"}))}}});
    s.world(&json!({"answers": [
        answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n170\n".into()),
        answer(&["api", "repos/acme/auth/pulls?state=open&per_page=100"], &[], "9\n".into()),
        answer(&["api", "graphql"], &["name=orders"], orders.to_string()),
        answer(&["api", "graphql"], &["name=auth"], auth.to_string()),
    ]}).to_string());
}

/// orders#170 merges: the next check reads it by its number and keeps it merged.
fn merged(s: &Sandbox) {
    let orders = json!({"data": {"repository": {
        "pr167": node(167, "me", "ORD-5 Add the thing", json!({})),
        "pr170": node(170, "me", "Move it", json!({"merged": true, "closed": true})),
    }}});
    s.world(&json!({"answers": [
        answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
        answer(&["api", "repos/acme/auth/pulls?state=open&per_page=100"], &[], "9\n".into()),
        answer(&["api", "graphql"], &["name=orders"], orders.to_string()),
        answer(&["api", "graphql"], &["name=auth"], json!({"data": {"repository": {"pr9": node(9, "dana", "Fix the auth thing", json!({}))}}}).to_string()),
    ]}).to_string());
    let run = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
}

fn card<'a>(status: &'a Value, key: &str) -> &'a Value {
    let (repo, number) = key.split_once('#').unwrap();
    let number: u64 = number.parse().unwrap();
    status["myPrs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|card| card["repo"] == repo && card["number"] == number)
        .unwrap_or_else(|| panic!("no card {key} in {status:#}"))
}

#[test]
fn a_fixing_card_names_the_fix_session_while_auto_fix_is_on() {
    let s = Sandbox::new(PRW);
    world(&s);
    let run = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
    assert_eq!(run.code, 0, "{}", run.err);
    let on = s.prw(&["switch", "orders#167", "auto_fix", "on"]);
    assert_eq!(on.code, 0, "{}", on.err);
    let server = Server::start(&s, &[("PRW_NOW", T0)]);
    let status = server.api("GET", "/api/status", &json!({})).json();
    assert_eq!(
        card(&status, "orders#167")["stateName"],
        "Fixing · fix session"
    );
}

#[test]
fn prw_serve_gives_the_cards() {
    let s = Sandbox::new(PRW);
    for event in ["read", "plan"] {
        let moved = s.prw(&["state", "move", "step", "ORD-5", event, "--by", "session"]);
        assert_eq!(moved.code, 0, "{}", moved.err);
    }
    world(&s);
    // Behind main moves the card at the second check
    for _ in 0..2 {
        let run = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }
    let server = Server::start(&s, &[("PRW_NOW", T0)]);
    let get = |path: &str| server.api("GET", path, &json!({}));

    // /api/status: each card's state and owner as one name, with the fields the page reads.
    let status = get("/api/status").json();
    reads(&status, "status");
    let fixing = card(&status, "orders#167");
    assert_eq!(fixing["stateName"], "Fixing · you");
    assert_eq!(
        card(&status, "orders#170")["stateName"],
        "Behind main · PR Watch"
    );
    assert_eq!(fixing["ticket"], "ORD-5");
    let missing = fixing["ready"]["missing"].as_array().unwrap();
    assert!(
        missing
            .iter()
            .any(|m| m["kind"] == "findings" && m["say"] == "2 findings · you"),
        "{missing:?}"
    );
    assert_eq!(fixing["ready"]["ready"], false);

    // The teammates' comments in groups per author, and the ticket's steps under the card.
    let from = &fixing["fromReviewers"];
    assert_eq!(from["count"], 3);
    assert_eq!(from["threads"].as_array().unwrap().len(), 3);
    assert_eq!(from["threads"][0]["path"], "src/a.rs");
    assert_eq!(from["threads"][0]["comments"][0]["text"], "Why?");
    assert_eq!(from["groups"][0]["by"], "lena");
    assert_eq!(from["groups"][0]["count"], 2);
    assert_eq!(from["groups"][1]["by"], "omar");
    let stages: Vec<(&str, &str)> = fixing["steps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| (s["name"].as_str().unwrap(), s["state"].as_str().unwrap()))
        .collect();
    assert_eq!(
        stages,
        [
            ("Read", "done"),
            ("Plan", "run"),
            ("Build", "wait"),
            ("Test", "wait"),
            ("PR", "wait")
        ]
    );
    assert_eq!(card(&status, "orders#170")["steps"], json!([]));
    let auth = status["repos"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["name"] == "auth")
        .unwrap();
    assert_eq!(
        auth["prs"][0]["turn"], "me",
        "auth#9 is new to you, as the old app reads it, though no pass is queued"
    );
    assert_eq!(
        auth["prs"][0]["state"], "waits_for_github",
        "auth#9 waits quietly: never In review"
    );
    assert_eq!(auth["prs"][0]["url"], "https://github.com/acme/auth/pull/9");

    // /api/summary: no GitHub call; auth#9 is the one PR new to you.
    let calls = s.gh_calls().len();
    let summary = get("/api/summary").json();
    reads(&summary, "summary");
    assert_eq!(summary["yourTurn"], 1);
    assert_eq!(s.gh_calls().len(), calls, "the cards never call GitHub");

    // /api/map: the PR's moves, and `prw cards --json` agrees with the page.
    let map = get("/api/map?repo=orders&number=167").json();
    reads(&map, "map");
    assert_eq!(map["now"]["state"], "Fixing");
    assert_eq!(
        map["toGo"].as_array().unwrap().last().unwrap()["state"],
        "Merged"
    );
    assert_eq!(get("/api/map?repo=orders&number=999").code, 404);

    // A ticket's map: its steps, and the PRs it has.
    let ticket = get("/api/map?ticket=ORD-5").json();
    reads(&ticket, "mapticket");
    assert_eq!(ticket["now"]["state"], "Planning");
    assert_eq!(ticket["prs"][0]["pr"], "orders#167");
    assert_eq!(
        ticket["toGo"].as_array().unwrap().last().unwrap()["state"],
        "Done"
    );
    assert_eq!(get("/api/map?ticket=NONE-1").code, 404);
    let public = s.prw(&["cards", "--json"]).json();
    reads(&public, "cards");
    assert_eq!(public["version"], 1);
    let same = public["cards"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["key"] == "orders#167")
        .unwrap();
    assert_eq!(same["stateName"], fixing["stateName"]);
    assert_eq!(same["ready"], fixing["ready"]);
    assert_eq!(public["cards"].as_array().unwrap().len(), 3);

    // A merged PR of yours is on the Merged list with its title and branch.
    assert_eq!(status["merged"]["mine"], json!([]));
    merged(&s);
    let after = get("/api/status").json();
    reads(&after, "status");
    let list = after["merged"]["mine"].as_array().unwrap();
    assert_eq!(list.len(), 1, "{after:#}");
    assert_eq!(list[0]["title"], "Move it");
    assert_eq!(list[0]["branch"], "feature/x-170");
    assert_eq!(list[0]["url"], "https://github.com/acme/orders/pull/170");
    assert_eq!(after["merged"]["prs"], json!([]));
    server.stop();
}

#[test]
fn a_claimed_tickets_pr_names_the_claim_on_its_behind_main_row() {
    let s = Sandbox::new(PRW);
    s.config(
        r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0,
        "auto_review": {"on": false}}"#,
    );
    let behind = json!({"mergeStateStatus": "BEHIND"});
    let orders = json!({"data": {"repository": {
        "pr194": node(194, "me", "ABC-123 Remove the seed", behind.clone()),
        "pr170": node(170, "me", "Move it", behind),
    }}});
    s.world(&json!({"answers": [
        answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "194\n170\n".into()),
        answer(&["api", "graphql"], &["name=orders"], orders.to_string()),
    ]}).to_string());
    let claimed = s.prw(&["claim-ticket", "ABC-123"]);
    assert_eq!(claimed.code, 0, "{}{}", claimed.out, claimed.err);
    for _ in 0..2 {
        let run = s.prw_with(&[("PRW_NOW", T0)], "", &["check", "--once", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }
    let server = Server::start(&s, &[("PRW_NOW", T0)]);
    let status = server.api("GET", "/api/status", &json!({})).json();
    let behind_row = |key: &str| {
        card(&status, key)["ready"]["missing"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["kind"] == "behind")
            .cloned()
            .unwrap_or_else(|| panic!("no behind row on {key}: {status:#}"))
    };
    let own = behind_row("orders#194");
    assert_eq!(own["say"], "Behind main · you claimed ABC-123");
    assert_eq!(own["owner"], "you");
    assert_eq!(behind_row("orders#170")["say"], "Behind main · PR Watch");
}

mod serve_once {
    //! `prw serve` runs once per settings folder: a second start prints the running one's address (the app takes it) and,
    //! from a terminal, opens its page.
    use crate::common;

    use std::fs;

    use common::server::Server;
    use common::PRW;
    use testkit::Sandbox;

    #[test]
    fn a_second_serve_started_by_the_app_hands_it_the_running_ones_address() {
        // the maintainer, 2026-10-31: the menu-bar panel stayed on "Starting…" and the page opened in the browser: the app
        // started prw serve again, the second one opened a tab and ended, and the app never learnt the address
        let s = Sandbox::new(PRW);
        let first = Server::start(&s, &[]);
        let log = s.root().join("opened.log");
        let second = s.prw_with(&[("PRW_OPEN_LOG", log.to_str().unwrap())], "", &["serve"]);
        assert_eq!(second.code, 0, "{}{}", second.out, second.err);
        let address = format!("http://127.0.0.1:{}/?t={}", first.port, first.token);
        assert_eq!(
            second.out.lines().next(),
            Some(address.as_str()),
            "{}",
            second.out
        );
        assert!(!log.exists(), "a pipe, not a terminal: no browser tab");
        assert_eq!(
            first.get("/fonts/ubuntu-sans-latin-variable.woff2").code,
            200
        );
    }

    #[test]
    fn a_serve_on_another_folder_runs() {
        let s = Sandbox::new(PRW);
        let first = Server::start(&s, &[]);
        let other = s.root().join("other-settings");
        fs::create_dir_all(&other).unwrap();
        let second = Server::start(&s, &[("PRW_STATE_DIR", other.to_str().unwrap())]);
        assert_ne!(first.port, second.port);
    }

    #[test]
    fn a_stale_lock_does_not_block_a_start() {
        let s = Sandbox::new(PRW);
        fs::create_dir_all(s.state()).unwrap();
        fs::write(s.state().join("serve.lock"), "99999999\n").unwrap();
        let server = Server::start(&s, &[]);
        assert!(server.port > 0);
    }
}

mod ground_and_door {
    //! The Rust ground and the door, end to end: `prw` run as a program in the testkit's sandbox (a temp state folder, a
    //! config.json, the fake gh answering from a world file). One scenario, walking the item's parts in order.
    use std::fs;
    use std::thread;

    use serde_json::Value;
    use testkit::{git_remote, FakeJira, Sandbox};

    const PRW: &str = env!("CARGO_BIN_EXE_prw");

    fn names(list: &Value, key: &str) -> Vec<String> {
        list.as_array()
            .expect("a list")
            .iter()
            .map(|item| item[key].as_str().expect("a name").to_string())
            .collect()
    }

    #[test]
    fn the_ground_and_the_door() {
        let sandbox = Sandbox::new(PRW);

        // The ground: version, usage errors, libfile, paths, db.
        let version = sandbox.prw(&["version", "--json"]);
        assert_eq!(version.code, 0);
        let version = version.json();
        assert_eq!(version["version"], 1);
        assert_eq!(version["prw"], env!("CARGO_PKG_VERSION"));
        assert_eq!(version["schema"], prw_core::store::SCHEMA);

        let unknown = sandbox.prw(&["frobnicate"]);
        assert_eq!(unknown.code, 2);
        assert_eq!(unknown.err.lines().count(), 1, "{}", unknown.err);
        assert!(unknown.out.is_empty());

        let find = sandbox.prw(&["libfile", "--find", "X"]);
        assert_eq!(find.code, 2);
        assert_eq!(find.err.lines().count(), 1, "{}", find.err);
        assert!(
            find.err.contains("after the path") && find.err.contains("Maven"),
            "{}",
            find.err
        );

        let paths = sandbox.prw(&["paths"]);
        let state = sandbox.state();
        assert_eq!(paths.code, 0);
        let lines: Vec<&str> = paths.out.lines().collect();
        assert_eq!(
            lines,
            [
                state.join("config.json").to_str().unwrap(),
                state.to_str().unwrap()
            ]
        );

        let db = sandbox.prw(&["db", "--json"]).json();
        assert_eq!(db["journal_mode"], "wal");
        assert_eq!(db["schema"], prw_core::store::SCHEMA);
        assert!(db["path"].as_str().unwrap().ends_with("pr-watch.db"));
        assert!(sandbox.state().join("pr-watch.db").exists());

        // The door: a move the table has no row for is refused, one line, and parks the key.
        let seen = sandbox.prw(&[
            "state",
            "move",
            "pr",
            "orders#167",
            "seen_open",
            "--by",
            "check",
        ]);
        assert_eq!(seen.code, 0, "{}", seen.err);
        let refused = sandbox.prw(&[
            "state",
            "move",
            "pr",
            "orders#167",
            "fixes_staged",
            "--by",
            "you",
        ]);
        assert_eq!(refused.code, 1);
        assert_eq!(refused.err.lines().count(), 1, "{}", refused.err);
        let listed = sandbox.prw(&["state", "list", "pr", "--json"]).json();
        let key = &listed["states"][0];
        assert_eq!(key["key"], "orders#167");
        assert_eq!(key["state"], "waits_for_github", "nothing moved");
        assert_eq!(key["parked"], true);
        assert_eq!(key["word"], "Waits for GitHub");
        let machine =
            fs::read_to_string(state.join("logs/state-machine.log")).expect("state-machine.log");
        assert!(
            machine.contains("orders#167") && machine.contains("refused"),
            "{machine}"
        );

        // A stale version is refused, and nothing moves.
        let stale = sandbox.prw(&[
            "state",
            "move",
            "pr",
            "orders#167",
            "findings",
            "--by",
            "app",
            "--version",
            "5",
        ]);
        assert_eq!(stale.code, 1);
        assert!(stale.err.contains("version"), "{}", stale.err);
        let right = sandbox.prw(&[
            "state",
            "move",
            "pr",
            "orders#167",
            "findings",
            "--by",
            "app",
            "--version",
            "1",
        ]);
        assert_eq!(right.code, 0, "{}", right.err);

        // The same event twice changes nothing.
        for _ in 0..2 {
            assert_eq!(
                sandbox
                    .prw(&[
                        "state",
                        "move",
                        "pr",
                        "orders#170",
                        "seen_open",
                        "--by",
                        "check"
                    ])
                    .code,
                0
            );
        }
        let moves = sandbox
            .prw(&["state", "moves", "--since", "2000-01-01", "--json"])
            .json();
        let of = |key: &str| {
            names(&moves["moves"], "key")
                .iter()
                .filter(|k| *k == key)
                .count()
        };
        assert_eq!(of("orders#170"), 1);

        // A word no table knows parks its key with one line, never a panic.
        let odd = sandbox.prw(&["state", "move", "pr", "orders#171", "dance", "--by", "app"]);
        assert_eq!((odd.code, odd.err.lines().count()), (1, 1), "{}", odd.err);

        // Two processes moving one key 100 times each give 200 moves, none lost.
        for event in ["found", "debate"] {
            assert_eq!(
                sandbox
                    .prw(&[
                        "state",
                        "move",
                        "item",
                        "orders#167/f1",
                        event,
                        "--by",
                        "session:fix"
                    ])
                    .code,
                0
            );
        }
        thread::scope(|scope| {
            for _ in 0..2 {
                scope.spawn(|| {
                    for _ in 0..100 {
                        let round = sandbox.prw(&[
                            "state",
                            "move",
                            "item",
                            "orders#167/f1",
                            "round",
                            "--by",
                            "you",
                        ]);
                        assert_eq!(round.code, 0, "{}", round.err);
                    }
                });
            }
        });
        let moves = sandbox
            .prw(&["state", "moves", "--since", "2000-01-01", "--json"])
            .json();
        let rounds = moves["moves"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|m| m["event"] == "round")
            .count();
        assert_eq!(rounds, 200);
        let item = sandbox.prw(&["state", "list", "item", "--json"]).json();
        assert_eq!(item["states"][0]["version"], 202);

        // The moves since a day, and the tables, as the public interface.
        let later = sandbox
            .prw(&["state", "moves", "--since", "2999-01-01", "--json"])
            .json();
        assert_eq!(later["version"], 1);
        assert!(later["moves"].as_array().unwrap().is_empty());
        let tables = sandbox.prw(&["tables", "--json"]).json();
        assert_eq!(tables["version"], 1);
        assert_eq!(
            names(&tables["tables"], "name"),
            ["pr", "item", "step", "question", "comment", "session", "pass"]
        );
        let pr = &tables["tables"][0];
        assert_eq!(pr["states"].as_array().unwrap().len(), 16);
        let limit = |table: &serde_json::Value, id: &str| {
            let state = table["states"]
                .as_array()
                .unwrap()
                .iter()
                .find(|s| s["id"] == id);
            state.expect(id)["limit"].clone()
        };
        assert_eq!(limit(pr, "fixing"), 70);
        assert!(
            limit(pr, "your_call").is_null(),
            "a reminder has no minutes"
        );
        assert_eq!(
            limit(&tables["tables"][6], "running"),
            30,
            "the setting's minutes"
        );
        let holds: Vec<&str> = pr["rows"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|row| row["event"] == "hold")
            .map(|row| row["from"].as_str().unwrap())
            .collect();
        assert_eq!(
            holds,
            ["in_review", "waits_for_github"],
            "no PR of yours is held"
        );
        assert!(pr["rows"][0]["event"].is_string() && pr["rows"][0]["by"].is_array());
        assert!(tables["log"]
            .as_str()
            .unwrap()
            .ends_with("state-machine.log"));

        // forget, and the daily step: a key's rows go N days after its end state.
        assert_eq!(
            sandbox.prw(&["state", "forget", "pr", "orders#171"]).code,
            0
        );
        assert_eq!(
            sandbox
                .prw_at(
                    "2026-11-01",
                    &[
                        "state",
                        "move",
                        "item",
                        "orders#9/f9",
                        "found",
                        "--by",
                        "app"
                    ]
                )
                .code,
            0
        );
        assert_eq!(
            sandbox
                .prw_at(
                    "2026-11-01",
                    &[
                        "state",
                        "move",
                        "item",
                        "orders#9/f9",
                        "pr_ended",
                        "--by",
                        "app"
                    ]
                )
                .code,
            0
        );
        assert_eq!(sandbox.prw_at("2026-11-05", &["daily"]).code, 0);
        let before = sandbox.prw(&["state", "list", "item", "--json"]).json();
        assert_eq!(
            before["states"].as_array().unwrap().len(),
            2,
            "four days after its end it stays"
        );
        assert_eq!(sandbox.prw_at("2026-11-09", &["daily"]).code, 0);
        let after = sandbox.prw(&["state", "list", "item", "--json"]).json();
        assert_eq!(names(&after["states"], "key"), ["orders#167/f1"]);

        // The logs: yesterday's actions.log goes to the archive, a day past the keep days is deleted.
        let archive = state.join("logs/archive");
        let logs = sandbox.prw_at("2026-12-01", &["logs", "rotate"]);
        assert_eq!(logs.code, 0, "{}", logs.err);
        assert!(
            state.join("logs/actions.log").exists(),
            "rotating logs a line"
        );
        assert_eq!(sandbox.prw_at("2026-12-02", &["logs", "rotate"]).code, 0);
        let packed =
            fs::read(archive.join("actions-2026-12-01.log.gz")).expect("yesterday's archive");
        assert_eq!(packed[..2], [0x1f, 0x8b]);
        assert!(fs::read_to_string(state.join("logs/actions.log"))
            .unwrap()
            .starts_with("2026-12-02"));
        assert_eq!(sandbox.prw_at("2026-12-09", &["logs", "rotate"]).code, 0);
        assert!(
            !archive.join("actions-2026-12-01.log.gz").exists(),
            "8 days is past 7"
        );
        assert!(
            archive.join("actions-2026-12-02.log.gz").exists(),
            "7 days is kept"
        );

        // The fakes: gh answers from its world file and logs the call; claude plays a script; Jira answers; git.
        sandbox.world(r#"{"answers": [{"args": ["pr", "list"], "stdout": "[]\n"}]}"#);
        let gh = sandbox.gh(&["pr", "list", "--json", "number"]);
        assert_eq!((gh.code, gh.out.as_str()), (0, "[]\n"));
        assert_eq!(sandbox.gh(&["issue", "list"]).code, 1);
        assert_eq!(
            sandbox.gh_calls(),
            [
                ["pr", "list", "--json", "number"]
                    .map(String::from)
                    .to_vec(),
                vec!["issue".to_string(), "list".to_string()]
            ]
        );
        let played = sandbox.claude("prw version\nhook version --json -- {}\n");
        assert_eq!(played.code, 0);
        assert_eq!(
            played
                .out
                .lines()
                .filter(|line| line.starts_with("0 "))
                .count(),
            2,
            "{}",
            played.out
        );
        let jira = FakeJira::start(&[("GET /rest/api/2/issue/ABC-1", r#"{"key": "ABC-1"}"#)]);
        let url = jira.url.trim_start_matches("http://").to_string();
        let mut stream = std::net::TcpStream::connect(&url).unwrap();
        std::io::Write::write_all(&mut stream, b"GET /rest/api/2/issue/ABC-1 HTTP/1.1\r\n\r\n")
            .unwrap();
        let mut reply = String::new();
        std::io::Read::read_to_string(&mut stream, &mut reply).unwrap();
        assert!(reply.contains("ABC-1"), "{reply}");
        let seen = jira.seen();
        assert_eq!(seen.len(), 1);
        assert_eq!(
            (seen[0].method.as_str(), seen[0].path.as_str()),
            ("GET", "/rest/api/2/issue/ABC-1")
        );
        assert!(git_remote(&sandbox.home()).join("HEAD").exists());
    }
}

mod status_header {
    //! The header's parts of /api/status (the switch, part 2): the watcher's chip and picker, the Auto review switch with its
    //! limits and hours, Auto-rebase and Private review, each repo's Automatic review, the Errors and Sessions badges, the
    //! look and What's new. Every press of the page is answered with the whole status, which the page puts in place of its
    //! own. `prw` runs as a program with the testkit's fake tools.
    use crate::common;

    use common::server::Server;
    use common::shape::reads;
    use common::World;
    use serde_json::{json, Value};

    const CONFIG: &str = r#"{"me": "me", "check_interval": 0, "after_hours_interval": 1800,
    "working_hours": {"on": true, "from": "08:00", "to": "19:00"},
    "auto_review": {"max_lines": 400, "max_per_day": 5, "mine": {"on": false}}, "auto_rebase": {"on": true},
    "repos": [{"repo": "acme/orders", "name": "orders"}, {"repo": "acme/billing", "name": "billing", "auto_review": false}]}"#;

    /// A time inside the working hours, so a Manual interval stays Manual whatever the hour the test runs at.
    const WORKING: [(&str, &str); 2] = [
        ("PRW_NOW", "2026-11-02T12:00:00Z"),
        ("PRW_ZONE_OFFSET_MINUTES", "0"),
    ];

    fn status(server: &Server) -> Value {
        let said = server.api("GET", "/api/status", &json!({}));
        assert_eq!(said.code, 200, "{}", said.body);
        said.json()
    }

    fn press(server: &Server, body: Value) -> Value {
        let said = server.api("POST", "/api/action", &body);
        assert_eq!(said.code, 200, "{body}: {}", said.body);
        said.json()
    }

    #[test]
    fn the_status_carries_the_header_s_parts() {
        let w = World::new(CONFIG);
        let server = Server::start(&w.s, &WORKING);
        let state = status(&server);
        reads(&state, "status");

        let watcher = &state["watcher"];
        assert_eq!(watcher["running"], true, "{watcher}");
        assert_eq!(watcher["interval"], 0, "Manual");
        assert_eq!(watcher["checking"], false);
        assert_eq!(watcher["off"], Value::Null);
        assert_eq!(watcher["notify"], true);
        assert_eq!(watcher["intervalRules"]["check"]["least"], 30);
        assert_eq!(watcher["intervalRules"]["after"]["least"], 60);
        assert_eq!(state["health"]["kind"], "ok");

        let review = &state["autoReview"];
        assert_eq!(review["enabled"], true);
        assert_eq!(review["maxLines"], 400);
        assert_eq!(review["maxPerDay"], 5);
        assert_eq!(review["today"], 0);
        let hours = &review["hours"];
        assert_eq!(hours["window"], "08:00–19:00", "{hours}");
        assert_eq!(hours["from"], "08:00");
        assert_eq!(hours["afterEvery"], 1800);
        assert_eq!(hours["on"], true);

        assert_eq!(state["autoRebase"]["on"], true);
        assert_eq!(state["mineReview"]["on"], false, "auto_review.mine.on");
        assert_eq!(state["repos"][0]["autoReview"], true);
        assert_eq!(
            state["repos"][1]["autoReview"], false,
            "turned off in its repo"
        );
    }

    #[test]
    fn the_badges_the_look_and_whats_new_follow_what_prw_keeps() {
        let w = World::new(CONFIG);
        let server = Server::start(&w.s, &WORKING);
        let state = status(&server);
        assert_eq!(state["errors"], json!({"open": 0, "worst": null}));
        assert_eq!(state["sessions"], json!({"live": 0, "rogue": 0}));
        assert_eq!(state["ui"], json!({}));
        assert_eq!(state["whatsNewSeen"], Value::Null);

        let reported =
            w.s.prw(&["report", "The push of orders #167 failed", "--json"]);
        assert_eq!(reported.code, 0, "{}", reported.err);
        let folder = w.folder("orders-121");
        let flags = [
            "--repo",
            "orders",
            "--pr",
            "121",
            "--ticket",
            "PRJ-1",
            "--folder",
            folder.to_str().unwrap(),
        ];
        w.start("badge", "fix", &flags);
        let seen = server.api(
            "POST",
            "/api/ui",
            &json!({"theme": "cosmic", "whatsNewSeen": "1.2.3"}),
        );
        assert_eq!(seen.code, 200, "{}", seen.body);

        let state = status(&server);
        assert_eq!(state["errors"]["open"], 1, "{}", state["errors"]);
        assert!(state["errors"]["worst"].is_string());
        assert_eq!(state["sessions"]["live"], 1, "{}", state["sessions"]);
        assert_eq!(state["ui"]["theme"], "cosmic");
        assert_eq!(state["whatsNewSeen"], "1.2.3");
    }

    #[test]
    fn every_press_is_answered_with_the_whole_status() {
        let w = World::new(CONFIG);
        let server = Server::start(&w.s, &WORKING);

        let off = press(&server, json!({"action": "shutdown"}));
        reads(&off["status"], "status");
        assert_eq!(off["status"]["watcher"]["running"], false);
        assert!(off["status"]["watcher"]["off"]["since"].is_string());
        assert_eq!(off["status"]["health"]["kind"], "off");
        assert_eq!(off["status"]["watcher"]["power"], "shut down");

        let on = press(&server, json!({"action": "power-on"}));
        assert_eq!(on["status"]["watcher"]["running"], true);
        assert_eq!(on["status"]["watcher"]["off"], Value::Null);

        let every = press(&server, json!({"action": "interval", "seconds": 300}));
        assert_eq!(every["status"]["watcher"]["interval"], 300, "{every}");
        assert!(every["status"]["repos"].is_array(), "the whole state");

        let after = press(
            &server,
            json!({"action": "interval", "seconds": 900, "after": true}),
        );
        assert_eq!(after["status"]["autoReview"]["hours"]["afterEvery"], 900);

        let switch = press(&server, json!({"action": "auto-rebase-off"}));
        assert_eq!(switch["status"]["autoRebase"]["on"], false, "{switch}");
        let mine = press(&server, json!({"action": "mine-review-on"}));
        assert_eq!(mine["status"]["mineReview"]["on"], true, "{mine}");
        let repo = press(
            &server,
            json!({"action": "repo-auto-review-on", "repo": "billing"}),
        );
        assert_eq!(repo["status"]["repos"][1]["autoReview"], true, "{repo}");

        let asked = press(&server, json!({"action": "status"}));
        assert!(asked["status"]["myPrs"].is_array(), "{asked}");
    }

    #[test]
    fn outside_the_working_hours_the_picker_says_so() {
        let w = World::new(&CONFIG.replace(r#""check_interval": 0"#, r#""check_interval": 60"#));
        let server = Server::start(
            &w.s,
            &[
                ("PRW_NOW", "2026-11-02T22:00:00Z"),
                ("PRW_ZONE_OFFSET_MINUTES", "0"),
            ],
        );
        let watcher = &status(&server)["watcher"];
        let night = &watcher["afterHours"];
        assert_eq!(night["every"], 1800, "{watcher}");
        assert_eq!(night["from"], "08:00");
        assert!(night["next"].is_string());
    }

    #[test]
    fn automatic_review_turned_on_for_a_repo_starts_a_check_at_once() {
        let w = World::new(&CONFIG.replace(r#""check_interval": 0"#, r#""check_interval": 3600"#));
        // a tenth of the clock's time: the loop looks every half second, and the next check is 6 minutes away
        let server = Server::start(
            &w.s,
            &[
                ("PRW_NOW", "2026-11-02T12:00:00Z"),
                ("PRW_ZONE_OFFSET_MINUTES", "0"),
                ("PRW_TIME_SCALE", "10"),
            ],
        );
        let checks = || status(&server)["watcher"]["checks"].as_u64().unwrap_or(0);
        assert!(common::wait(|| checks() == 1), "the start's check");
        press(
            &server,
            json!({"action": "repo-auto-review-on", "repo": "billing"}),
        );
        assert!(
            common::wait(|| checks() == 2),
            "Automatic review turned on asks for a check"
        );
    }

    #[test]
    fn auto_rebase_running_lists_each_pr_whose_conflict_session_lives() {
        let w = World::new(CONFIG);
        let one = json!({"key": "orders#172", "mine": true, "head": "h1", "base": "main", "branch": "feature/PRJ-1791",
        "title": "Fix the name", "author": "me", "conflicts": true});
        let run = w.run(
            &[],
            &json!({"pictures": [one]}).to_string(),
            &["state", "pictures", "--json"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
        let folder = w.folder("conflict");
        let flags = [
            "--repo",
            "orders",
            "--pr",
            "172",
            "--ticket",
            "PRJ-1791",
            "--folder",
            folder.to_str().unwrap(),
        ];
        let id = w.start("conflict", "conflict", &flags)["id"]
            .as_str()
            .unwrap()
            .to_string();
        let server = Server::start(&w.s, &WORKING);
        assert_eq!(
            status(&server)["autoRebase"]["running"],
            json!(["orders#172"])
        );

        for round in 0..2 {
            w.s.prw(&["send", &id, "quit"]);
            assert!(
                common::wait(|| w.sessions().iter().all(|one| one["id"] != id)),
                "{round}"
            );
            assert_eq!(w.event("conflict", &id, "end", "").code, 0);
        }
        assert_eq!(status(&server)["autoRebase"]["running"], json!([]));
    }

    /// The old server's numbers (`LOCK_SLOW`, `LOCK_STUCK`, `AGE_OLD`): a quiet review lock is slow after 5 minutes and
    /// stuck after 10, a card's age turns amber after 3 hours.
    #[test]
    fn the_status_sends_the_old_server_s_limits() {
        let w = World::new(CONFIG);
        let server = Server::start(&w.s, &WORKING);
        let limits = &status(&server)["limits"];
        assert_eq!(limits["lockSlow"], 300, "{limits}");
        assert_eq!(limits["lockStuck"], 600, "{limits}");
        assert_eq!(limits["ageOld"], 10800, "{limits}");
    }
}

mod status_reviews {
    //! The review queue's parts of /api/status (the switch, part 3): what the page reads of the background reviews
    //! (`background`: whether they start by themselves, who runs, the workers), of a PR of someone else in the queue (`turn`
    //! queued or reviewing, its place in its own queue, your order, Review now, a pause) and of a review that offers its
    //! approval (`turn` ready, which draws Approve). `prw` runs as a program with the fake gh and the fake claude.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::reviewsworld::{check, github, github_with, map_now, CONFIG, T1, T1_10, T1_5, T2};
    use common::server::Server;
    use common::shape::reads;
    use common::{tag_env, World};
    use prw_core::clock;
    use serde_json::{json, Value};

    fn status(server: &Server) -> Value {
        let said = server.api("GET", "/api/status", &json!({}));
        assert_eq!(said.code, 200, "{}", said.body);
        said.json()
    }

    fn press(server: &Server, body: Value) -> Value {
        let said = server.api("POST", "/api/action", &body);
        assert_eq!(said.code, 200, "{body}: {}", said.body);
        said.json()
    }

    /// The card of PR `number` of orders, as the page reads it.
    fn pr(state: &Value, number: u64) -> Value {
        state["repos"][0]["prs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|one| one["number"] == number)
            .cloned()
            .unwrap_or_else(|| panic!("no PR {number} in {state:#}"))
    }

    fn serve(w: &World, now: &str) -> Server {
        let (args, log) = (w.log("rev-args"), w.log("rev"));
        let mut env = tag_env(&args, &log).to_vec();
        env.extend([("PRW_NOW", now), ("PRW_ZONE_OFFSET_MINUTES", "0")]);
        Server::start(&w.s, &env)
    }

    #[test]
    fn the_queue_the_workers_your_order_and_a_pause_as_the_page_reads_them() {
        let w = World::new(CONFIG);
        github(&w);
        check(&w, T1);
        let server = serve(&w, T1);

        // who runs, who waits, and the workers the page draws its steppers from
        let state = status(&server);
        reads(&state, "status");
        let background = &state["background"];
        assert_eq!(background["active"], true, "{background}");
        assert_eq!(background["wanted"], true);
        assert_eq!(background["running"], json!(["orders#201"]));
        assert_eq!(
            background["runs"],
            json!({"prs": ["orders#201"], "mine": []})
        );
        assert_eq!(background["atOnce"], json!({"prs": 1, "mine": 1}));
        assert_eq!(background["atOnceMost"], 8);
        assert_eq!(background["raiseQuiet"], Value::Null);
        let (running, next, after) = (pr(&state, 201), pr(&state, 202), pr(&state, 204));
        assert_eq!(running["turn"], "reviewing", "{running}");
        assert_eq!(running["background"]["phase"], "reviewing");
        assert_eq!(running["background"].get("paused"), None);
        assert_eq!(next["turn"], "queued", "{next}");
        // the Stages map says the same as the bands
        assert_eq!(map_now(&server, "orders", 201)["state"], "Reviewing now");
        assert_eq!(map_now(&server, "orders", 202)["state"], "Queued");
        // a full review carries none of a short pass's marks
        for kind in ["checks", "conflict"] {
            assert_eq!(running["background"].get(kind), None, "{running}");
            assert_eq!(next["queued"].get(kind), None, "{next}");
        }
        assert_eq!(next["queued"]["why"], "auto");
        assert_eq!(next["queued"]["place"], 1, "its place in its own queue");
        assert_eq!(after["queued"]["place"], 2);
        assert_eq!(next["queued"].get("placed"), None, "no order of yours yet");

        // your order: placed, each one's index in it, the places follow
        press(
            &server,
            json!({"action": "queue-order", "order": ["orders#204", "orders#202"]}),
        );
        let state = status(&server);
        let (first, second) = (pr(&state, 204), pr(&state, 202));
        assert_eq!(first["queued"]["placed"], true, "{first}");
        assert_eq!(
            (
                first["queued"]["order"].as_u64(),
                first["queued"]["place"].as_u64()
            ),
            (Some(0), Some(1))
        );
        assert_eq!(
            (
                second["queued"]["order"].as_u64(),
                second["queued"]["place"].as_u64()
            ),
            (Some(1), Some(2))
        );
        press(&server, json!({"action": "queue-order", "reset": true}));
        let state = status(&server);
        assert_eq!(
            pr(&state, 204)["queued"].get("placed"),
            None,
            "back to the automatic order"
        );
        assert_eq!(pr(&state, 204)["queued"].get("order"), None);

        // Review now sends it ahead: asked
        press(
            &server,
            json!({"action": "review-now", "repo": "orders", "pr": 204}),
        );
        let state = status(&server);
        assert_eq!(
            pr(&state, 204)["queued"]["asked"],
            true,
            "{}",
            pr(&state, 204)
        );
        assert_eq!(pr(&state, 204)["queued"]["place"], 1);

        // a pause: still reviewing for the page, with the time it paused and that it goes on next
        press(
            &server,
            json!({"action": "review-pause", "repo": "orders", "pr": 201}),
        );
        let state = status(&server);
        let paused = pr(&state, 201);
        assert_eq!(paused["turn"], "reviewing");
        assert_eq!(paused["background"]["phase"], "reviewing", "{paused}");
        assert!(paused["background"]["paused"].is_string(), "{paused}");
        assert_eq!(
            state["background"]["running"],
            json!(["orders#204"]),
            "a paused pass does not run: the one sent ahead took its worker"
        );
        press(
            &server,
            json!({"action": "review-resume", "repo": "orders", "pr": 201}),
        );
        server.stop();

        // outside the working hours the entry says so and has no place; Review now ignores the hours
        check(&w, T2);
        let server = serve(&w, T2);
        let state = status(&server);
        assert_eq!(
            pr(&state, 202)["queued"]["why"],
            "hours",
            "{}",
            pr(&state, 202)
        );
        assert_eq!(pr(&state, 202)["queued"].get("place"), None);
        server.stop();
    }

    #[test]
    fn a_running_review_pauses_resumes_and_stops_with_github_out_of_reach() {
        let w = World::new(&CONFIG.replace("\"prs\": 1", "\"prs\": 2"));
        github(&w);
        check(&w, T1);
        w.s.world(
            &json!({"answers": [{"args": [], "stderr": "error connecting to api.github.com", "code": 1}]})
                .to_string(),
        );
        let server = serve(&w, T1);
        let phase = |state: &Value| pr(state, 201)["background"].clone();
        assert_eq!(phase(&status(&server))["phase"], "reviewing");
        let word = |action: &str| json!({"action": action, "repo": "orders", "pr": 201});
        for (action, paused) in [("review-pause", true), ("review-resume", false)] {
            assert_eq!(press(&server, word(action))["ok"], true, "{action}");
            let background = phase(&status(&server));
            assert_eq!(
                background["paused"].is_string(),
                paused,
                "{action}: {background}"
            );
        }
        assert_eq!(press(&server, word("review-stop"))["ok"], true);
        let stopped = phase(&status(&server));
        server.stop();
        assert!(
            stopped.is_null(),
            "a stopped review has no background: {stopped}"
        );
    }

    #[test]
    fn a_review_that_found_nothing_outstanding_offers_its_approval_as_turn_ready() {
        let w = World::new(&CONFIG.replace(
            "\"me\": \"me\",",
            "\"me\": \"me\", \"review_level\": \"full\",",
        ));
        github(&w);
        check(&w, T1);
        let note = w.s.home().join("note.md");
        std::fs::write(&note, "Nothing outstanding.").unwrap();
        *w.now.borrow_mut() = T1.into();
        let session = [(
            "PR_WATCH_BACKGROUND",
            session_id(Kind::Review, "", "orders", "201"),
        )];
        let claimed = w.run(&session, "", &["review", "start-pass", "orders", "201"]);
        assert_eq!(claimed.code, 0, "{}", claimed.err);
        let mid = serve(&w, T1);
        assert_eq!(pr(&status(&mid), 201)["liveLock"], true);
        mid.stop();
        w.run(
            &session,
            "",
            &["review", "limit", "orders", "201", "checked nothing more"],
        );
        let ended = w.run(
            &session,
            "",
            &[
                "review",
                "end-pass",
                "orders",
                "201",
                "--head",
                "h201",
                "--verdict",
                "comment",
                "--note",
                note.to_str().unwrap(),
            ],
        );
        assert_eq!(ended.code, 0, "{}", ended.err);
        let server = serve(&w, T1);
        let state = status(&server);
        let offered = pr(&state, 201);
        assert_eq!(offered["turn"], "ready", "{offered}");
        assert_eq!(
            map_now(&server, "orders", 201)["state"],
            "Ready for your approval"
        );
        assert_eq!(
            offered["readyAt"],
            clock::stamp(clock::parse(T1).unwrap()),
            "{offered}"
        );
        assert_eq!(offered["liveLock"], false, "{offered}");
        assert!(
            offered["reason"]
                .as_str()
                .unwrap()
                .contains("ready for your approval"),
            "{offered}"
        );
        server.stop();
    }

    #[test]
    fn a_pass_that_ended_after_the_picture_was_read_leaves_reviewing_now() {
        let w = World::new(&CONFIG.replace(
            "\"me\": \"me\",",
            "\"me\": \"me\", \"review_level\": \"full\",",
        ));
        github(&w);
        check(&w, T1);
        let note = w.s.home().join("note.md");
        std::fs::write(&note, "Nothing outstanding.").unwrap();
        *w.now.borrow_mut() = T1.into();
        let session = [(
            "PR_WATCH_BACKGROUND",
            session_id(Kind::Review, "", "orders", "201"),
        )];
        let claimed = w.run(&session, "", &["review", "start-pass", "orders", "201"]);
        assert_eq!(claimed.code, 0, "{}", claimed.err);
        let lock = json!({"author": {"login": "me"}, "state": "CHANGES_REQUESTED", "commit": {"oid": "h201"},
            "body": "**Reviewing** · step 2 of 6 · Ticket"});
        github_with(&w, json!({"reviews": {"nodes": [lock]}}));
        check(&w, T1_5);
        let mid = serve(&w, T1_5);
        let running = pr(&status(&mid), 201);
        assert_eq!(running["turn"], "reviewing", "{running}");
        assert_eq!(running["liveLock"], true, "{running}");
        mid.stop();
        w.run(
            &session,
            "",
            &["review", "limit", "orders", "201", "checked nothing more"],
        );
        *w.now.borrow_mut() = T1_10.into();
        let ended = w.run(
            &session,
            "",
            &[
                "review",
                "end-pass",
                "orders",
                "201",
                "--head",
                "h201",
                "--verdict",
                "comment",
                "--note",
                note.to_str().unwrap(),
            ],
        );
        assert_eq!(ended.code, 0, "{}", ended.err);
        let gone = |at: &str| {
            let server = serve(&w, at);
            let card = pr(&status(&server), 201);
            server.stop();
            assert_ne!(card["turn"], "reviewing", "{card}");
            assert!(card["background"].is_null(), "{card}");
            assert_eq!(card["liveLock"], false, "{card}");
        };
        gone(T1_10);
        github(&w);
        check(&w, "2026-11-02T10:15:00Z");
        gone("2026-11-02T10:15:00Z");
    }
}

mod status_runs {
    //! The run picker's parts (the switch, part 6): a pass keeps its steps and every row it did, `GET /api/runs` lists the
    //! passes of a PR and gives one with `?at=`, a running card carries its steps (`background.progress`) and a finished
    //! one shows What it did (`past.reviewed`). `prw` runs as a program with the fake gh and the fake claude.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::reviewsworld::{check, github, serve, CONFIG, T1};
    use common::server::Server;
    use common::shape::reads;
    use common::World;
    use serde_json::{json, Value};

    fn session_name() -> &'static str {
        session_id(Kind::Review, "", "orders", "201")
    }
    const BOOK: &str = "to keep the lock and the status current";

    fn get(server: &Server, path: &str) -> Value {
        let said = server.api("GET", path, &json!({}));
        assert_eq!(said.code, 200, "{path}: {}", said.body);
        said.json()
    }

    /// A word of the review session at `now`, as its Claude runs it.
    fn say(w: &World, now: &str, words: &[&str]) {
        *w.now.borrow_mut() = now.into();
        let run = w.run(&[("PR_WATCH_BACKGROUND", session_name())], "", words);
        assert_eq!(run.code, 0, "{words:?}: {}", run.err);
    }

    /// The hook of a tool call the session made at `now`.
    fn tool(w: &World, now: &str, name: &str, input: Value) {
        *w.now.borrow_mut() = now.into();
        let hook = json!({"tool_name": name, "tool_input": input}).to_string();
        let run = w.event("rev", session_name(), "tool", &hook);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn beat(w: &World, now: &str, step: &str, detail: &str) {
        say(
            w,
            now,
            &[
                "review",
                "heartbeat",
                "orders",
                "201",
                "--step",
                step,
                "--detail",
                detail,
            ],
        );
    }

    fn pr_201(state: &Value) -> Value {
        state["repos"][0]["prs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|one| one["number"] == 201)
            .cloned()
            .unwrap_or_else(|| panic!("no PR 201 in {state:#}"))
    }

    fn names(steps: &Value, state: &str) -> Vec<String> {
        steps
            .as_array()
            .unwrap()
            .iter()
            .filter(|step| step["state"] == state)
            .map(|step| step["name"].as_str().unwrap().into())
            .collect()
    }

    #[test]
    fn a_pass_keeps_its_steps_and_rows_and_the_page_lists_and_opens_its_runs() {
        let w = World::new(CONFIG);
        github(&w);
        check(&w, T1);
        let findings = w.s.home().join("findings.json");
        let review = json!({"body": "", "comments": [
        {"path": "src/a.rs", "line": 4, "body": "Rename this."},
        {"path": "src/b.rs", "line": 9, "body": "Drop this."}]});
        std::fs::write(&findings, review.to_string()).unwrap();
        let note = w.s.home().join("note.md");
        std::fs::write(&note, "Two things to fix.").unwrap();

        // the pass at work: each step with the rows its session did in it
        say(
            &w,
            "2026-11-02T10:00:10Z",
            &["review", "start-pass", "orders", "201"],
        );
        tool(
            &w,
            "2026-11-02T10:00:10Z",
            "Bash",
            json!({"command": "prw review start-pass orders 201"}),
        );
        beat(&w, "2026-11-02T10:01:00Z", "2", "reading the ticket");
        let ticket =
            json!({"file_path": "/work/PRJ-1.xml", "description": "to know what the PR must do"});
        tool(&w, "2026-11-02T10:01:10Z", "Read", ticket);
        beat(&w, "2026-11-02T10:02:00Z", "3", "reading the code");
        tool(
            &w,
            "2026-11-02T10:02:10Z",
            "Read",
            json!({"file_path": "src/a.rs"}),
        );
        tool(
            &w,
            "2026-11-02T10:02:20Z",
            "Read",
            json!({"file_path": "src/a.rs"}),
        );
        tool(
            &w,
            "2026-11-02T10:02:30Z",
            "Read",
            json!({"file_path": "src/b.rs"}),
        );
        beat(&w, "2026-11-02T10:03:00Z", "4", "looking for problems");
        tool(
            &w,
            "2026-11-02T10:03:10Z",
            "Grep",
            json!({"pattern": "unwrap", "description": "looking for a panic"}),
        );

        // a running card carries its steps: the one it is at works, the ones behind it are done.
        // One server for the whole test: a second start binds the kept port again, which another test may hold by then.
        let server = serve(&w, "2026-11-02T10:06:00Z");
        let progress = pr_201(&get(&server, "/api/status"))["background"]["progress"].clone();
        assert_eq!(
            (
                progress["step"].as_u64(),
                progress["of"].as_u64(),
                progress["name"].as_str()
            ),
            (Some(4), Some(6), Some("Find")),
            "{progress}"
        );
        assert_eq!(progress["detail"], "looking for problems");
        assert_eq!(progress["actions"], 1);
        assert_eq!(
            progress["changedAt"], "2026-11-02T10:03:10Z",
            "its newest row"
        );
        assert_eq!(
            names(&progress["steps"], "done"),
            ["Lock", "Ticket", "Code"]
        );
        assert_eq!(names(&progress["steps"], "working"), ["Find"]);
        assert_eq!(
            names(&progress["steps"], "waiting"),
            ["Comments", "Verdict"]
        );
        assert_eq!(progress["steps"][2]["actions"], 3, "{progress}");
        assert_eq!(
            progress["did"][3],
            json!(["Code", "read `src/b.rs`", "", 1, ""]),
            "{progress}"
        );

        // the end: the findings go up, the verdict is posted
        beat(&w, "2026-11-02T10:04:00Z", "5", "posting comments");
        tool(
            &w,
            "2026-11-02T10:04:10Z",
            "Bash",
            json!({"command": "prw review post orders 201 findings.json"}),
        );
        say(
            &w,
            "2026-11-02T10:04:10Z",
            &[
                "review",
                "post",
                "orders",
                "201",
                findings.to_str().unwrap(),
            ],
        );
        beat(&w, "2026-11-02T10:05:00Z", "6", "posting the verdict");
        tool(
            &w,
            "2026-11-02T10:05:30Z",
            "Bash",
            json!({"command": "prw review end-pass orders 201"}),
        );
        say(
            &w,
            "2026-11-02T10:05:30Z",
            &["review", "limit", "orders", "201", "checked nothing more"],
        );
        say(
            &w,
            "2026-11-02T10:05:30Z",
            &[
                "review",
                "end-pass",
                "orders",
                "201",
                "--head",
                "h201",
                "--verdict",
                "comment",
                "--note",
                note.to_str().unwrap(),
            ],
        );

        // the list: one run, in the words the picker shows
        let list = get(&server, "/api/runs?repo=orders&pr=201");
        reads(&list, "runs");
        let at = "2026-11-02T10:05:30Z";
        assert_eq!(
            list["runs"],
            json!([{"at": at, "head": "h201", "outcome": "2 findings", "tone": "amber", "findings": 2, "kind": "full"}])
        );

        // the window's picker: the same run worded for it, and the one to show while none runs
        let did = get(&server, "/api/did?repo=orders&pr=201");
        let label = did["runs"][0]["label"].as_str().unwrap();
        assert!(label.ends_with(" \u{b7} h201 \u{b7} 2 findings"), "{did}");
        assert_eq!(
            (did["runs"][0]["tone"].as_str(), did["pick"].as_str()),
            (Some("amber"), Some(at)),
            "{did}"
        );
        let panel = get(&server, &format!("/api/did?repo=orders&pr=201&at={at}"));
        assert_eq!(panel["panel"]["title"], "What the review did", "{panel}");
        assert_eq!(
            panel["panel"]["steps"].as_array().unwrap().len(),
            6,
            "{panel}"
        );
        assert_eq!(
            panel["panel"]["result"],
            json!({"tone": "amber", "words": "2 findings"}),
            "{panel}"
        );
        assert_eq!(
            server
                .api("GET", "/api/did?repo=orders&pr=201&at=today", &json!({}))
                .code,
            400
        );

        // the run: six steps with their counts, and every row in the order it ran, a repeat merged
        let one = get(&server, &format!("/api/runs?repo=orders&pr=201&at={at}"));
        reads(&one, "run");
        let run = &one["run"];
        assert_eq!(run["title"], "all 6 steps done");
        assert_eq!(
            (
                run["startedAt"].as_str(),
                run["endedAt"].as_str(),
                run["head"].as_str()
            ),
            (Some("2026-11-02T10:00:10Z"), Some(at), Some("h201"))
        );
        let counts: Vec<(String, Value)> = run["steps"]
            .as_array()
            .unwrap()
            .iter()
            .map(|step| {
                (
                    step["state"].as_str().unwrap().into(),
                    step["actions"].clone(),
                )
            })
            .collect();
        let done = |actions: Value| ("done".to_string(), actions);
        assert_eq!(
            counts,
            [
                done(json!(1)),
                done(json!(1)),
                done(json!(3)),
                done(json!(1)),
                done(json!(1)),
                done(json!(1))
            ],
            "{run}"
        );
        assert_eq!(
            run["steps"][1]["what"],
            "reads the story and its acceptance criteria"
        );
        assert_eq!(
            run["did"],
            json!([
                [
                    "Lock",
                    "pr-watch bookkeeping: review start-pass",
                    BOOK,
                    1,
                    "bookkeeping"
                ],
                [
                    "Ticket",
                    "read `/work/PRJ-1.xml`",
                    "to know what the PR must do",
                    1,
                    ""
                ],
                ["Code", "read `src/a.rs`", "", 2, ""],
                ["Code", "read `src/b.rs`", "", 1, ""],
                [
                    "Find",
                    "searched for `unwrap`",
                    "looking for a panic",
                    1,
                    ""
                ],
                [
                    "Comments",
                    "pr-watch bookkeeping: review post",
                    BOOK,
                    1,
                    "bookkeeping"
                ],
                [
                    "Verdict",
                    "pr-watch bookkeeping: review end-pass",
                    BOOK,
                    1,
                    "bookkeeping"
                ],
            ])
        );
        assert_eq!(
            get(&server, "/api/status")["repos"][0]["prs"][0]
                .get("past")
                .map(|past| past.is_null()),
            Some(true),
            "its session still stands open"
        );
        for (path, code) in [
            ("/api/runs?repo=orders&pr=201&at=2026-11-02T10:09:09Z", 404),
            ("/api/runs?repo=orders&pr=201&at=today", 400),
            ("/api/runs?repo=orders&pr=abc", 400),
            ("/api/runs?repo=..&pr=201", 400),
        ] {
            assert_eq!(server.api("GET", path, &json!({})).code, code, "{path}");
        }
        assert_eq!(
            get(&server, "/api/runs?repo=orders&pr=202")["runs"],
            json!([]),
            "a PR no pass ran on"
        );

        // once its session closed, the card's What it did is the run
        let closed = server.api(
            "POST",
            "/api/action",
            &json!({"action": "review-close", "repo": "orders", "pr": 201}),
        );
        assert_eq!(closed.code, 200, "{}", closed.body);
        let past = pr_201(&get(&server, "/api/status"))["past"].clone();
        let reviewed = &past["reviewed"];
        assert_eq!(reviewed["title"], "all 6 steps done", "{past}");
        assert_eq!(reviewed["steps"], run["steps"]);
        assert_eq!(reviewed["did"], run["did"]);
        assert_eq!(
            (
                reviewed["startedAt"].as_str(),
                reviewed["endedAt"].as_str(),
                reviewed["head"].as_str()
            ),
            (Some("2026-11-02T10:00:10Z"), Some(at), Some("h201"))
        );
        server.stop();
    }

    #[test]
    fn a_stopped_pass_keeps_what_it_did_so_far_and_says_it_was_stopped() {
        let w = World::new(CONFIG);
        github(&w);
        check(&w, T1);
        say(
            &w,
            "2026-11-02T10:00:10Z",
            &["review", "start-pass", "orders", "201"],
        );
        beat(&w, "2026-11-02T10:02:00Z", "3", "reading the code");
        tool(
            &w,
            "2026-11-02T10:02:10Z",
            "Read",
            json!({"file_path": "src/a.rs"}),
        );
        let server = serve(&w, "2026-11-02T10:03:00Z");
        let stopped = server.api(
            "POST",
            "/api/action",
            &json!({"action": "review-stop", "repo": "orders", "pr": 201}),
        );
        assert_eq!(stopped.code, 200, "{}", stopped.body);

        let list = get(&server, "/api/runs?repo=orders&pr=201");
        reads(&list, "runs");
        assert_eq!(
            list["runs"],
            json!([{"at": "2026-11-02T10:03:00Z", "head": "h201", "outcome": "stopped", "tone": "red", "findings": 0, "kind": "full"}])
        );
        let run = get(
            &server,
            "/api/runs?repo=orders&pr=201&at=2026-11-02T10:03:00Z",
        )["run"]
            .clone();
        assert_eq!(run["title"], "stopped");
        assert_eq!(names(&run["steps"], "done"), ["Lock", "Ticket"]);
        assert_eq!(names(&run["steps"], "skipped"), ["Code"]);
        assert_eq!(run["steps"][2]["why"], "stopped during this step");
        assert_eq!(
            names(&run["steps"], "waiting"),
            ["Find", "Comments", "Verdict"]
        );
        assert_eq!(run["did"], json!([["Code", "read `src/a.rs`", "", 1, ""]]));
        server.stop();
    }

    #[test]
    fn a_running_card_carries_the_lock_the_old_server_gave_it() {
        let w = World::new(CONFIG);
        github(&w);
        check(&w, T1);
        say(
            &w,
            "2026-11-02T10:00:10Z",
            &["review", "start-pass", "orders", "201"],
        );
        beat(&w, "2026-11-02T10:02:00Z", "3", "reading the code");
        tool(
            &w,
            "2026-11-02T10:02:10Z",
            "Read",
            json!({"file_path": "src/a.rs"}),
        );

        // seven minutes after its newest row: the lock is slow (300 s; stuck from 600 s), with the progress under the old names
        let server = serve(&w, "2026-11-02T10:09:10Z");
        let pr = pr_201(&get(&server, "/api/status"));
        let (lock, progress) = (&pr["lock"], &pr["background"]["progress"]);
        assert!(
            lock.is_object(),
            "a running pass fills the card's lock: {pr:#}"
        );
        for key in [
            "step", "of", "name", "detail", "waiting", "actions", "steps", "did",
        ] {
            assert_eq!(lock[key], progress[key], "lock.{key}");
        }
        assert_eq!(lock["step"], 3);
        assert_eq!(lock["detail"], "reading the code");
        assert_eq!(lock["changedAt"], "2026-11-02T10:02:10Z");
        assert_eq!(lock["age"], 420);
        assert_eq!(lock["state"], "slow");
        assert_eq!(lock["local"], true);
        server.stop();
    }
}

mod status_sessions {
    //! The sessions' parts of what the page reads (the switch, part 4): the Sessions sheet as the page draws it (a row for
    //! each session, live first, what it can do, the rogue ones and End it), and a card's `live` (the line of the session
    //! working on it) and `past` (its review session once it has closed). `prw` runs as a program with the fake claude.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::server::Server;
    use common::shape::reads;
    use common::{wait, World};
    use serde_json::{json, Value};

    const CONFIG: &str = r#"{"repos": [{"repo": "acme/orders", "name": "orders", "auto_review": false}], "me": "me", "session_list": true}"#;
    fn fix_id() -> &'static str {
        session_id(Kind::Fix, "PRJ-1", "orders", "121")
    }
    fn review_id() -> &'static str {
        session_id(Kind::Review, "", "orders", "122")
    }

    fn picture(w: &World, number: u32, mine: bool) {
        let one = json!({"key": format!("orders#{number}"), "mine": mine, "head": "h1", "base": "main",
        "title": "Fix the name", "author": if mine { "me" } else { "ann" }});
        let run = w.run(
            &[],
            &json!({"pictures": [one]}).to_string(),
            &["state", "pictures", "--json"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn get(server: &Server, path: &str) -> Value {
        let said = server.api("GET", path, &json!({}));
        assert_eq!(said.code, 200, "{path}: {}", said.body);
        said.json()
    }

    fn sheet(server: &Server) -> Value {
        let sheet = get(server, "/api/sessions");
        reads(&sheet, "sessions");
        sheet
    }

    fn row(sheet: &Value, tmux: &str) -> Option<Value> {
        sheet["rows"]
            .as_array()
            .unwrap()
            .iter()
            .find(|one| one["tmux"] == tmux)
            .cloned()
    }

    fn pr(state: &Value, list: &str, number: u64) -> Value {
        let all = if list == "myPrs" {
            state["myPrs"].clone()
        } else {
            state["repos"][0]["prs"].clone()
        };
        all.as_array()
            .unwrap()
            .iter()
            .find(|one| one["number"] == number)
            .cloned()
            .unwrap_or_else(|| panic!("no PR {number} in {state:#}"))
    }

    fn end(w: &World, id: &str) {
        // a program that ends with no done is started again once, then the session is over
        for round in 0..2 {
            w.s.prw(&["send", id, "quit"]);
            assert!(
                wait(|| w.sessions().iter().all(|one| one["id"] != id)),
                "{round}"
            );
            assert_eq!(w.event("end", id, "end", "").code, 0);
        }
        assert_eq!(w.state_of(id), "ended");
    }

    #[test]
    fn the_sessions_sheet_and_a_cards_session_lines_as_the_page_reads_them() {
        let w = World::new(CONFIG);
        picture(&w, 121, true);
        picture(&w, 122, false);
        let (fix_folder, review_folder) = (w.folder("fix"), w.folder("review"));
        let start = |tag: &str, kind: &str, pr: &str, folder: &std::path::Path, ticket: &[&str]| {
            let mut flags = vec![
                "--repo",
                "orders",
                "--pr",
                pr,
                "--folder",
                folder.to_str().unwrap(),
            ];
            flags.extend_from_slice(ticket);
            w.start(tag, kind, &flags)
        };
        assert_eq!(
            start("fix", "fix", "121", &fix_folder, &["--ticket", "PRJ-1"])["id"],
            fix_id()
        );
        assert_eq!(
            start("review", "review", "122", &review_folder, &[])["id"],
            review_id()
        );
        // the fix session says what it does: its words at its stop, its newest tool call
        let said = json!({"last_assistant_message": "Fixing the name"}).to_string();
        assert_eq!(w.event("fix", fix_id(), "stop", &said).code, 0);
        let tool = json!({"tool_name": "Bash", "tool_input": {"description": "Run the tests"}})
            .to_string();
        assert_eq!(w.event("fix", fix_id(), "tool", &tool).code, 0);
        let server = Server::start(&w.s, &[]);

        // the sheet: a row for each session, the page's words for what it is and what its buttons do
        let sessions = sheet(&server);
        assert_eq!(
            (sessions["live"].as_u64(), sessions["rogue"].as_u64()),
            (Some(2), Some(0))
        );
        assert_eq!(
            (
                sessions["page"].as_u64(),
                sessions["pages"].as_u64(),
                sessions["total"].as_u64()
            ),
            (Some(1), Some(1), Some(2))
        );
        let (fix, review) = (
            row(&sessions, fix_id()).expect("the fix row"),
            row(&sessions, review_id()).expect("the review row"),
        );
        assert_eq!(
            (
                fix["repo"].as_str(),
                fix["pr"].as_u64(),
                fix["job"].as_str()
            ),
            (Some("orders"), Some(121), Some("fix session")),
            "{fix}"
        );
        assert_eq!(
            (
                fix["state"].as_str(),
                fix["rogue"].as_str(),
                fix["own"].as_str()
            ),
            (Some("running"), Some(""), Some("")),
            "{fix}"
        );
        assert_eq!(
            fix["can"],
            json!({"term": true, "end": "", "export": true, "endIt": false}),
            "{fix}"
        );
        assert_eq!(review["job"], "review");
        assert_eq!(
            review["can"]["end"], "review-stop",
            "a running review is stopped from its row: {review}"
        );

        // a card: the line of the fix session working on it, and no past while a session of its PR runs
        let state = get(&server, "/api/status");
        reads(&state, "status");
        let (mine, other) = (pr(&state, "myPrs", 121), pr(&state, "repos", 122));
        let line = &mine["live"][0];
        assert_eq!(
            (line["fix"].as_bool(), line["who"].as_str()),
            (Some(true), Some(fix_id())),
            "{mine}"
        );
        assert_eq!(
            (
                line["doing"].as_str(),
                line["now"].as_str(),
                line["busy"].as_bool()
            ),
            (Some("Fixing the name"), Some("Run the tests"), Some(true)),
            "{line}"
        );
        assert!(
            line["text"]
                .as_str()
                .is_some_and(|text| text.contains("Fixing the name")),
            "{line}"
        );
        assert_eq!(
            other["live"][0]["fix"], false,
            "the review's own line: {other}"
        );
        assert_eq!(other["past"], Value::Null, "its session still runs");

        // a review session that closed: its row is ended and cannot be opened or stopped; its card says when it was
        end(&w, review_id());
        let closed = row(&sheet(&server), review_id()).expect("the ended row");
        assert_eq!(closed["state"], "ended");
        assert_eq!(closed["can"]["term"], false, "{closed}");
        assert_eq!(closed["can"]["end"], "");
        let claude = w
            .sheet()
            .into_iter()
            .find(|one| one["id"] == review_id())
            .unwrap()["claude"]
            .clone();
        let state = get(&server, "/api/status");
        let other = pr(&state, "repos", 122);
        assert_eq!(other["live"], json!([]));
        assert_eq!(other["past"]["session"], claude, "{other}");
        assert_eq!(other["past"]["open"], false);
        assert!(
            other["past"]["at"].is_string() && other["past"]["startedAt"].is_string(),
            "{other}"
        );

        // a host no record owns is a red row; End it names it by the window's name and ends it; a session of PR Watch is not ended so
        let rogue = w.s.prw(&["host", "rogue1", "--", "claude"]);
        assert_eq!(rogue.code, 0, "{}", rogue.err);
        let sessions = sheet(&server);
        let red = row(&sessions, "rogue1").expect("the rogue row");
        assert!(
            red["rogue"].as_str().is_some_and(|why| !why.is_empty()),
            "{red}"
        );
        assert_eq!(red["can"]["endIt"], true);
        assert_eq!(sessions["rogue"], 1);
        let end_it = |tmux: &str| {
            server
                .api(
                    "POST",
                    "/api/action",
                    &json!({"action": "end-rogue", "tmux": tmux}),
                )
                .code
        };
        assert_eq!(end_it(fix_id()), 409);
        assert_eq!(end_it("rogue1"), 200);
        assert!(wait(|| row(&sheet(&server), "rogue1").is_none()), "ended");
        server.stop();
    }

    // ---- a conflict row names the session that solves it, and the base it conflicts with

    fn conflicting(w: &World, number: u32, branch: &str, base: &str, conflicts: bool) {
        let one = json!({"key": format!("orders#{number}"), "mine": true, "head": "h1", "base": base, "branch": branch,
        "title": "Fix the name", "author": "me", "conflicts": conflicts, "behind_main": !conflicts});
        let run = w.run(
            &[],
            &json!({"pictures": [one]}).to_string(),
            &["state", "pictures", "--json"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn session(w: &World, kind: &str, number: &str) -> String {
        let folder = w.folder(kind);
        let flags = [
            "--repo",
            "orders",
            "--pr",
            number,
            "--folder",
            folder.to_str().unwrap(),
            "--ticket",
            "PRJ-1791",
        ];
        w.start(kind, kind, &flags)["id"]
            .as_str()
            .unwrap()
            .to_string()
    }

    fn conflict_row(card: &Value) -> Value {
        card["ready"]["line"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|one| one["kind"] == "conflict")
            .cloned()
            .unwrap_or_else(|| panic!("no conflict row in {card}"))
    }

    #[test]
    fn a_conflict_row_names_its_live_session_and_the_base_it_conflicts_with() {
        let w = World::new(CONFIG);
        conflicting(&w, 172, "feature/PRJ-1791", "main", true);
        let id = session(&w, "conflict", "172");
        assert_eq!(id, session_id(Kind::Conflict, "PRJ-1791", "orders", "172"));
        let tool = json!({"tool_name": "Bash", "tool_input": {"description": "running tests"}})
            .to_string();
        assert_eq!(w.event("conflict", &id, "tool", &tool).code, 0);
        let server = Server::start(&w.s, &[]);

        let card = pr(&get(&server, "/api/status"), "myPrs", 172);
        assert_eq!(card["behindMain"]["branch"], "main", "{card}");
        assert_eq!(card["solve"]["who"], id, "{card}");
        assert!(card["solve"]["at"].is_string(), "{card}");
        let line = &card["live"][0];
        assert_eq!(
            (
                line["fix"].as_bool(),
                line["who"].as_str(),
                line["now"].as_str()
            ),
            (Some(true), Some(id.as_str()), Some("running tests")),
            "{line}"
        );
        let row = conflict_row(&card);
        assert_eq!(row["say"], format!("Conflicts with main · {id}"), "{row}");
        assert_eq!(row["owner"], id);
        assert_eq!(
            card["ready"]["missing"]
                .as_array()
                .unwrap()
                .iter()
                .find(|one| one["kind"] == "conflict")
                .map(|one| one["owner"].clone()),
            Some(json!(id))
        );

        // the session is over: the row keeps its old words and Solve comes back
        end(&w, &id);
        let card = pr(&get(&server, "/api/status"), "myPrs", 172);
        assert_eq!(card["solve"], Value::Null, "{card}");
        let row = conflict_row(&card);
        assert!(
            row["say"].as_str().is_some_and(
                |say| say.starts_with("Conflicts with main · ") && !say.contains("conflict-")
            ),
            "{row}"
        );
        assert_ne!(row["owner"], id);
    }

    #[test]
    fn a_fix_session_alone_does_not_solve_a_conflict() {
        let w = World::new(CONFIG);
        conflicting(&w, 173, "feature/PRJ-1791", "main", true);
        session(&w, "fix", "173");
        let server = Server::start(&w.s, &[]);
        let card = pr(&get(&server, "/api/status"), "myPrs", 173);
        assert_eq!(card["solve"], Value::Null, "{card}");
        assert_eq!(card["live"][0]["fix"], true);
        assert!(!conflict_row(&card)["say"]
            .as_str()
            .unwrap()
            .contains("fix-"));
    }

    #[test]
    fn a_conflict_says_the_base_it_is_built_on() {
        let w = World::new(CONFIG);
        conflicting(&w, 174, "feature/y", "feature/x", true);
        let server = Server::start(&w.s, &[]);
        let card = pr(&get(&server, "/api/status"), "myPrs", 174);
        assert_eq!(card["behindMain"]["branch"], "feature/x", "{card}");
        assert!(
            conflict_row(&card)["say"]
                .as_str()
                .unwrap()
                .starts_with("Conflicts with feature/x · "),
            "{card}"
        );
        conflicting(&w, 175, "feature/y", "main", false);
        let card = pr(&get(&server, "/api/status"), "myPrs", 175);
        assert_eq!(card["behindMain"]["branch"], "main", "{card}");
    }
}

mod status_threads {
    //! What the page reads of a review that took your approval (Approve again) and of the session lines of a PR of yours
    //! (the switch, part 5). `prw` runs as a program with the fake gh and the fake claude.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{answer, node, world_for};
    use common::gitworld::kept;
    use common::server::Server;
    use common::shape::reads;
    use common::World;
    use serde_json::{json, Value};

    const FULL: &str = r#"{"me": "me", "check_interval": 0, "review_level": "full",
    "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;
    const REVIEWS: &str = "repos/acme/orders/pulls/301/reviews";

    fn status(server: &Server) -> Value {
        let said = server.api("GET", "/api/status", &json!({}));
        assert_eq!(said.code, 200, "{}", said.body);
        said.json()
    }

    fn pr(state: &Value, number: u64) -> Value {
        state["repos"][0]["prs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|one| one["number"] == number)
            .cloned()
            .unwrap_or_else(|| panic!("no PR {number} in {state:#}"))
    }

    fn mine_at(state: &str) -> Value {
        json!({"author": {"login": "me"}, "state": state, "commit": {"oid": "h301"}})
    }

    /// GitHub's world: PR 301 of ann, with these reviews of yours on it, and what a pass posts.
    fn github(w: &World, reviews: Vec<Value>) {
        let prs = [(
            301,
            node(
                301,
                "ann",
                "Fix a thing",
                json!({"reviews": {"nodes": reviews}}),
            ),
        )];
        w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "301\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
            answer(&["api", "repos/acme/orders/pulls/301"], &[], "open\th301\tann\tmain\n".into()),
            answer(&["api", REVIEWS], &["event=REQUEST_CHANGES"], "9001\n".into()),
            answer(&["api", REVIEWS], &["event=APPROVE"], "9003\n".into()),
            answer(&["api", &format!("{REVIEWS}/9001")], &[], "{}".into()),
            answer(&["api", &format!("{REVIEWS}/9001/dismissals")], &[], "{}".into()),
        ]})
        .to_string(),
    );
    }

    fn check(w: &World) {
        let run = w.run(&[], "", &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn review(w: &World, words: &[&str]) {
        let run = w.run(&[("PR_WATCH_BACKGROUND", "s1")], "", words);
        assert_eq!(run.code, 0, "{}{}", run.out, run.err);
    }

    fn approvals(w: &World) -> usize {
        w.s.gh_calls()
            .iter()
            .filter(|call| call.join(" ").contains("event=APPROVE"))
            .count()
    }

    fn approve(server: &Server) -> Value {
        server
            .api(
                "POST",
                "/api/approve",
                &json!({"repo": "orders", "pr": 301, "head": "h301"}),
            )
            .json()
    }

    #[test]
    fn a_review_that_took_your_approval_offers_approve_again_until_you_press_it_once() {
        let w = World::new(FULL);
        github(&w, vec![mine_at("APPROVED")]);
        check(&w);
        let server = Server::start(&w.s, &[]);
        let before = pr(&status(&server), 301);
        assert_eq!(before["approvalDropped"], Value::Null, "{before}");

        // a pass puts its lock over your approval and ends with no verdict: the approval is gone, the card says so
        review(&w, &["review", "start-pass", "orders", "301"]);
        review(
            &w,
            &["review", "limit", "orders", "301", "checked nothing more"],
        );
        review(
            &w,
            &[
                "review",
                "end-pass",
                "orders",
                "301",
                "--head",
                "h301",
                "--verdict",
                "none",
            ],
        );
        let lock = [
            mine_at("APPROVED"),
            mine_at("CHANGES_REQUESTED"),
            mine_at("DISMISSED"),
        ];
        github(&w, lock.to_vec());
        check(&w);
        let state = status(&server);
        reads(&state, "status");
        let card = pr(&state, 301);
        assert_eq!(card["approvalDropped"], "h301", "{card}");

        // Approve again posts your approval once, at that head, and the card stops offering it
        assert_eq!(approvals(&w), 0);
        assert_eq!(approve(&server)["ok"], true);
        assert_eq!(approvals(&w), 1);
        assert_eq!(approve(&server)["ok"], false, "once");
        assert_eq!(approvals(&w), 1);
        assert_eq!(pr(&status(&server), 301)["approvalDropped"], Value::Null);

        // GitHub counts your approval again: nothing was dropped
        github(&w, [lock.to_vec(), vec![mine_at("APPROVED")]].concat());
        check(&w);
        assert_eq!(pr(&status(&server), 301)["approvalDropped"], Value::Null);
    }

    #[test]
    fn approve_again_waits_while_a_review_runs_and_while_your_change_request_stands() {
        let w = World::new(FULL);
        github(&w, vec![mine_at("APPROVED")]);
        check(&w);
        let server = Server::start(&w.s, &[]);
        review(&w, &["review", "start-pass", "orders", "301"]);
        let running = approve(&server);
        assert_eq!(running["ok"], false, "{running}");
        assert!(
            running["message"].as_str().unwrap_or("").contains("review"),
            "{running}"
        );
        assert_eq!(approvals(&w), 0);

        // the pass asks for changes: that request stands, so the approval is not offered again
        review(
            &w,
            &["review", "limit", "orders", "301", "checked nothing more"],
        );
        review(
            &w,
            &[
                "review",
                "end-pass",
                "orders",
                "301",
                "--head",
                "h301",
                "--verdict",
                "request",
            ],
        );
        let asked = [mine_at("APPROVED"), mine_at("CHANGES_REQUESTED")];
        github(&w, asked.to_vec());
        check(&w);
        assert_eq!(pr(&status(&server), 301)["approvalDropped"], Value::Null);
        assert_eq!(approve(&server)["ok"], false);
        assert_eq!(approvals(&w), 0);
    }

    const FIXING: &str = r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}],
    "auto_review": {"models": {"fix": {"model": "sonnet", "effort": "high"}}}}"#;
    const T0: &str = "2026-11-02T10:00:00Z";
    const T1: &str = "2026-11-02T10:01:00Z";
    const T3: &str = "2026-11-02T10:03:00Z";
    const T4: &str = "2026-11-02T10:04:00Z";
    const T6: &str = "2026-11-02T10:06:00Z";
    const T13: &str = "2026-11-02T10:13:00Z";
    const T14: &str = "2026-11-02T10:14:00Z";
    const T15: &str = "2026-11-02T10:15:00Z";
    const T30: &str = "2026-11-02T10:30:00Z";
    fn fix_id() -> &'static str {
        session_id(Kind::Fix, "ORD-5", "orders", "167")
    }

    /// GitHub's world: PR 167 of yours with a finding of yours and a comment of a teammate.
    fn mine_github(w: &World) {
        let thread = |id: &str, by: &str, body: &str| {
            json!({"id": id, "isResolved": false, "isOutdated": false, "path": "b.txt", "line": 1,
            "comments": {"nodes": [{"author": {"login": by, "name": by}, "body": body,
                "url": format!("https://github.com/acme/orders/pull/167#{id}"), "createdAt": "2026-11-02T09:00:00Z"}]}})
        };
        let fields = json!({"reviewThreads": {"nodes": [thread("PRRT_me", "me", "rename it"), thread("t-1", "ann", "why?")]}});
        let prs = [(167, node(167, "me", "ORD-5 Add the thing", fields))];
        w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
        ]})
        .to_string(),
    );
    }

    fn at(w: &World, now: &str, words: &[&str]) -> testkit::Run {
        *w.now.borrow_mut() = now.into();
        let run = w.run(&[], "", words);
        assert_eq!(run.code, 0, "{words:?}: {}{}", run.out, run.err);
        run
    }

    fn serve(w: &World, now: &str) -> Server {
        Server::start(&w.s, &[("PRW_NOW", now)])
    }

    fn card(server: &Server) -> Value {
        let state = status(server);
        reads(&state, "status");
        state["myPrs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|one| one["number"] == 167)
            .cloned()
            .unwrap_or_else(|| panic!("no PR 167 in {state:#}"))
    }

    fn tell(server: &Server, body: Value) -> Value {
        let mut body = body;
        body["action"] = json!("thread-tell");
        body["repo"] = json!("orders");
        body["pr"] = json!(167);
        server.api("POST", "/api/action", &body).json()
    }

    #[test]
    fn the_session_told_and_who_is_on_each_item_as_the_card_reads_them() {
        let w = World::new(FIXING);
        mine_github(&w);
        at(&w, T0, &["check", "--once"]);
        at(&w, T0, &["switch", "orders#167", "auto_fix", "on"]);
        let job = kept(&w.s, "orders#167")["job"]
            .as_str()
            .unwrap()
            .to_string();
        at(
            &w,
            T0,
            &[
                "state",
                "item",
                "orders#167",
                "f1",
                "found",
                "--by",
                "app",
                "--job",
                &job,
                "--kind",
                "finding",
            ],
        );

        // nobody is on the PR: its items wait for a session
        let server = serve(&w, T0);
        let waiting = card(&server);
        assert_eq!(waiting["thread"]["tell"]["state"], "none", "{waiting}");
        assert_eq!(waiting["thread"]["owners"]["f1"]["kind"], "waits");
        assert_eq!(waiting["thread"]["owners"]["c1"]["kind"], "waits");
        server.stop();

        // a fix session holds the PR and is told its work at the next check: sent, with the time
        let folder = w.folder("fix");
        w.start(
            "fix",
            "fix",
            &[
                "--repo",
                "orders",
                "--pr",
                "167",
                "--ticket",
                "ORD-5",
                "--folder",
                folder.to_str().unwrap(),
            ],
        );
        at(&w, T1, &["check", "--once"]);
        let server = serve(&w, T6);
        let told = card(&server);
        let line = &told["thread"]["tell"];
        assert_eq!(
            (
                line["state"].as_str(),
                line["session"].as_str(),
                line["name"].as_str()
            ),
            (Some("started"), Some(fix_id()), Some(fix_id())),
            "{told}"
        );
        assert_eq!(
            (
                line["ours"].as_bool(),
                line["ticket"].as_str(),
                line["number"].as_u64()
            ),
            (Some(true), Some("ORD-5"), Some(167))
        );
        assert_eq!(line["told"]["at"], T1, "{line}");
        assert_eq!(line["ids"], json!(["f1", "c1"]));
        let sent = &told["thread"]["owners"]["f1"];
        assert_eq!(
            (
                sent["kind"].as_str(),
                sent["who"].as_str(),
                sent["at"].as_str()
            ),
            (Some("sent"), Some(fix_id()), Some(T1)),
            "{sent}"
        );

        // it reads f1: on it since then; the comment it has not read stays sent
        at(&w, T3, &["ack", "orders", "167", "f1"]);
        let reading = card(&server);
        let on = &reading["thread"]["owners"]["f1"];
        assert_eq!(
            (on["kind"].as_str(), on["since"].as_str()),
            (Some("on it"), Some(T3)),
            "{on}"
        );
        assert_eq!(reading["thread"]["owners"]["c1"]["kind"], "sent");
        assert_eq!(
            reading["thread"]["owners"]["c1"]["comment"], true,
            "a teammate's comment goes by its own words"
        );

        // 29 minutes with no answer: stuck, and the first one carries the move
        server.stop();
        let server = serve(&w, T30);
        let stuck = card(&server);
        let owner = &stuck["thread"]["owners"]["c1"];
        assert_eq!(
            (owner["kind"].as_str(), owner["since"].as_str()),
            (Some("stuck"), Some(T1)),
            "{owner}"
        );
        assert_eq!(
            (owner["acts"].as_str(), &owner["ids"]),
            (Some("stuck"), &json!(["c1"]))
        );
        assert_eq!(
            stuck["thread"]["owners"]["f1"]["kind"], "idle",
            "acked at T3, no beat since: the bug of orders#209, \"on it\" for 42 idle minutes"
        );

        // the page names a comment by its label: sending c1 finds the comment, and an id of no work finds none
        let send = |ids: Value| {
            server
                .api(
                    "POST",
                    "/api/action",
                    &json!({"action": "thread-send", "repo": "orders", "pr": 167, "ids": ids}),
                )
                .json()
        };
        assert_eq!(send(json!(["c1"]))["ok"], true);
        assert_eq!(send(json!(["c9"]))["ok"], false);

        // you stop telling it: the items wait, and Tell again goes back
        assert_eq!(
            tell(
                &server,
                json!({"do": "stop", "session": fix_id(), "name": fix_id()})
            )["ok"],
            true
        );
        let stopped = card(&server);
        assert_eq!(stopped["thread"]["tell"]["state"], "stopped", "{stopped}");
        assert_eq!(stopped["thread"]["owners"]["f1"]["kind"], "waits");
        assert_eq!(
            tell(
                &server,
                json!({"do": "again", "session": fix_id(), "name": fix_id()})
            )["ok"],
            true
        );
        assert_eq!(card(&server)["thread"]["tell"]["state"], "started");

        // Auto-fix off for the PR: nothing goes to a session by itself
        at(&w, T6, &["switch", "orders#167", "auto_fix", "off"]);
        assert_eq!(card(&server)["thread"]["tell"]["state"], "off");
        at(&w, T6, &["switch", "orders#167", "auto_fix", "on"]);

        // the ticket's own session hears none of the PR's work: the fix session still holds it
        w.start(
            "plan",
            "plan",
            &[
                "--repo",
                "orders",
                "--ticket",
                "ORD-5",
                "--folder",
                w.folder("plan").to_str().unwrap(),
            ],
        );
        let plan = card(&server);
        assert_eq!(plan["thread"]["tell"]["state"], "started", "{plan}");
        assert_eq!(plan["thread"]["tell"]["session"], fix_id());
        server.stop();
    }

    #[test]
    fn an_acked_fix_session_with_no_beat_for_ten_minutes_reads_idle_unless_it_waits() {
        let w = World::new(FIXING);
        mine_github(&w);
        at(&w, T0, &["check", "--once"]);
        at(&w, T0, &["switch", "orders#167", "auto_fix", "on"]);
        let job = kept(&w.s, "orders#167")["job"]
            .as_str()
            .unwrap()
            .to_string();
        let found = ["state", "item", "orders#167", "f1", "found", "--by", "app"];
        at(
            &w,
            T0,
            &[&found[..], &["--job", &job, "--kind", "finding"]].concat(),
        );
        let folder = w.folder("fix");
        let folder = folder.to_str().unwrap();
        let start = [
            "--repo", "orders", "--pr", "167", "--ticket", "ORD-5", "--folder", folder,
        ];
        w.start("fix", "fix", &start);
        at(&w, T1, &["check", "--once"]);
        at(&w, T3, &["ack", "orders", "167", "f1"]);

        let owner = |now: &str| {
            let server = serve(&w, now);
            let owner = card(&server)["thread"]["owners"]["f1"].clone();
            server.stop();
            owner
        };
        let idle = owner(T14);
        assert_eq!(
            (idle["kind"].as_str(), idle["since"].as_str()),
            (Some("idle"), Some(T3)),
            "{idle}"
        );
        *w.now.borrow_mut() = T4.into();
        let now = [
            "now",
            "orders",
            "167",
            "running the tests",
            "--waits",
            "Maven",
            "--on",
            "GitHub",
        ];
        let said = w.run(&[("PR_WATCH_BACKGROUND", fix_id())], "", &now);
        assert_eq!(said.code, 0, "{}{}", said.out, said.err);
        assert_eq!(owner(T15)["kind"], "on it", "it waits for a run");
    }

    #[test]
    fn an_acked_fix_session_that_beat_since_its_ack_reads_on_it_past_ten_minutes() {
        let w = World::new(FIXING);
        mine_github(&w);
        at(&w, T0, &["check", "--once"]);
        at(&w, T0, &["switch", "orders#167", "auto_fix", "on"]);
        let job = kept(&w.s, "orders#167")["job"]
            .as_str()
            .unwrap()
            .to_string();
        let found = ["state", "item", "orders#167", "f1", "found", "--by", "app"];
        at(
            &w,
            T0,
            &[&found[..], &["--job", &job, "--kind", "finding"]].concat(),
        );
        let folder = w.folder("fix");
        let folder = folder.to_str().unwrap();
        let start = [
            "--repo", "orders", "--pr", "167", "--ticket", "ORD-5", "--folder", folder,
        ];
        w.start("fix", "fix", &start);
        at(&w, T1, &["check", "--once"]);
        at(&w, T3, &["ack", "orders", "167", "f1"]);
        // the session works at T4: the watch (a tick of the server) has kept its beat
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        db.execute(
            "INSERT INTO serve (name, value) VALUES (?1, '1793613840')",
            [format!("note:sessionbeat:{}", fix_id())],
        )
        .unwrap();
        let server = serve(&w, T13);
        let owner = card(&server)["thread"]["owners"]["f1"].clone();
        server.stop();
        assert_eq!(owner["kind"], "on it", "it beat at T4: {owner}");
    }

    /// GitHub's world: PR 167 of yours with no finding and no comment of a teammate.
    fn quiet_github(w: &World) {
        let prs = [(167, node(167, "me", "ORD-5 Add the thing", json!({})))];
        w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
        ]})
        .to_string(),
    );
    }

    #[test]
    fn a_card_has_no_tell_while_no_session_is_told_and_no_work_waits() {
        let w = World::new(FIXING);
        quiet_github(&w);
        at(&w, T0, &["check", "--once"]);
        at(&w, T0, &["switch", "orders#167", "auto_fix", "on"]);
        let server = serve(&w, T0);
        let quiet = card(&server);
        assert!(quiet["thread"]["tell"].is_null(), "{quiet}");
        server.stop();

        // one open comment: the work waits for a session, Auto-fix is on and none is told
        mine_github(&w);
        at(&w, T1, &["check", "--once"]);
        let server = serve(&w, T1);
        let waiting = card(&server);
        assert_eq!(waiting["thread"]["tell"]["state"], "none", "{waiting}");
        server.stop();
    }

    /// GitHub's world: PR 167 with one open comment of a teammate.
    fn one_comment(w: &World) {
        let say = |by: &str, body: &str, at: &str| {
            json!({"author": {"login": by, "name": by}, "body": body,
            "url": format!("https://github.com/acme/orders/pull/167#{at}"), "createdAt": "2026-11-02T09:00:00Z"})
        };
        let nodes = vec![say("ann", "why?", "t-1")];
        let thread = json!({"id": "t-1", "isResolved": false, "isOutdated": false, "path": "b.txt", "line": 1,
        "comments": {"nodes": nodes}});
        let fields = json!({"reviewThreads": {"nodes": [thread]}});
        let prs = [(167, node(167, "me", "ORD-5 Add the thing", fields))];
        w.s.world(
        &json!({"answers": [
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "167\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&prs).to_string()),
        ]})
        .to_string(),
    );
    }

    #[test]
    fn a_card_whose_only_comment_is_answered_has_no_not_ready_row_and_an_open_one_has() {
        let w = World::new(FIXING);
        one_comment(&w);
        at(&w, T0, &["check", "--once"]);
        at(&w, T0, &["switch", "orders#167", "auto_fix", "on"]);
        let server = serve(&w, T0);
        // you closed it by hand: no work for a session
        let mark = json!({"repo": "orders", "pr": 167, "id": "t-1", "mark": "done"});
        assert_eq!(
            server.api("POST", "/api/teamcomments/mark", &mark).json()["ok"],
            true
        );
        let answered = card(&server);
        assert!(answered["thread"]["tell"].is_null(), "{answered}");
        assert!(answered["thread"]["owners"].as_object().unwrap().is_empty());
        let mark = json!({"repo": "orders", "pr": 167, "id": "t-1", "mark": ""});
        assert_eq!(
            server.api("POST", "/api/teamcomments/mark", &mark).json()["ok"],
            true
        );
        let open = card(&server);
        assert_eq!(open["thread"]["tell"]["state"], "none", "{open}");
        assert!(open["thread"]["tell"].get("menu").is_none(), "{open}");
        assert!(open["thread"]["tell"]["holds"].is_null(), "{open}");
        server.stop();
    }

    #[test]
    fn the_row_names_your_session_that_holds_the_ticket_while_a_comment_is_open() {
        let w = World::new(FIXING);
        one_comment(&w);
        at(&w, T0, &["check", "--once"]);
        at(&w, T0, &["switch", "orders#167", "auto_fix", "on"]);
        let held =
            crate::tickets::claimed_ticket::yours(&w, "ORD-5 void flag", &w.folder("elsewhere"));
        let server = serve(&w, T1);
        let holding = card(&server);
        assert_eq!(
            holding["thread"]["tell"]["holds"], "ORD-5 void flag",
            "{holding}"
        );
        server.stop();
        std::fs::remove_file(held).unwrap();
    }

    /// The tell of PR 167's card at `now`.
    fn tell_at(w: &World, now: &str) -> Value {
        let server = serve(w, now);
        let tell = card(&server)["thread"]["tell"].clone();
        server.stop();
        tell
    }

    #[test]
    fn a_card_in_fixing_has_no_starts_at_with_a_session_and_with_none() {
        let w = World::new(FIXING);
        mine_github(&w);
        at(&w, T0, &["check", "--once"]);
        at(&w, T0, &["switch", "orders#167", "auto_fix", "on"]);
        assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
        assert!(tell_at(&w, T0).get("startsAt").is_none());
        let held =
            crate::tickets::claimed_ticket::yours(&w, "ORD-5 void flag", &w.folder("elsewhere"));
        let with = tell_at(&w, T1);
        assert_eq!(with["holds"], "ORD-5 void flag", "{with}");
        assert!(with.get("startsAt").is_none());
        std::fs::remove_file(held).unwrap();
    }
}

/// Serve keeps its app: it opens the app when no app stream is held for a minute (here half a second).
mod app_kept {
    use super::*;

    /// A fake app in the sandbox, and a serve started with `words` on it, a minute being `60 / scale` seconds.
    fn serve_on_app(s: &Sandbox, scale: &str, words: &[&str]) -> (Server, String) {
        let app = s.root().join("Apps/PR Watch.app");
        let release = app.join("Contents/Resources/pr-watch");
        std::fs::create_dir_all(&release).unwrap();
        std::fs::write(release.join("VERSION"), "v1.0.0").unwrap();
        let mut command = s.command(Path::new(PRW));
        command
            .arg("serve")
            .args(words)
            .env("PRW_RELEASE_DIR", &release)
            .env("PRW_TIME_SCALE", scale);
        let app = std::fs::canonicalize(&app).unwrap();
        (Server::spawn(command), app.to_string_lossy().into_owned())
    }

    fn app_calls(s: &Sandbox) -> Vec<Value> {
        s.open_calls()
            .into_iter()
            .filter(|call| call["what"] == "app")
            .collect()
    }

    #[test]
    fn with_no_app_stream_the_app_opens_hidden() {
        let s = Sandbox::new(PRW);
        let (_server, app) = serve_on_app(&s, "120", &["--app"]);
        assert!(common::wait(|| !app_calls(&s).is_empty()));
        assert_eq!(
            app_calls(&s)[0],
            json!({"what": "app", "path": app, "window": "hidden"})
        );
    }

    #[test]
    fn an_app_stream_held_keeps_the_app_from_opening() {
        let s = Sandbox::new(PRW);
        let (server, _) = serve_on_app(&s, "120", &["--app"]);
        let _stream = server.app_stream();
        std::thread::sleep(Duration::from_secs(2));
        assert!(app_calls(&s).is_empty());
    }

    #[test]
    fn a_serve_started_by_hand_never_opens_an_app() {
        let s = Sandbox::new(PRW);
        let (_server, _) = serve_on_app(&s, "120", &[]);
        std::thread::sleep(Duration::from_secs(2));
        assert!(app_calls(&s).is_empty());
    }

    #[test]
    fn while_shut_down_nothing_opens_until_power_on() {
        let s = Sandbox::new(PRW);
        assert_eq!(s.prw(&["shutdown"]).code, 0);
        let (_server, _) = serve_on_app(&s, "120", &["--app"]);
        std::thread::sleep(Duration::from_secs(2));
        assert!(app_calls(&s).is_empty());
        assert_eq!(s.prw(&["power-on"]).code, 0);
        assert!(common::wait(|| !app_calls(&s).is_empty()));
    }

    #[test]
    fn after_prw_quit_nothing_opens() {
        let s = Sandbox::new(PRW);
        let (mut server, _) = serve_on_app(&s, "30", &["--app"]);
        let _stream = server.app_stream();
        drop(_stream);
        assert_eq!(s.prw(&["quit"]).code, 0);
        assert!(server.child.wait().is_ok());
        std::thread::sleep(Duration::from_secs(3));
        assert!(app_calls(&s).is_empty());
    }
}

/// The window's themes: the look `prw` keeps beside the page's theme (`mode`, `darkTheme`, `lightTheme`), read by
/// `GET /api/ui` and changed by `POST /api/ui`.
mod window_look {
    use super::*;

    fn look(server: &Server) -> Value {
        let reply = server.api("GET", "/api/ui", &json!({}));
        assert_eq!(reply.code, 200, "{}", reply.body);
        reply.json()
    }

    #[test]
    fn the_picks_are_kept_and_read_back_with_the_rest_of_the_look() {
        let s = Sandbox::new(PRW);
        let server = Server::start(&s, &[]);
        assert_eq!(look(&server), json!({"ui": {}}), "nothing kept yet");

        let picks = json!({"mode": "system", "darkTheme": "darcula", "lightTheme": "latte"});
        let kept = server.api("POST", "/api/ui", &picks);
        assert_eq!(kept.code, 200, "{}", kept.body);
        server.api("POST", "/api/ui", &json!({"motion": "reduce"}));
        assert_eq!(
            look(&server),
            json!({"ui": {"mode": "system", "darkTheme": "darcula", "lightTheme": "latte", "motion": "reduce"}}),
            "a pick stays when another key is kept"
        );
    }

    #[test]
    fn a_word_the_window_could_not_read_back_is_refused() {
        let s = Sandbox::new(PRW);
        let server = Server::start(&s, &[]);
        for bad in [
            json!({"mode": "auto"}),
            json!({"darkTheme": "No Good"}),
            json!({"lightTheme": ""}),
        ] {
            let reply = server.api("POST", "/api/ui", &bad);
            assert_eq!(reply.code, 400, "{bad}: {}", reply.body);
        }
        assert_eq!(look(&server), json!({"ui": {}}), "nothing was kept");
    }
}

/// The window's changed keys: `GET /api/keys` and `POST /api/keys`, kept by `prw` in the page's small memory.
mod window_keys {
    use super::*;

    fn keys(server: &Server) -> Value {
        let reply = server.api("GET", "/api/keys", &json!({}));
        assert_eq!(reply.code, 200, "{}", reply.body);
        reply.json()
    }

    #[test]
    fn keys_are_kept_and_read_back() {
        let s = Sandbox::new(PRW);
        let server = Server::start(&s, &[]);
        assert_eq!(keys(&server), json!({"keys": {}}), "nothing changed yet");

        let changed = json!({"check-now": "Cmd+K", "next-tab": ""});
        let reply = server.api("POST", "/api/keys", &json!({"keys": changed}));
        assert_eq!(reply.code, 200, "{}", reply.body);
        assert_eq!(reply.json(), json!({"ok": true, "message": "Kept."}));
        assert_eq!(keys(&server), json!({"keys": changed}));

        let back = server.api("POST", "/api/keys", &json!({"keys": {}}));
        assert_eq!(back.code, 200, "{}", back.body);
        assert_eq!(keys(&server), json!({"keys": {}}), "reset all keeps none");
    }

    #[test]
    fn a_failed_read_of_the_keys_answers_500_and_not_no_keys() {
        let s = Sandbox::new(PRW);
        let server = Server::start(&s, &[]);
        let kept = json!({"check-now": "Cmd+K"});
        server.api("POST", "/api/keys", &json!({"keys": kept}));

        let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
        db.execute("DROP TABLE memory", []).unwrap();
        let reply = server.api("GET", "/api/keys", &json!({}));
        assert_eq!(reply.code, 500, "{}", reply.body);
        assert_eq!(reply.json()["ok"], json!(false), "{}", reply.body);
    }

    #[test]
    fn a_key_on_two_actions_is_refused_with_its_rule() {
        let s = Sandbox::new(PRW);
        let server = Server::start(&s, &[]);
        let kept = json!({"tab-1": "Alt+1"});
        server.api("POST", "/api/keys", &json!({"keys": kept}));

        let twice = json!({"check-now": "Cmd+K", "next-tab": "Cmd+K"});
        let reply = server.api("POST", "/api/keys", &json!({"keys": twice}));
        assert_eq!(reply.code, 400, "{}", reply.body);
        assert_eq!(
            reply.json(),
            json!({"ok": false, "message": "`Cmd+K` is on check-now and next-tab."})
        );
        assert_eq!(keys(&server), json!({"keys": kept}), "nothing was kept");

        let none = server.api("POST", "/api/keys", &json!({}));
        assert_eq!(none.code, 400, "{}", none.body);
    }
}

mod json_answers {
    //! Every POST under /api/ that answers 2xx answers JSON: the page reads the answer as JSON, and one that is not counts
    //! as done only as a safety net (`api.post` in `dashboard/ui/api.js`). `prw` runs as a program in the testkit's sandbox.
    use crate::common;

    use common::server::Server;
    use common::PRW;
    use serde_json::{json, Value};
    use std::path::Path;
    use testkit::Sandbox;

    /// The POST addresses under /api/ that the walk sends `{}` to; `registered_posts` keeps this list and `SKIPPED` whole.
    const POSTS: &[&str] = &[
        "/api/action",
        "/api/app/leaving",
        "/api/app/ui-kit",
        "/api/approve",
        "/api/chat/close",
        "/api/chat/open",
        "/api/chat/seen",
        "/api/chat/send",
        "/api/chat/stop",
        "/api/chat/undo",
        "/api/config",
        "/api/config/rollback",
        "/api/errors/acknowledge",
        "/api/keys",
        "/api/merged/branch",
        "/api/merged/branches",
        "/api/merged/clear",
        "/api/merged/remove",
        "/api/my-prs/fold",
        "/api/my-prs/group",
        "/api/newticket/create",
        "/api/newticket/needed/dismiss",
        "/api/newticket/needed/open",
        "/api/newticket/title",
        "/api/newticket/unlink",
        "/api/newticket/update",
        "/api/page-error",
        "/api/phone",
        "/api/presets/delete",
        "/api/presets/preview",
        "/api/presets/save",
        "/api/refs/fetch",
        "/api/repos/add",
        "/api/reviews/band",
        "/api/rules/check",
        "/api/settings/claude/reveal",
        "/api/settings/claude/rules",
        "/api/settings/claude/switch",
        "/api/settings/github/access",
        "/api/settings/jira/login",
        "/api/settings/jira/test",
        "/api/settings/repos",
        "/api/settings/set",
        "/api/setup/rules",
        "/api/teamcomments/mark",
        "/api/teamcomments/post",
        "/api/terminal/close",
        "/api/terminal/export",
        "/api/terminal/input",
        "/api/terminal/resize",
        "/api/tickets/answer",
        "/api/tickets/auto",
        "/api/tickets/choose",
        "/api/tickets/comment-seen",
        "/api/tickets/decision",
        "/api/tickets/instructions/add",
        "/api/tickets/instructions/edit",
        "/api/tickets/instructions/mine",
        "/api/tickets/instructions/remove",
        "/api/tickets/jiramoves/read",
        "/api/tickets/mark",
        "/api/tickets/mine",
        "/api/tickets/question",
        "/api/tickets/read",
        "/api/tickets/stop",
        "/api/tickets/unclaim",
        "/api/ui",
        "/api/update/check",
        "/api/usage/mine",
        "/api/waits/after/clear",
        "/api/waits/clear",
        "/api/waits/set",
    ];

    /// Addresses with a real effect on any body, and why they stay out of the walk.
    const SKIPPED: &[(&str, &str)] = &[
        ("/api/quit", "stops the server"),
        ("/api/settings/github/sign-in", "starts a device sign-in"),
        ("/api/update", "starts the update"),
        ("/api/setup/uninstall", "removes the install"),
        ("/api/terminal/open", "starts a terminal"),
        ("/api/tickets/build", "starts a build session"),
        ("/api/tickets/start", "starts a session on a ticket"),
        ("/api/tickets/resume", "resumes a session"),
        ("/api/tickets/jiramove", "writes to Jira"),
    ];

    /// The POST addresses the server's own source registers under /api/: a `"/api/..."` literal whose route text, up to the
    /// next route or the end of the function, holds `post(` (or `Self::change(`, which wraps it), or an entry of a press table (`("/api/...", |...| ...)`).
    fn registered_posts() -> Vec<String> {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../features/serve/src");
        let mut found = Vec::new();
        for entry in std::fs::read_dir(src).unwrap() {
            let path = entry.unwrap().path();
            // the guard's list and the quit client name addresses without registering them
            if path.extension().is_none_or(|e| e != "rs")
                || path.ends_with("guard.rs")
                || path.ends_with("quit.rs")
            {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let mut rest = text.as_str();
            while let Some(at) = rest.find("\"/api/") {
                let after = &rest[at + 1..];
                let address = &after[..after.find('"').unwrap()];
                let route = &after[address.len() + 1..];
                let end = [".route(", ";", "\n    }", "\n}", "\"/api/"]
                    .iter()
                    .filter_map(|stop| route.find(stop))
                    .min()
                    .unwrap_or(route.len());
                let route = &route[..end];
                if route.contains("post(")
                    || route.contains("Self::change(")
                    || route.starts_with(", |")
                {
                    found.push(address.to_string());
                }
                rest = &after[address.len()..];
            }
        }
        found.sort();
        found.dedup();
        found
    }

    #[test]
    fn the_walk_lists_every_post_the_server_registers() {
        let mut listed: Vec<String> = POSTS.iter().map(|path| path.to_string()).collect();
        listed.extend(SKIPPED.iter().map(|(path, _)| path.to_string()));
        listed.sort();
        assert_eq!(
            listed.windows(2).find(|pair| pair[0] == pair[1]),
            None,
            "an address is both walked and skipped"
        );
        assert_eq!(
            listed,
            registered_posts(),
            "POSTS and SKIPPED must name exactly the POST routes the server registers"
        );
    }

    /// Sends `{}` to each address: it checks the routes that answer 2xx to an empty request; one that refuses `{}` is not reached.
    #[test]
    fn every_post_that_answers_2xx_answers_json() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"me": "me", "check_interval": 0, "repos": [{"repo": "acme/orders", "name": "orders"}]}"#);
        let server = Server::start(&s, &[]);
        for path in POSTS {
            let reply = server.api("POST", path, &json!({}));
            if (200..300).contains(&reply.code) {
                assert!(
                    serde_json::from_str::<Value>(&reply.body).is_ok(),
                    "{path} answered {} with no JSON: {:?}",
                    reply.code,
                    reply.body
                );
            }
        }
    }
}

/// The window's Welcome tab: `GET /api/welcome` lists what PR Watch lacks, one row each, as `prw`'s own checks find it.
mod welcome_rows {
    use super::*;

    fn rows(server: &Server) -> Vec<String> {
        let reply = server.api("GET", "/api/welcome", &json!({}));
        assert_eq!(reply.code, 200, "{}", reply.body);
        reply.json()["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .map(|row| row["key"].as_str().unwrap_or_default().to_string())
            .collect()
    }

    #[test]
    fn the_welcome_lists_the_repo_row_until_a_repo_is_watched() {
        let s = Sandbox::new(PRW);
        let server = Server::start(&s, &[]);
        assert!(rows(&server).contains(&"repo".to_string()), "no repo yet");

        s.config(r#"{"repos": [{"repo": "acme/api"}]}"#);
        assert!(
            !rows(&server).contains(&"repo".to_string()),
            "a repo is watched"
        );
    }

    #[test]
    fn the_welcome_lists_the_jira_row_while_a_site_has_no_login() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"repos": [{"repo": "acme/api"}], "jira_site": "https://acme.example"}"#);
        let server = Server::start(&s, &[]);
        assert!(
            rows(&server).contains(&"jira".to_string()),
            "no login saved"
        );

        s.jira_login();
        assert!(
            !rows(&server).contains(&"jira".to_string()),
            "a login is saved"
        );
    }

    /// The tab reads again every 10 s: it asks git, gh and the sign-in only, and starts no `docker`.
    #[test]
    fn the_welcome_asks_only_the_three_checks_it_uses() {
        let s = Sandbox::new(PRW);
        s.install("fake-docker", "docker");
        let calls = s.root().join("docker-calls.log");
        let server = Server::start(&s, &[("FAKE_DOCKER_LOG", calls.to_str().unwrap())]);
        rows(&server);
        assert!(
            !calls.exists(),
            "docker was started: {:?}",
            std::fs::read_to_string(&calls)
        );
    }

    #[test]
    fn the_welcome_has_no_jira_row_while_jira_is_not_in_use() {
        let s = Sandbox::new(PRW);
        s.config(r#"{"repos": [{"repo": "acme/api"}]}"#);
        let server = Server::start(&s, &[]);
        assert!(
            !rows(&server).contains(&"jira".to_string()),
            "no site is set"
        );
    }
}
