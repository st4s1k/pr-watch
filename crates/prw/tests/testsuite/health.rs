mod health_flow {
    //! The flow rules `missed` and `truth` of Health, end to end with the clock set by `PRW_NOW`: a kept move that
    //! expects a later one which does not come in its time (a merged PR whose ticket's step does not finish), and a kept
    //! state GitHub or Jira contradicts. (`late` is in `sessions.rs`'s block `sessions_end_and_flow`.)
    use crate::common;

    use common::jiraworld::issue;
    use common::ticketworld::{check, jira_of, sub, world, T0};
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#;

    fn health(s: &Sandbox, now: &str) -> Value {
        s.prw_with(&[("PRW_NOW", now)], "", &["health", "--json"])
            .json()
    }

    /// The problem of `rule` Health lists, if any.
    fn found(s: &Sandbox, now: &str, rule: &str) -> Option<String> {
        health(s, now)["problems"]
            .as_array()
            .unwrap()
            .iter()
            .find(|one| one["rule"] == rule)
            .map(|one| one["line"].as_str().unwrap().into())
    }

    fn pictures(s: &Sandbox, now: &str, list: &[Value]) {
        let body = json!({"pictures": list}).to_string();
        let run = s.prw_with(&[("PRW_NOW", now)], &body, &["state", "pictures", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn open(number: u32, ticket: &str) -> Value {
        json!({"key": format!("orders#{number}"), "mine": true, "head": "h1", "base": "main", "reviews": [],
        "ticket": ticket})
    }

    fn merged(number: u32, ticket: &str) -> Value {
        json!({"key": format!("orders#{number}"), "mine": true, "head": "h1", "base": "main", "reviews": [],
        "ticket": ticket, "merged": true})
    }

    fn step(s: &Sandbox, now: &str, key: &str, events: &[&str]) {
        for event in events {
            let by = if *event == "build_it" {
                "you"
            } else {
                "session:t"
            };
            let run = s.prw_with(
                &[("PRW_NOW", now)],
                "",
                &["state", "move", "step", key, event, "--by", by],
            );
            assert_eq!(run.code, 0, "{event}: {}{}", run.out, run.err);
        }
    }

    /// A ticket's step in PR open: read, plan, written, build, test, the PR.
    const TO_PR: [&str; 6] = ["read", "plan", "written", "build_it", "test", "pr_opened"];

    #[test]
    fn a_merged_pr_whose_ticket_step_does_not_finish_in_10_minutes_is_a_missed_move() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        step(&s, T0, "PRJ-5", &TO_PR);
        pictures(&s, T0, &[open(182, "PRJ-5")]);
        pictures(&s, T0, &[merged(182, "PRJ-5")]);

        // within the 10 minutes nothing is missed
        assert_eq!(found(&s, "2026-11-02T09:10:00Z", "missed"), None);
        let line = found(&s, "2026-11-02T09:11:00Z", "missed").expect("missed");
        assert_eq!(
            line,
            "PRJ-5 pr Merged since 09:00 UTC: no step Finishing after 10 min · app · missed"
        );

        // the step finishes (late): the move came, and nothing is missed any more
        step(&s, "2026-11-02T09:12:00Z", "PRJ-5", &["merged"]);
        assert_eq!(found(&s, "2026-11-02T09:30:00Z", "missed"), None);
        // after a day it is no longer looked at
        assert_eq!(found(&s, "2026-11-03T10:00:00Z", "missed"), None);
    }

    #[test]
    fn a_merged_pr_of_a_ticket_taken_by_someone_else_raises_no_missed_move() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        step(&s, T0, "PRJ-8", &TO_PR);
        pictures(&s, T0, &[open(187, "PRJ-8")]);
        // the ticket is claimed (Not yours): its table has no way into Finishing from there
        let run = s.prw_with(
            &[("PRW_NOW", T0)],
            "",
            &["state", "move", "step", "PRJ-8", "claimed", "--by", "you"],
        );
        assert_eq!(run.code, 0, "{}{}", run.out, run.err);
        pictures(&s, T0, &[merged(187, "PRJ-8")]);
        assert_eq!(found(&s, "2026-11-02T09:30:00Z", "missed"), None);
    }

    #[test]
    fn a_merged_pr_expects_no_step_while_its_ticket_has_another_pr_open_or_has_no_step() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        // PRJ-6 has a second PR still open; PRJ-7 has no step at all; a PR with no ticket has none to finish
        step(&s, T0, "PRJ-6", &TO_PR);
        pictures(
            &s,
            T0,
            &[
                open(183, "PRJ-6"),
                open(184, "PRJ-6"),
                open(185, "PRJ-7"),
                open(186, ""),
            ],
        );
        pictures(
            &s,
            T0,
            &[
                merged(183, "PRJ-6"),
                open(184, "PRJ-6"),
                merged(185, "PRJ-7"),
                merged(186, ""),
            ],
        );
        assert_eq!(found(&s, "2026-11-02T09:30:00Z", "missed"), None);
    }

    #[test]
    fn a_pr_state_github_contradicts_is_a_truth_problem_once_it_is_over_10_minutes_old() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        // kept Merged, while GitHub still says open
        pictures(&s, T0, &[open(190, "")]);
        let moved = s.prw_with(
            &[("PRW_NOW", T0)],
            "",
            &[
                "state",
                "move",
                "pr",
                "orders#190",
                "merged",
                "--by",
                "check",
            ],
        );
        assert_eq!(moved.code, 0, "{}{}", moved.out, moved.err);
        // a kept state under 10 minutes old is left for the next look
        pictures(&s, "2026-11-02T09:05:00Z", &[open(190, "")]);
        assert_eq!(found(&s, "2026-11-02T09:08:00Z", "truth"), None);
        // GitHub's word is 10 minutes old or less, the state is older
        pictures(&s, "2026-11-02T09:20:00Z", &[open(190, "")]);
        let line = found(&s, "2026-11-02T09:22:00Z", "truth").expect("truth");
        assert_eq!(
            line,
            "orders#190: the app says Merged since 09:00 UTC: GitHub says open · app · truth"
        );
        // GitHub's word is old: no facts, no problem
        assert_eq!(found(&s, "2026-11-02T09:40:00Z", "truth"), None);
        // a state that holds what GitHub says is no problem
        pictures(&s, "2026-11-02T09:45:00Z", &[merged(190, "")]);
        assert_eq!(found(&s, "2026-11-02T09:46:00Z", "truth"), None);
    }

    #[test]
    fn a_ticket_step_jira_contradicts_is_a_truth_problem() {
        let tickets = [
            issue(
                "PRJ-1",
                "The story",
                "Story",
                ("In Progress", "indeterminate"),
                Some("active"),
            ),
            sub("PRJ-2", ("To Do", "new"), "PRJ-1"),
        ];
        let jira = jira_of(&tickets);
        let w = world(&jira);
        // the app keeps PRJ-2 in Finishing; Jira has it in To Do
        step(
            &w.s,
            T0,
            "PRJ-2",
            &[
                "read",
                "plan",
                "written",
                "build_it",
                "test",
                "pr_opened",
                "merged",
            ],
        );
        // a session of PR Watch's is on it: with none the check ends the step as Over (`finish_late` in tickets/ticket.rs)
        let folder = w.folder("plan").display().to_string();
        w.start("p", "plan", &["--ticket", "PRJ-2", "--folder", &folder]);
        check(&w, "2026-11-02T09:20:00Z");
        let line = found(&w.s, "2026-11-02T09:22:00Z", "truth").expect("truth");
        assert_eq!(
            line,
            "PRJ-2: the app says Finishing since 09:00 UTC: Jira says To Do · app · truth"
        );
    }

    /// A kept `Merged` on a PR GitHub still says is open: the truth problem, when it is looked at from `now`.
    fn merged_while_open(s: &Sandbox, kept_at: &str, github_at: &str, now: &str) -> Option<String> {
        pictures(s, kept_at, &[open(190, "")]);
        let moved = s.prw_with(
            &[("PRW_NOW", kept_at)],
            "",
            &[
                "state",
                "move",
                "pr",
                "orders#190",
                "merged",
                "--by",
                "check",
            ],
        );
        assert_eq!(moved.code, 0, "{}{}", moved.out, moved.err);
        pictures(s, github_at, &[open(190, "")]);
        found(s, now, "truth")
    }

    #[test]
    fn a_truth_line_of_another_day_says_its_date_and_one_of_today_only_the_time() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let today = merged_while_open(&s, T0, "2026-11-02T09:20:00Z", "2026-11-02T09:22:00Z");
        assert_eq!(
            today.as_deref(),
            Some("orders#190: the app says Merged since 09:00 UTC: GitHub says open · app · truth")
        );
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        let before = merged_while_open(&s, T0, "2026-11-03T09:20:00Z", "2026-11-03T09:22:00Z");
        assert_eq!(
        before.as_deref(),
        Some("orders#190: the app says Merged since 2026-11-02 09:00 UTC: GitHub says open · app · truth")
    );
    }

    fn failing(number: u32, mine: bool) -> Value {
        json!({"key": format!("orders#{number}"), "mine": mine, "head": "h1", "base": "main", "reviews": [],
        "checks": {"failing": 1, "total": 1}})
    }

    #[test]
    fn a_teammates_pr_with_a_failing_check_waits_for_github_with_no_truth_line() {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        pictures(&s, T0, &[failing(191, false)]);
        pictures(&s, "2026-11-02T09:20:00Z", &[failing(191, false)]);
        // the teammate's PR waits for GitHub (the author's turn), whatever its checks say
        assert_eq!(found(&s, "2026-11-02T09:22:00Z", "truth"), None);
        let listed = s.prw_with(&[("PRW_NOW", T0)], "", &["state", "list", "pr", "--json"]);
        let states: Vec<(String, String)> = listed.json()["states"]
            .as_array()
            .unwrap()
            .iter()
            .map(|one| {
                (
                    one["key"].as_str().unwrap().into(),
                    one["state"].as_str().unwrap().into(),
                )
            })
            .collect();
        assert!(
            states.contains(&("orders#191".into(), "waits_for_github".into())),
            "{states:?}"
        );
    }
}

