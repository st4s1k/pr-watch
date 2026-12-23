pub(crate) mod errors_health {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use std::io::{BufRead, BufReader, Read};
    use std::path::PathBuf;
    use std::process::Stdio;
    use std::sync::mpsc;
    use std::time::Duration;

    use common::ghworld::{answer, node, open_list, user, world_for};
    use common::server::Server;
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::{Run, Sandbox};

    const T1: &str = "2026-11-02T10:00:00Z";
    const T1_LATER: &str = "2026-11-02T10:01:00Z";
    const T2: &str = "2026-11-02T11:30:00Z";
    const TOKEN: &str = "ghp_abcdefghijklmnopqrstuvwx";
    const QUIET: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0}"#;

    fn lines(path: PathBuf) -> Vec<String> {
        std::fs::read_to_string(path)
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect()
    }

    fn notified(s: &Sandbox) -> Vec<Value> {
        lines(s.home().join("notified.log"))
            .iter()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn opened(s: &Sandbox) -> Vec<Value> {
        lines(s.home().join("opened.log"))
            .iter()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect()
    }

    fn prw(s: &Sandbox, now: &str, session: &str, words: &[&str]) -> Run {
        let (notify, open) = (s.home().join("notified.log"), s.home().join("opened.log"));
        let mut env = vec![
            ("PRW_NOW", now),
            ("PRW_NOTIFY_LOG", notify.to_str().unwrap()),
            ("PRW_OPEN_LOG", open.to_str().unwrap()),
        ];
        if !session.is_empty() {
            env.push(("PR_WATCH_BACKGROUND", session));
        }
        s.prw_with(&env, "", words)
    }

    fn serve(s: &Sandbox, extra: &[(&str, &str)]) -> Server {
        let (notify, open) = (s.home().join("notified.log"), s.home().join("opened.log"));
        let mut env = vec![
            ("PRW_NOW", T1),
            ("PRW_NOTIFY_LOG", notify.to_str().unwrap()),
            ("PRW_OPEN_LOG", open.to_str().unwrap()),
        ];
        env.extend_from_slice(extra);
        Server::start(s, &env)
    }

    fn get(server: &Server, path: &str) -> Value {
        server.api("GET", path, &json!({})).json()
    }

    fn quiet_world(slow_ms: u64) -> String {
        let mut list = open_list("acme/orders", &[167]);
        list["sleep_ms"] = json!(slow_ms);
        let pr = node(167, "me", "ORD-5 Add the thing", &json!({}));
        json!({"answers": [
            list,
            answer(&["api", "graphql"], &["name=orders"], &world_for(&[(167, pr)]).to_string()),
            user("me"),
        ]})
        .to_string()
    }

    pub(crate) fn health_world(login: (i32, &str), repo: (i32, &str)) -> String {
        let user = if login.0 == 0 {
            json!({"call": "GET user", "body": {"login": login.1.trim()}})
        } else {
            json!({"call": "GET user", "status": 401, "body": {"message": login.1}})
        };
        let order_repo = if repo.0 == 0 {
            json!({"call": "GET repos/acme/orders", "body": {"full_name": "acme/orders"}})
        } else if repo.1.contains("error connecting") {
            json!({"call": "GET repos/acme/orders", "drop": true})
        } else {
            json!({"call": "GET repos/acme/orders", "status": 404, "body": {"message": repo.1}})
        };
        json!({"answers": [user, order_repo]}).to_string()
    }

    #[test]
    fn errors_health_activity_and_logs_report_what_prw_did() {
        reports_are_kept_as_quiet_warnings_and_come_back();
        a_stopped_check_is_said_in_errors();
        health_is_green_and_names_what_fails();
        health_says_a_database_it_cannot_read();
        health_answers_at_once_from_the_last_result();
        a_new_run_says_which_checks_moved();
        the_health_tab_gets_its_checks_and_claude_login();
        activity_lists_the_old_kinds_and_not_the_checks_own_line();
        logs_open_and_the_bundle_holds_no_token();
        the_stream_prints_a_move_made_by_another_process();
    }

    fn reports_are_kept_as_quiet_warnings_and_come_back() {
        let s = Sandbox::new(PRW);
        s.config(QUIET);
        let server = serve(&s, &[]);
        let said = "The push of orders #167 failed: no write access (HTTP 403)";
        let detail = format!("the token {TOKEN} was refused");

        let first = prw(
            &s,
            T1,
            session_id(Kind::Fix, "", "orders", "167"),
            &[
                "report", said, "--pr", "orders", "167", "--detail", &detail, "--json",
            ],
        );
        assert_eq!(first.code, 0, "{}", first.err);
        assert_eq!(first.json()["version"], 1);
        assert_eq!(first.json()["error"]["new"], true);

        let listed = get(&server, "/api/errors");
        let errors = listed["errors"].as_array().unwrap();
        assert_eq!(errors.len(), 1, "{listed}");
        let record = &errors[0];
        assert_eq!(record["message"], said);
        assert_eq!(
            record["reporter"],
            format!("session {}", session_id(Kind::Fix, "", "orders", "167"))
        );
        assert_eq!(
            (record["repo"].as_str(), record["pr"].as_u64()),
            (Some("orders"), Some(167))
        );
        assert_eq!(record["severity"], "warning");
        assert!(record["detail"].as_str().unwrap().contains("<secret>"));
        assert!(!listed.to_string().contains(TOKEN), "{listed}");
        assert_eq!(listed["summary"], json!({"open": 1, "worst": "warning"}));
        assert_eq!(notified(&s).len(), 0, "a report is no notification");

        let again = prw(
            &s,
            T1_LATER,
            session_id(Kind::Fix, "", "orders", "167"),
            &[
                "report",
                "The push of orders #168 failed: no write access (HTTP 403)",
                "--pr",
                "orders",
                "168",
            ],
        );
        assert_eq!(again.code, 0, "{}", again.err);
        let listed = get(&server, "/api/errors");
        assert_eq!(listed["errors"].as_array().unwrap().len(), 1);
        assert_eq!(listed["errors"][0]["count"], 2);
        assert_eq!(notified(&s).len(), 0, "nor is its repeat");

        let id = listed["errors"][0]["id"].as_str().unwrap().to_string();
        let acked = prw_backend::reports::Reports::acknowledge_typed(
            &server.runtime,
            &prw_answers::errors::Acknowledge::These(vec![id]),
        )
        .unwrap();
        assert_eq!(
            acked.answer.summary,
            prw_answers::errors::Summary {
                open: 0,
                worst: None
            },
            "{acked:?}"
        );
        assert!(acked.answer.errors[0].acknowledged);
        let open = s.prw(&["errors", "--json"]).json();
        assert_eq!(open["version"], 2);
        assert_eq!(open["errors"].as_array().unwrap().len(), 0);
        assert_eq!(
            s.prw(&["errors", "--all", "--json"]).json()["errors"]
                .as_array()
                .unwrap()
                .len(),
            1
        );

        let back = prw(
            &s,
            T2,
            session_id(Kind::Fix, "", "orders", "167"),
            &[
                "report",
                "The push of orders #169 failed: no write access (HTTP 403)",
                "--pr",
                "orders",
                "169",
            ],
        );
        assert_eq!(back.code, 0, "{}", back.err);
        let listed = get(&server, "/api/errors");
        assert_eq!(listed["errors"][0]["back"], true, "{listed}");
        assert_eq!(listed["errors"][0]["acknowledged"], false);
        assert_eq!(listed["summary"]["open"], 1);
        assert_eq!(notified(&s).len(), 0, "nor when it comes back");

        let id = listed["errors"][0]["id"].as_str().unwrap();
        assert_eq!(s.prw(&["errors-ack", id]).code, 0);
        assert_eq!(s.prw(&["errors", "--json"]).json()["summary"]["open"], 0);

        let history = get(&server, "/api/logs?name=errors");
        assert_eq!(history["lines"].as_array().unwrap().len(), 3, "{history}");
        assert_eq!(history["lines"][0]["message"], said);
        server.stop();
    }

    fn a_stopped_check_is_said_in_errors() {
        let s = Sandbox::new(PRW);
        s.config(QUIET);
        s.world(&quiet_world(3000));
        let server = serve(&s, &[("PRW_CHECK_LIMIT_SECS", "1")]);
        let run = server
            .press_button_async(prw_action::action::Button::Loop(
                prw_action::action::LoopButton::Run,
            ))
            .json();
        assert_eq!(run["ok"], false, "{run}");
        let errors = get(&server, "/api/errors");
        let record = &errors["errors"][0];
        assert_eq!(record["source"], "watcher", "{errors}");
        assert!(
            record["message"]
                .as_str()
                .unwrap()
                .contains("stopped after 1 s"),
            "{record}"
        );
        server.stop();
    }

    fn health_is_green_and_names_what_fails() {
        let s = Sandbox::new(PRW);
        s.config(QUIET);
        s.world(&health_world((0, "me\n"), (0, "acme/orders\n")));
        let server = serve(&s, &[]);
        let green = s.prw(&["health", "--json"]);
        assert_eq!(green.code, 0, "{}{}", green.out, green.err);
        let found = green.json();
        assert_eq!(
            (found["version"].clone(), found["green"].clone()),
            (json!(1), json!(true))
        );
        assert_eq!(found["problems"], json!([]));
        assert_eq!(s.prw(&["health"]).out, "PR Watch: green\n");
        assert_eq!(get(&server, "/api/health")["green"], true);

        s.world(&health_world(
            (1, "HTTP 401: Bad credentials"),
            (0, "acme/orders\n"),
        ));
        let red = s.prw(&["health", "--json"]);
        assert_eq!(red.code, 1, "{}", red.out);
        let found = red.json();
        assert_eq!(found["green"], false);
        let text = found["problems"][0]["text"].as_str().unwrap();
        assert!(
            text.contains("github.com") && text.contains("Not signed in"),
            "{text}"
        );
        assert_eq!(get(&server, "/api/health?fresh=1")["green"], false);

        s.world(&health_world((0, "me\n"), (1, "HTTP 404: Not Found")));
        let text = s.prw(&["health"]).out;
        assert!(text.contains("acme/orders"), "{text}");

        s.config("{");
        let broken = s.prw(&["health", "--json"]).json();
        assert_eq!(broken["problems"].as_array().unwrap().len(), 1, "{broken}");
        assert!(broken["problems"][0]["text"]
            .as_str()
            .unwrap()
            .contains("config.json"));
        server.stop();
    }

    fn health_says_a_database_it_cannot_read() {
        let s = Sandbox::without_db(PRW);
        s.config(QUIET);
        s.world(&health_world((0, "me\n"), (0, "acme/orders\n")));
        std::fs::create_dir_all(s.state().join("pr-watch.db")).unwrap();
        let red = s.prw(&["health"]);
        assert_eq!(red.code, 1, "{}{}", red.out, red.err);
        let line = red
            .out
            .lines()
            .find(|line| line.starts_with("The database could not be read: "));
        assert!(
            line.is_some_and(|line| line.ends_with(" · app · database")),
            "{}",
            red.out
        );
        assert!(!red.out.contains("PR Watch: green"), "{}", red.out);
    }

    fn health_answers_at_once_from_the_last_result() {
        let s = Sandbox::new(PRW);
        s.config(QUIET);
        s.world(&health_world((0, "me\n"), (0, "acme/orders\n")));
        let server = serve(&s, &[]);
        let first = get(&server, "/api/health");
        assert_eq!(first["green"], true, "{first}");

        let mut slow: Value =
            serde_json::from_str(&health_world((0, "me\n"), (0, "acme/orders\n"))).unwrap();
        slow["answers"][0]["sleep_ms"] = json!(4000);
        s.world(&slow.to_string());
        let plain = get(&server, "/api/health");
        assert_eq!(plain["at"], first["at"], "{plain}");
        server.stop();
    }

    fn a_new_run_says_which_checks_moved() {
        let s = Sandbox::new(PRW);
        s.config(QUIET);
        s.world(&health_world((0, "me\n"), (0, "acme/orders\n")));
        let server = serve(&s, &[]);
        let first = get(&server, "/api/health?fresh=1");
        assert!(
            first.get("changed").is_none(),
            "the first run has nothing to compare with: {first}"
        );

        s.world(&health_world(
            (1, "HTTP 401: Bad credentials"),
            (0, "acme/orders\n"),
        ));
        let second = get(&server, "/api/health?fresh=1");
        let moved: Vec<&str> = second["changed"]
            .as_array()
            .unwrap_or_else(|| panic!("a new run names what moved: {second}"))
            .iter()
            .map(|check| check["name"].as_str().unwrap())
            .collect();
        assert_eq!(
            moved,
            ["GitHub login on github.com", "Repo orders"],
            "the login turned red, the repo line went with it: {second}"
        );
        assert_eq!(second["changed"][0]["id"], "login:github.com");

        let plain = get(&server, "/api/health");
        assert!(plain.get("changed").is_none(), "{plain}");
        assert_eq!(plain["at"], second["at"], "the last result, as it was");
        let same = get(&server, "/api/health?fresh=1");
        assert_eq!(same["changed"], json!([]), "{same}");
        server.stop();
    }

    fn the_health_tab_gets_its_checks_and_claude_login() {
        let s = Sandbox::new(PRW);
        s.config(QUIET);
        s.world(&health_world((0, "me\n"), (0, "acme/orders\n")));
        let green = s.prw(&["health", "--json"]).json();
        let checks = green["checks"].as_array().unwrap();
        assert!(checks.len() >= 5, "{green}");
        for check in checks {
            assert_eq!(check["level"], "green", "{check}");
            for key in ["id", "name", "text", "fix"] {
                assert!(check[key].is_string(), "{key} in {check}");
            }
        }
        assert!(checks.iter().any(|c| c["id"] == "background"), "{green}");

        let (code, found) = {
            let run = s.prw_with(
                &[("FAKE_CLAUDE_LOGGED_OUT", "1")],
                "",
                &["health", "--json"],
            );
            (run.code, run.json())
        };
        assert_eq!(code, 1, "{found}");
        let red: Vec<&Value> = found["checks"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|c| c["level"] == "red")
            .collect();
        assert_eq!(red.len(), 1, "{found}");
        assert_eq!(red[0]["id"], "background");
        assert!(red[0]["text"].as_str().unwrap().contains("not logged in"));
        assert_ne!(red[0]["fix"].as_str().unwrap(), "");

        s.config(r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0, "auto_review": {"on": false}}"#);
        let off = s.prw_with(
            &[("FAKE_CLAUDE_LOGGED_OUT", "1")],
            "",
            &["health", "--json"],
        );
        assert_eq!(off.code, 0, "{}", off.out);
    }

    fn activity_lists_the_old_kinds_and_not_the_checks_own_line() {
        let s = Sandbox::new(PRW);
        s.config(QUIET);
        s.world(&quiet_world(0));
        let server = serve(&s, &[]);
        assert_eq!(
            server
                .press_button_async(prw_action::action::Button::Loop(
                    prw_action::action::LoopButton::Run,
                ))
                .json()["ok"],
            true
        );
        for (log, line) in [
        ("actions", "2026-11-02T10:05:00Z orders PR 167: background review finished; tmux review-orders-167 · https://github.com/acme/orders/pull/167#pullrequestreview-9\n"),
        ("settings", "2026-11-02T10:06:00Z config changed: check every 5 min (page)\n"),
    ] {
        let path = s.state().join(format!("logs/{log}.log"));
        let mut text = std::fs::read_to_string(&path).unwrap_or_default();
        text.push_str(line);
        std::fs::write(&path, text).unwrap();
    }

        let sheet = get(&server, "/api/activity");
        assert_eq!(
            sheet["kinds"],
            json!({"guard": 0, "review": 1, "update": 0, "config": 1, "press": 0, "learned": 0})
        );
        assert_eq!(
            sheet["total"], 2,
            "the check's own line is no item: {sheet}"
        );
        let review = sheet["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|i| i["kind"] == "review")
            .unwrap();
        assert_eq!(
            (review["repo"].as_str(), review["number"].as_u64()),
            (Some("orders"), Some(167))
        );
        assert_eq!(review["text"], "orders #167 review finished");
        assert_eq!(
            review["url"],
            "https://github.com/acme/orders/pull/167#pullrequestreview-9"
        );
        assert_eq!(sheet["repos"], json!(["orders"]));
        let only = get(&server, "/api/activity?kind=review&repo=orders");
        assert_eq!(only["items"].as_array().unwrap().len(), 1);
        server.stop();
    }

    fn logs_open_and_the_bundle_holds_no_token() {
        let s = Sandbox::new(PRW);
        s.config(&format!(
            r#"{{"me": "me", "check_interval": 0, "token": "{TOKEN}", "repos": []}}"#
        ));
        std::fs::create_dir_all(s.state().join("logs")).unwrap();
        std::fs::write(
        s.state().join("logs/events.log"),
        format!("2026-11-02T10:00:00Z orders #167: comment from dana\n2026-11-02T10:00:01Z a line with {TOKEN}\n"),
    )
    .unwrap();
        let server = serve(&s, &[]);

        let first = get(&server, "/api/logs?name=events");
        assert_eq!(first["lines"][0]["n"], 0);
        assert_eq!(first["lines"][0]["number"], 167);
        assert_eq!(first["lines"][0]["kind"], "comment");
        assert_eq!(first["lines"][0]["text"], "comment from dana");
        let end = first["end"].as_u64().unwrap();
        let none = get(&server, &format!("/api/logs?name=events&after={end}"));
        assert_eq!(none["lines"], json!([]));
        let mut more = std::fs::read_to_string(s.state().join("logs/events.log")).unwrap();
        more.push_str("2026-11-02T10:00:02Z orders #167: approved\n");
        std::fs::write(s.state().join("logs/events.log"), more).unwrap();
        let next = get(&server, &format!("/api/logs?name=events&after={end}"));
        assert_eq!(next["lines"].as_array().unwrap().len(), 1, "{next}");
        assert_eq!(next["lines"][0]["kind"], "approval");

        let run = prw(&s, T1, "", &["logs", "open", "actions"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(
            opened(&s)[0]["path"],
            s.state().join("logs").join("actions.log").to_str().unwrap()
        );
        assert_eq!(opened(&s)[0]["what"], "open");
        let revealed = server
            .press_reveal(prw_answers::errors::Reveal::Log(
                prw_answers::logs::LogName::Events,
            ))
            .json();
        assert_eq!(revealed["ok"], true, "{revealed}");
        assert_eq!(opened(&s)[1]["what"], "reveal");
        assert!(opened(&s)[1]["path"]
            .as_str()
            .unwrap()
            .ends_with("events.log"));

        let made = server
            .press_reveal(prw_answers::errors::Reveal::SupportBundle)
            .json();
        assert_eq!(made["ok"], true, "{made}");
        let found: Vec<PathBuf> = std::fs::read_dir(s.state().join("support"))
            .unwrap()
            .map(|e| e.unwrap().path())
            .collect();
        assert_eq!(found.len(), 1, "{found:?}");
        let mut zip = zip::ZipArchive::new(std::fs::File::open(&found[0]).unwrap()).unwrap();
        let names: Vec<String> = zip
            .file_names()
            .filter_map(|name| name.ok().map(|n| n.to_string()))
            .collect();
        for wanted in ["config.json", "logs/events.log", "errors.json"] {
            assert!(
                names.iter().any(|name| name == wanted),
                "{wanted} in {names:?}"
            );
        }
        for name in names {
            let mut text = String::new();
            zip.by_name(&name)
                .unwrap()
                .read_to_string(&mut text)
                .unwrap();
            assert!(!text.contains(TOKEN), "{name} holds the token");
        }
        server.stop();
    }

    fn the_stream_prints_a_move_made_by_another_process() {
        let s = Sandbox::new(PRW);
        s.config(QUIET);
        let mut command = s.command(std::path::Path::new(PRW));
        let mut child = command
            .args(["events", "--follow"])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("prw events --follow runs");
        let out = child.stdout.take().unwrap();
        let (sender, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                let _ = sender.send(line);
            }
        });
        let next = || -> Value {
            let line = lines
                .recv_timeout(Duration::from_secs(10))
                .expect("a line of the stream");
            serde_json::from_str(&line).unwrap_or_else(|why| panic!("not JSON ({why}): {line}"))
        };
        let ready = next();
        assert_eq!(
            (ready["version"].clone(), ready["kind"].clone()),
            (json!(1), json!("follow"))
        );

        let moved = s.prw(&[
            "state",
            "move",
            "pr",
            "orders#167",
            "seen_open",
            "--by",
            "check",
        ]);
        assert_eq!(moved.code, 0, "{}", moved.err);
        let line = next();
        assert_eq!(
            (line["kind"].as_str(), line["version"].as_u64()),
            (Some("move"), Some(1))
        );
        assert_eq!(
            (line["key"].as_str(), line["event"].as_str()),
            (Some("orders#167"), Some("seen_open"))
        );
        assert_eq!(s.prw(&["report", "something broke"]).code, 0);
        let line = next();
        assert_eq!(line["kind"], "error", "{line}");
        assert_eq!(line["message"], "something broke");
        child.kill().unwrap();
        child.wait().unwrap();
    }
}

mod errors_release {
    use crate::common::PRW;
    use testkit::Sandbox;

    const QUIET: &str = r#"{"me": "me", "repos": [], "check_interval": 0}"#;

    fn report(s: &Sandbox, release: &str) {
        let notified = s.home().join("notified.log");
        let run = s.prw_with(
            &[
                ("PRW_VERSION", release),
                ("PRW_NOW", "2026-11-02T10:00:00Z"),
                ("PRW_NOTIFY_LOG", notified.to_str().unwrap()),
            ],
            "",
            &["report", "The push of orders #167 failed"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
    }

    #[test]
    fn an_error_record_shows_its_release_and_a_repeat_updates_it() {
        let s = Sandbox::new(PRW);
        s.config(QUIET);
        report(&s, "v1.286.0");
        let listed = s.prw(&["errors", "--json"]).json();
        assert_eq!(listed["version"], 2, "{listed}");
        assert_eq!(listed["errors"][0]["version"], "v1.286.0", "{listed}");

        report(&s, "v1.287.0");
        let listed = s.prw(&["errors", "--json"]).json();
        assert_eq!(listed["errors"].as_array().unwrap().len(), 1, "{listed}");
        assert_eq!(listed["errors"][0]["count"], 2);
        assert_eq!(listed["errors"][0]["version"], "v1.287.0", "{listed}");
    }
}

mod errors_error_words {
    #[test]
    fn the_errors_and_activity_errors_keep_their_words() {
        use prw_activity::Error;
        use std::path::PathBuf;
        let rows = prw_errors::Error::from(prw_store::store::SqlError::QueryReturnedNoRows);
        assert_eq!(rows.to_string(), "pr-watch.db: Query returned no rows");
        let said = |error: Error| error.to_string();
        assert_eq!(
            said(Error::File {
                path: PathBuf::from("/a/b"),
                why: std::io::Error::other("gone")
            }),
            "/a/b: gone"
        );
        assert_eq!(
            said(Error::NotBundled(std::io::Error::other("gone"))),
            "the support bundle was not made: gone"
        );
        let zipped = zip::result::ZipError::FileNotFound;
        let text = zipped.to_string();
        assert_eq!(
            said(Error::from(zipped)),
            format!("the support bundle was not made: {text}")
        );
        assert_eq!(
            said(Error::from(rows)),
            "pr-watch.db: Query returned no rows"
        );
    }
}

mod bundlemask {
    use std::collections::BTreeMap;
    use std::fs::{self, File};
    use std::io::Read;
    use std::path::Path;

    use prw_activity::bundle::Bundle;
    use prw_answers::instructions::{InstructionAdd, InstructionEdit};
    use prw_core::config::Settings;
    use prw_core::login::Wrong;
    use prw_pr::error::Error as ReadError;
    use prw_sessions::Instructions;
    use prw_store::store;
    use prw_types::statedir::StateDir;
    use prw_types::{GitLogin, RepoName};
    use serde_json::json;

    fn scratch(name: &str) -> StateDir {
        let dir = std::env::temp_dir().join(format!("prw-ts-mask-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("logs")).unwrap();
        StateDir::new(dir)
    }

    fn read_zip(path: &Path) -> BTreeMap<String, String> {
        let mut zip = zip::ZipArchive::new(File::open(path).unwrap()).unwrap();
        let mut out = BTreeMap::new();
        for i in 0..zip.len() {
            let mut entry = zip.by_index(i).unwrap();
            let name = entry.name().unwrap().to_string();
            let mut text = String::new();
            entry.read_to_string(&mut text).unwrap();
            out.insert(name, text);
        }
        out
    }

    #[test]
    fn real_writers_hide_plain_word_repo_in_support_bundle() {
        let state = scratch("writers");
        let cfg = json!({
            "repos": [{"repo": "acme/orders", "name": "orders", "me": "alice"}],
            "reference_repos": ["~/work/contracts"]
        });
        fs::write(state.config(), serde_json::to_string_pretty(&cfg).unwrap()).unwrap();

        let name: RepoName = serde_json::from_value(json!("orders")).unwrap();
        let repo = Settings::of(&state).repo(&name).unwrap();
        let actions = [
            ReadError::failed("orders".into(), "HTTP 502").to_string(),
            ReadError::TimedOut {
                repo: "orders".into(),
                limit: "60 s".into(),
            }
            .to_string(),
            Wrong::Other(GitLogin::someone()).line(&repo),
            Wrong::Unknown("HTTP 502".into()).line(&repo),
        ];
        fs::write(state.log("actions"), actions.join("\n") + "\n").unwrap();

        let instructions = Instructions { state_dir: &state };
        instructions
            .add_typed(&InstructionAdd {
                place: "orders".into(),
                kind: "text".into(),
                value: "keep it short".into(),
                step: None,
                mode: None,
            })
            .unwrap();
        instructions
            .edit_typed(&InstructionEdit {
                id: 1,
                place: "orders".into(),
                value: "keep it shorter".into(),
            })
            .unwrap();
        instructions.remove_typed(1).unwrap();

        let raw_settings = fs::read_to_string(state.log("settings")).unwrap();
        assert!(raw_settings.contains("(orders) added"), "{raw_settings}");
        assert!(raw_settings.contains("(orders) edited"), "{raw_settings}");
        assert!(raw_settings.contains("(orders) removed"), "{raw_settings}");

        let conn = store::open(&state.db()).unwrap();
        let zip_path = Bundle {
            state_dir: &state,
            conn: &conn,
        }
        .make(1_800_000_000)
        .unwrap();
        let entries = read_zip(&zip_path);
        for file in ["logs/actions.log", "logs/settings.log"] {
            let body = &entries[file];
            assert!(
                !body.contains("orders"),
                "{file} leaked plain-word repo:\n{body}"
            );
        }
    }
}