mod health_red_rows {
    //! Two false red rows of Health: the login row after an update (the server kept the folder of the bundle the update
    //! deleted, so `claude auth status` could not run), and its fix, which a login does not give for any failure but
    //! Claude saying it is logged out. Plus the server moving to its own folder at start.
    use crate::common::server::Server;
    use crate::common::PRW;
    use serde_json::Value;
    use std::path::Path;
    use std::process::Stdio;
    use testkit::{Run, Sandbox};

    const CONFIG: &str = r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}], "check_interval": 0}"#;

    /// `prw <args>` from a folder that was deleted under it, as a restarted server sees its old bundle.
    fn from_deleted_folder(s: &Sandbox, env: &[(&str, &str)], args: &[&str]) -> Run {
        let mut command = s.command(Path::new("/bin/sh"));
        command
            .arg("-c")
            .arg(r#"mkdir gone && cd gone && rmdir ../gone && exec "$@""#)
            .arg("sh")
            .arg(PRW)
            .args(args)
            .current_dir(s.root())
            .envs(env.iter().copied())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let output = command.output().expect("runs");
        Run {
            code: output.status.code().unwrap_or(-1),
            out: String::from_utf8_lossy(&output.stdout).into_owned(),
            err: String::from_utf8_lossy(&output.stderr).into_owned(),
        }
    }

    fn setup() -> Sandbox {
        let s = Sandbox::new(PRW);
        s.config(CONFIG);
        s.world(&crate::errors::errors_health::health_world(
            (0, "me\n"),
            (0, "acme/orders\n"),
        ));
        s.install("fake-tty", "claude");
        s
    }

    fn background(health: &Value) -> Option<Value> {
        health["checks"]
            .as_array()?
            .iter()
            .find(|one| one["id"] == "background" && one["level"] == "red")
            .cloned()
    }

    #[test]
    fn the_login_check_runs_in_the_state_folder_so_a_deleted_process_folder_is_no_problem() {
        let s = setup();
        let run = from_deleted_folder(&s, &[], &["health", "--json"]);
        let health: Value = run.json();
        assert_eq!(background(&health), None, "{health} {}", run.err);
    }

    #[test]
    fn a_check_that_fails_with_no_answer_gives_open_logs_and_a_logout_still_gives_the_login() {
        let s = setup();
        // a claude that fails without saying anything of a login
        let broken = s.bin().join("claude");
        s.remove("claude"); // the fake is a link: write a new file, never through it
        std::fs::write(&broken, "#!/bin/sh\necho boom >&2\nexit 1\n").unwrap();
        let mut perms = std::fs::metadata(&broken).unwrap().permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut perms, 0o755);
        std::fs::set_permissions(&broken, perms).unwrap();
        let red = background(&s.prw(&["health", "--json"]).json()).expect("a red row");
        assert_eq!(red["fix"], "Open Logs.", "{red}");

        // Claude says it is logged out: the login fix (a fresh state, the first answer is kept 10 minutes)
        let s = setup();
        let out = s.prw_with(
            &[("FAKE_CLAUDE_LOGGED_OUT", "1")],
            "",
            &["health", "--json"],
        );
        let red = background(&out.json()).expect("a red row");
        assert_eq!(red["fix"], "Run claude auth login in a terminal.", "{red}");
    }

    #[test]
    fn a_server_started_from_a_deleted_folder_moves_to_its_own_folder_at_start() {
        let s = setup();
        let mut command = s.command(Path::new("/bin/sh"));
        command
            .arg("-c")
            .arg(r#"mkdir gone && cd gone && rmdir ../gone && exec "$0" serve"#)
            .arg(PRW)
            .current_dir(s.root())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        let server = Server::spawn(command);
        let pid = server.child.id().to_string();
        let lsof = std::process::Command::new("lsof")
            .args(["-a", "-p", &pid, "-d", "cwd", "-Fn"])
            .output()
            .expect("lsof runs");
        let said = String::from_utf8_lossy(&lsof.stdout).into_owned();
        let own = Path::new(PRW).parent().unwrap().parent().unwrap();
        let want = std::fs::canonicalize(own).unwrap();
        let got = said
            .lines()
            .find_map(|line| line.strip_prefix('n'))
            .unwrap_or_default();
        assert_eq!(
            std::fs::canonicalize(got).ok(),
            Some(want),
            "its folder: {said:?}"
        );
    }

    #[test]
    fn the_login_check_starts_claude_with_telemetry_off() {
        let s = setup();
        s.prw(&["health", "--json"]);
        assert!(crate::common::quiet_starts(&s) >= 1, "the login check ran");
    }
}

mod health_stream {
    //! Health in Rust, part 3, end to end: `prw serve` runs as a program with the fake gh and the fake claude. The stream
    //! sends the `session` slice (a reviewing card's lock moves in place) and the `errors` slice (the toast of a new
    //! error); /api/status carries the toasts (`notices`) and /api/activity the week's line per kind and model (`models`).
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use std::io::{Read, Write};
    use std::net::TcpStream;
    use std::time::{Duration, Instant};

    use common::reviewsworld::{check, github, CONFIG, T1};
    use common::server::Server;
    use common::usageworld::plant_log;
    use common::{tag_env, World};
    use serde_json::{json, Value};

    fn session_name() -> &'static str {
        session_id(Kind::Review, "", "orders", "201")
    }

    fn serve(w: &World) -> Server {
        let (args, log) = (w.log("rev-args"), w.log("rev"));
        let notify = w.log("notified");
        let mut env = tag_env(&args, &log).to_vec();
        env.extend([
            ("PRW_NOW", T1),
            ("PRW_ZONE_OFFSET_MINUTES", "0"),
            ("PRW_NOTIFY_LOG", notify.to_str().unwrap()),
        ]);
        Server::start(&w.s, &env)
    }

    fn get(server: &Server, path: &str) -> Value {
        let said = server.api("GET", path, &json!({}));
        assert_eq!(said.code, 200, "{path}: {}", said.body);
        said.json()
    }

    /// A word `prw` runs at T1, as the review session's Claude when `session` is given.
    fn prw(w: &World, session: &str, words: &[&str]) {
        *w.now.borrow_mut() = T1.into();
        let notify = w.log("notified");
        let mut env = vec![("PRW_NOTIFY_LOG", notify.to_str().unwrap())];
        if !session.is_empty() {
            env.push(("PR_WATCH_BACKGROUND", session));
        }
        let run = w.run(&env, "", words);
        assert_eq!(run.code, 0, "{words:?}: {}", run.err);
    }

    /// The page's stream, open.
    struct Events {
        stream: TcpStream,
        seen: String,
    }

    impl Events {
        fn open(server: &Server) -> Events {
            let mut stream = TcpStream::connect(format!("127.0.0.1:{}", server.port)).unwrap();
            let ask = format!(
                "GET /api/stream?t={} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n\r\n",
                server.token, server.port
            );
            stream.write_all(ask.as_bytes()).unwrap();
            stream
                .set_read_timeout(Some(Duration::from_millis(200)))
                .unwrap();
            let mut events = Events {
                stream,
                seen: String::new(),
            };
            events.until(|seen| seen.contains(": open"));
            events
        }

        fn until(&mut self, done: impl Fn(&str) -> bool) {
            let ends = Instant::now() + Duration::from_secs(10);
            let mut chunk = [0u8; 4096];
            while !done(&self.seen) {
                assert!(Instant::now() < ends, "not in the stream: {:?}", self.seen);
                if let Ok(n) = self.stream.read(&mut chunk) {
                    self.seen.push_str(&String::from_utf8_lossy(&chunk[..n]));
                }
            }
        }

        /// The first event of `kind` that came, waiting up to 10 s.
        fn of_kind(&mut self, kind: &str) -> Value {
            self.of_kind_where(kind, |_| true)
        }

        /// The first event of `kind` that `fits`, waiting up to 10 s.
        fn of_kind_where(&mut self, kind: &str, fits: impl Fn(&Value) -> bool) -> Value {
            let find = |seen: &str| {
                seen.lines()
                    .filter_map(|line| line.strip_prefix("data: "))
                    .filter_map(|data| serde_json::from_str::<Value>(data).ok())
                    .find(|event| event["kind"] == kind && fits(event))
            };
            self.until(|seen| find(seen).is_some());
            find(&self.seen).unwrap()
        }
    }

    #[test]
    fn the_stream_moves_a_reviewing_lock_and_toasts_a_new_error_and_activity_counts_each_model() {
        let w = World::new(CONFIG);
        github(&w);
        check(&w, T1);
        let server = serve(&w);
        let mut events = Events::open(&server);

        // the pass says its step: the card's lock comes in the stream, for the page to put in place
        prw(
            &w,
            session_name(),
            &["review", "start-pass", "orders", "201"],
        );
        prw(
            &w,
            session_name(),
            &[
                "review",
                "heartbeat",
                "orders",
                "201",
                "--step",
                "2",
                "--detail",
                "reading the ticket",
            ],
        );
        let session = events.of_kind_where("session", |event| {
            event["cards"]["orders#201"]["lock"]["detail"] == "reading the ticket"
        });
        assert_eq!(session["running"], json!(["orders#201"]), "{session}");
        let card = &session["cards"]["orders#201"];
        assert_eq!(card["lock"]["detail"], "reading the ticket", "{session}");
        assert!(card["reason"].is_string(), "{session}");

        // a new error: its toast comes in the stream, and /api/status has it for a page that opens now
        prw(&w, "", &["report", "something broke"]);
        let errors = events.of_kind("errors");
        assert_eq!(errors["errors"], json!({"open": 1, "worst": "error"}));
        let notices = errors["notices"].as_array().unwrap();
        assert_eq!(notices.len(), 1, "{errors}");
        assert_eq!(
            (notices[0]["text"].as_str(), notices[0]["notice"].as_str()),
            (Some("something broke"), Some("failing"))
        );
        assert_eq!(notices[0]["at"], T1);
        let state = get(&server, "/api/status");
        assert_eq!(state["notices"], errors["notices"]);
        assert_eq!(state["errors"], errors["errors"]);

        // Activity's week: the pass's line, its model and use from its Claude Code log (740 output tokens: 3700 units)
        let claude = w.session(session_name()).expect("the review session")["claude"]
            .as_str()
            .unwrap()
            .to_string();
        plant_log(&w, &claude, 740);
        let sheet = get(&server, "/api/activity");
        assert_eq!(
            sheet["models"],
            json!([{"kind": "review", "label": "Reviews", "model": "Opus", "passes": 1, "found": null,
            "missed": null, "units": 3700, "share": 100,
            "facts": "1 pass · 4 K units a pass · 100 % of the use"}])
        );
        server.stop();
    }
}
