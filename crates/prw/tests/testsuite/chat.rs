mod chats {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;
    use std::fmt::Write as _;

    use common::chatworld::{
        chat, get, jira_with_create, of_kind, open, open_started, serve_at, serve_with, story,
        thread,
    };
    use common::ghworld::answer;
    use common::ticketworld::{
        check, check_with, post, say, setup, setup_with, ticket, world_of, T0,
    };
    use common::{wait, World};
    use serde_json::{json, Value};

    const LATER: &str = "2026-11-02T09:31:00Z";
    const SOON: &str = "2026-11-02T09:29:00Z";

    fn log_lines(w: &World, tag: &str, needle: &str) -> usize {
        std::fs::read_to_string(w.log(tag))
            .unwrap_or_default()
            .lines()
            .filter(|line| line.contains(needle))
            .count()
    }

    #[test]
    fn a_chat_has_a_session_of_its_own_that_ends_after_30_idle_minutes_and_its_thread_stays() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve_at(&w, "chat", T0);
        let id = open_started(&server, "Chat", json!({"about": "a retry flag"}));
        let session = session_id(Kind::Chat, &id, "", "");
        assert!(wait(|| w.session(session).is_some()), "its own session");

        let first = common::ticketworld::prompt(&w, "chat", 0);
        assert!(first.contains("a retry flag"), "{first}");
        assert!(first.contains(&id), "{first}");
        assert!(first.contains("ticket-draft"), "{first}");

        let again = open(&server, "Chat", json!({"about": "a retry flag"}));
        assert_eq!(again, id);
        let sessions = w.sessions();
        let chats = sessions.iter().filter(|one| one["kind"] == "chat");
        assert_eq!(chats.count(), 1);

        let said = say(
            &w,
            (session, "chat"),
            &["chat", &id, "say", r"One.\n\nTwo, with `a\nb` kept."],
        );
        assert_eq!(said.code, 0, "{}", said.err);
        let words = of_kind(&server, &id, "say");
        assert_eq!(words[0]["text"], "One.\n\nTwo, with `a\\nb` kept.");
        assert_eq!(words[0]["who"], "session");

        let all = thread(&server, &id);
        assert!(
            all.iter().all(|one| one["run"].is_boolean()
                && one["settled"].is_boolean()
                && one["buttons"].is_array()),
            "{all:?}"
        );
        assert_eq!(chat(&server, &id)["working"], "");
        assert_eq!(
            chat(&server, &id)["terminal"],
            json!({"id": session, "name": "The chat's session"})
        );

        let odd = say(&w, (session, "chat"), &["chat", &id, "ponder", "x"]);
        assert_eq!(odd.code, 2, "{}", odd.out);
        let other = say(&w, ("ffffffff-chat", "chat"), &["chat", &id, "say", "x"]);
        assert_eq!(other.code, 2, "{}", other.out);
        assert_eq!(of_kind(&server, &id, "say").len(), 1);

        check(&w, SOON);
        assert_eq!(chat(&server, &id)["chat"]["state"], "started");
        check(&w, LATER);
        assert_eq!(chat(&server, &id)["chat"]["state"], "stopped");
        assert_eq!(w.state_of(session), "ended");

        server.stop();
        let server = serve_at(&w, "chat2", LATER);
        let kept = thread(&server, &id);
        assert!(kept.iter().any(|one| one["text"] == words[0]["text"]));
        assert!(kept
            .iter()
            .any(|one| one["who"] == "app" && one["text"].as_str().unwrap().contains("30 idle")));
        server.stop();
    }

    #[test]
    fn a_message_that_starts_a_session_is_in_its_first_prompt_and_typed_never() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve_at(&w, "tm", T0);
        let id = open(&server, "Chat", json!({"key": "PRJ-2121"}));
        let send = |text: &str| post(&server, "/api/chat/send", &json!({"id": id, "text": text}));
        assert_eq!(send("move this ticket")["ok"], true);
        let first = common::ticketworld::prompt(&w, "tm", 0);
        assert!(first.contains("The chat so far"), "{first}");
        assert!(first.contains("move this ticket"), "{first}");
        assert_eq!(
            log_lines(&w, "tm", "move this ticket"),
            0,
            "not typed again"
        );

        assert_eq!(send("and the parent")["ok"], true);
        assert!(wait(|| log_lines(&w, "tm", "and the parent") == 1));

        check(&w, LATER);
        assert_eq!(chat(&server, &id)["chat"]["state"], "stopped");
        assert_eq!(send("third")["ok"], true);
        let again = common::ticketworld::prompt(&w, "tm", 1);
        for said in ["move this ticket", "and the parent", "third"] {
            assert!(again.contains(said), "{again}");
        }
        assert_eq!(log_lines(&w, "tm", "third"), 0, "not typed again");
        server.stop();
    }

    #[test]
    fn a_message_starts_the_ticket_chats_session_and_opening_it_starts_none() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve_at(&w, "tm", T0);
        let id = open(&server, "Chat", json!({"key": "PRJ-2121"}));
        let session = session_id(Kind::Chat, "PRJ-2121", "", "");
        assert_eq!(chat(&server, &id)["chat"]["state"], "stopped");
        assert!(w.session(session).is_none(), "opening starts nothing");

        let sent = post(
            &server,
            "/api/chat/send",
            &json!({"id": id, "text": "hello"}),
        );
        assert_eq!(sent["ok"], true, "{sent}");
        assert!(w.session(session).is_some(), "your message starts it");
        assert_eq!(chat(&server, &id)["chat"]["state"], "started");
        let first = common::ticketworld::prompt(&w, "tm", 0);
        assert!(first.contains("started on the ticket PRJ-2121"), "{first}");

        check(&w, LATER);
        assert_eq!(chat(&server, &id)["chat"]["state"], "stopped");
        assert!(thread(&server, &id).iter().any(|one| one["text"]
            .as_str()
            .unwrap()
            .contains("Your next message starts it again")));
        let again = post(
            &server,
            "/api/chat/send",
            &json!({"id": id, "text": "again"}),
        );
        assert_eq!(again["ok"], true, "{again}");
        assert_eq!(chat(&server, &id)["chat"]["state"], "started");
        server.stop();
    }

    #[test]
    fn a_new_chat_on_a_card_starts_its_own_conversation_and_a_stopped_chat_goes_on_in_its_own() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve_at(&w, "own", T0);
        let send = |id: &str, text: &str| {
            let sent = post(&server, "/api/chat/send", &json!({"id": id, "text": text}));
            assert_eq!(sent["ok"], true, "{sent}");
        };
        let first = open(&server, "Chat", json!({"key": "PRJ-2121"}));
        send(&first, "alpha words");
        let old = session_id(Kind::Chat, "PRJ-2121", "", "");
        assert!(w.session(old).is_some());
        w.launched("own");

        let closed = post(&server, "/api/chat/close", &json!({"id": first}));
        assert_eq!(closed["ok"], true, "{closed}");
        assert_eq!(w.state_of(old), "ended");

        let second = open(&server, "Chat", json!({"key": "PRJ-2121"}));
        assert_ne!(second, first, "an ended chat is not found again");
        send(&second, "beta words");
        let launches = w.launches("own", 2);
        let args = |n: usize| launches[n]["args"].as_array().unwrap();
        assert_ne!(
            common::flag(args(1), "--session-id"),
            common::flag(args(0), "--session-id"),
            "a new chat is a new conversation, not the ended chat's"
        );
        assert_eq!(common::flag(args(1), "--name"), "PRJ-2121-ticket-chat-2");
        let heard = common::ticketworld::prompt(&w, "own", 1);
        assert!(heard.contains("beta words"), "{heard}");
        assert!(!heard.contains("alpha words"), "{heard}");
        assert!(w.session("PRJ-2121-ticket-chat-2").is_some());
        common::reviewsworld::prompted(&w, "PRJ-2121-ticket-chat-2");

        check(&w, LATER);
        assert_eq!(chat(&server, &second)["chat"]["state"], "stopped");
        send(&second, "gamma words");
        let again = w.launches("own", 3);
        let resumed = again[2]["args"].as_array().unwrap();
        assert_eq!(
            common::flag(resumed, "--name"),
            "PRJ-2121-ticket-chat-2",
            "a stopped chat takes up its own session"
        );
        assert_eq!(
            common::flag(resumed, "--session-id"),
            common::flag(args(1), "--session-id"),
            "and goes on in its own conversation (the fake claude writes none, so it starts under the same id)"
        );
        assert_eq!(
            w.state_of(old),
            "ended",
            "the earlier chat's session stays ended"
        );
        server.stop();
    }

    #[test]
    fn a_message_sent_to_an_ended_chat_resumes_its_claude_conversation() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve_at(&w, "ended-resume", T0);
        let id = open(&server, "Chat", json!({"key": "PRJ-2121"}));
        let sent = post(
            &server,
            "/api/chat/send",
            &json!({"id": id, "text": "first words"}),
        );
        assert_eq!(sent["ok"], true, "{sent}");
        let session = session_id(Kind::Chat, "PRJ-2121", "", "");
        assert!(w.session(session).is_some());
        w.launched("ended-resume");

        let closed = post(&server, "/api/chat/close", &json!({"id": id}));
        assert_eq!(closed["ok"], true, "{closed}");
        assert_eq!(chat(&server, &id)["chat"]["state"], "ended");
        assert_eq!(w.state_of(session), "ended");

        let resumed = post(
            &server,
            "/api/chat/send",
            &json!({"id": id, "text": "continue after end"}),
        );
        assert_eq!(resumed["ok"], true, "{resumed}");
        assert_eq!(chat(&server, &id)["chat"]["state"], "started");
        let launches = w.launches("ended-resume", 2);
        let args = |n: usize| launches[n]["args"].as_array().unwrap();
        assert_eq!(
            common::flag(args(1), "--name"),
            common::flag(args(0), "--name")
        );
        assert_eq!(
            common::flag(args(1), "--session-id"),
            common::flag(args(0), "--session-id")
        );
        assert!(common::ticketworld::prompt(&w, "ended-resume", 1).contains("continue after end"));
        server.stop();
    }

    #[test]
    fn end_chat_session_answers_while_docker_still_works_and_the_end_finishes_after() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let (images, hold) = (w.log("images"), w.log("hold"));
        std::fs::write(&images, "a <none> free\n").unwrap();
        let env = [
            ("FAKE_DOCKER_IMAGES", images.to_str().unwrap()),
            ("FAKE_DOCKER_HOLD", hold.to_str().unwrap()),
        ];
        let server = serve_with(&w, "held-end", T0, &env);
        let id = open_started(&server, "Chat", json!({"key": "PRJ-2121"}));
        let session = session_id(Kind::Chat, "PRJ-2121", "", "");

        let closed = post(&server, "/api/chat/close", &json!({"id": id}));
        assert_eq!(closed["ok"], true, "{closed}");
        assert_eq!(chat(&server, &id)["chat"]["state"], "ended");
        assert_eq!(w.state_of(session), "ended");
        assert!(thread(&server, &id)
            .iter()
            .any(|one| one["text"] == "You closed this chat."));
        let left = std::fs::read_to_string(&images).unwrap();
        assert!(
            left.contains("<none>"),
            "the answer waited for Docker: {left}"
        );

        std::fs::write(&hold, "").unwrap();
        let log = w.s.state().join("logs").join("actions.log");
        assert!(wait(|| {
            !std::fs::read_to_string(&images).unwrap().contains("<none>")
                && std::fs::read_to_string(&log)
                    .unwrap_or_default()
                    .contains("docker: removed 1 unnamed image")
        }));
        server.stop();
    }

    fn pr_view() -> String {
        json!({"title": "PRJ-2121 Add the void flag", "state": "MERGED", "author": {"login": "ann"},
        "headRefName": "feature/void", "baseRefName": "main", "body": "Adds the flag.",
        "files": [{"path": "a.java", "additions": 3, "deletions": 1}],
        "comments": [{"author": {"login": "bo"}, "body": "looks fine"}],
        "reviews": [{"author": {"login": "cy"}, "state": "COMMENTED", "body": "one question"}],
        "statusCheckRollup": [{"name": "build", "conclusion": "FAILURE"}, {"name": "lint", "conclusion": "SUCCESS"}]})
    .to_string()
    }

    #[test]
    fn the_read_list_answers_every_address_and_github_and_jira_with_secrets_cut() {
        let mine = [story("PRJ-2121", "Add the void flag to orders")];
        let jira = jira_with_create(&mine);
        let w = world_of(&jira, &[("acme/orders", "orders")]);
        let remote = common::gitworld::remote(&w.s);
        let diff: String = (1..=500).fold(String::new(), |mut out, n| {
            let _ = writeln!(out, "+line {n}");
            out
        });
        w.s.world(
        &json!({"answers": [
            answer(&["pr", "view", "169"], &[], pr_view()),
            answer(&["pr", "diff", "169"], &[], diff),
            answer(&["api", "repos/acme/orders/pulls/169/comments"], &[],
                json!([{"path": "a.java", "line": 4, "user": {"login": "cy"}, "body": "why this?"}]).to_string()),
            answer(&["pr", "list"], &["acme/orders"],
                json!([{"number": 170, "title": "PRJ-2122 Another", "author": {"login": "me"}, "headRefName": "f/y"}]).to_string()),
        ]})
        .to_string(),
    );
        w.s.config(
            &json!({"jira_site": jira.url, "me": "me", "jira_token": "shh-secret-value",
            "repos": [{"repo": "acme/orders", "name": "orders"}]})
            .to_string(),
        );
        let server = serve_at(&w, "reads", T0);

        let listed = w.s.prw(&["read", "list"]);
        assert_eq!(listed.code, 0, "{}", listed.err);
        for address in [
            "/api/sessions",
            "/api/config",
            "/api/errors",
            "/api/usage",
            "/api/tickets",
        ] {
            assert!(listed.out.contains(address), "{address} in {}", listed.out);
        }
        let sessions = w.s.prw(&["read", "/api/sessions"]);
        assert_eq!(sessions.code, 0, "{}", sessions.err);
        assert!(sessions.json()["rows"].is_array(), "{}", sessions.out);
        let raw = server.api("GET", "/api/config", &json!({})).body;
        assert!(
            raw.contains("shh-secret-value"),
            "the page's own address holds it: {raw}"
        );
        let config = w.s.prw(&["read", "/api/config"]);
        assert_eq!(config.code, 0, "{}", config.err);
        assert!(!config.out.contains("shh-secret-value"), "{}", config.out);
        assert!(!config.out.contains(&server.token), "{}", config.out);
        assert_eq!(w.s.prw(&["read", "/api/quit"]).code, 2);
        assert_eq!(w.s.prw(&["read", "/api/nothing-here"]).code, 2);

        let pr = w.s.prw(&["read", "pr", "orders", "169"]);
        assert_eq!(pr.code, 0, "{}", pr.err);
        for text in [
            "PRJ-2121 Add the void flag",
            "MERGED",
            "ann",
            "feature/void",
            "Adds the flag.",
            "a.java",
            "+3 -1",
            "looks fine",
            "one question",
            "why this?",
            "failing: build",
        ] {
            assert!(pr.out.contains(text), "{text} in {}", pr.out);
        }
        assert!(!pr.out.contains("failing: lint"), "{}", pr.out);
        assert!(pr.out.contains("+line 400"), "{}", pr.out);
        assert!(!pr.out.contains("+line 401"), "{}", pr.out);
        assert_eq!(w.s.prw(&["read", "pr", "nowhere", "169"]).code, 2);
        assert_eq!(w.s.prw(&["read", "pr", "orders", "12x"]).code, 2);

        let log = w.s.prw(&["read", "log", "orders"]);
        assert_eq!(log.code, 0, "{}", log.err);
        assert!(!log.out.trim().is_empty(), "{}", log.out);
        let _ = &remote;
        let file = w.s.prw(&["read", "code", "orders", "show", "a.txt"]);
        assert_eq!(file.code, 0, "{}", file.err);
        let word = file
            .out
            .split_whitespace()
            .next()
            .unwrap_or("x")
            .to_string();
        let found = w.s.prw(&["read", "code", "orders", &word]);
        assert_eq!(found.code, 0, "{}", found.err);
        assert!(found.out.contains("a.txt"), "{}", found.out);
        assert_eq!(
            w.s.prw(&["read", "code", "orders", "show", "../secret"])
                .code,
            2
        );
        assert_eq!(w.s.prw(&["read", "log", "orders", "/etc/passwd"]).code, 2);

        let board = w.s.prw(&["read", "board", "open"]);
        assert_eq!(board.code, 0, "{}", board.err);
        assert!(board.out.contains("PRJ-2121"), "{}", board.out);
        assert!(
            board.out.contains("Add the void flag to orders"),
            "{}",
            board.out
        );
        let found = w.s.prw(&["read", "board", "void", "flag"]);
        assert_eq!(found.code, 0, "{}", found.err);
        let searches: Vec<String> = jira
            .seen()
            .into_iter()
            .filter(|one| one.path.ends_with("/search/jql"))
            .map(|one| one.body)
            .collect();
        assert!(
            searches
                .iter()
                .any(|one| one.contains("statusCategory != Done")),
            "{searches:?}"
        );
        let words = searches
            .iter()
            .find(|one| one.contains("text ~"))
            .expect("a search by words");
        assert!(words.contains("void flag"), "{words}");
        assert!(!words.contains("statusCategory"), "done ones too: {words}");
        let prs = w.s.prw(&["read", "prs", "all"]);
        assert_eq!(prs.code, 0, "{}", prs.err);
        assert!(prs.out.contains("170"), "{}", prs.out);
        assert!(prs.out.contains("PRJ-2122 Another"), "{}", prs.out);
        server.stop();
    }

    #[test]
    fn prw_read_card_and_the_first_message_give_the_same_text_for_the_same_time() {
        let jira = jira_with_create(&[story("PRJ-2121", "Add the void flag to orders")]);
        let w = world_of(&jira, &[("acme/orders", "orders")]);
        let comments =
            json!([{"path": "a.java", "line": 4, "user": {"login": "cy"}, "body": "why this?"}]);
        w.s.world(
            &json!({"answers": [
                answer(&["pr", "view", "169"], &[], pr_view()),
                answer(&["api", "repos/acme/orders/pulls/169/comments"], &[], comments.to_string()),
            ]})
            .to_string(),
        );
        w.s.config(
            &json!({"jira_site": jira.url, "me": "me", "jira_token": "shh-secret-value",
            "repos": [{"repo": "acme/orders", "name": "orders"}]})
            .to_string(),
        );
        let server = serve_at(&w, "card", T0);
        let stamp = format!("read {T0}.");
        for (start, (args, target)) in [
            (json!({"key": "PRJ-2121"}), "PRJ-2121"),
            (json!({"pr": "orders#169"}), "orders#169"),
        ]
        .into_iter()
        .enumerate()
        {
            let id = open(&server, "Chat", args);
            let sent = post(
                &server,
                "/api/chat/send",
                &json!({"id": id, "text": "why is it stuck?"}),
            );
            assert_eq!(sent["ok"], true, "{target}: {sent}");
            let first = common::ticketworld::prompt(&w, "card", start);
            let card = w.run(&[], "", &["read", "card", target]);
            assert_eq!(card.code, 0, "{target}: {}", card.err);
            assert!(
                first.contains(card.out.trim_end()),
                "{target}: the first message holds what `prw read card` prints.\nfirst: {first}\ncard: {}",
                card.out
            );
            assert!(
                card.out
                    .starts_with(&format!("Card {target}, {stamp} `prw read card {target}`")),
                "{target}: {}",
                card.out
            );
            for secret in [
                "looks fine",
                "Adds the flag.",
                "why this?",
                "shh-secret-value",
            ] {
                assert!(!first.contains(secret), "{target}: {secret} in {first}");
            }
        }
        let pr = w.run(&[], "", &["read", "card", "orders#169"]);
        for text in ["failing: build (FAILURE)", "a.java:4 cy", "cy (COMMENTED)"] {
            assert!(pr.out.contains(text), "{text} in {}", pr.out);
        }
        assert!(!pr.out.contains("failing: lint"), "{}", pr.out);
        assert!(!pr.out.contains("not read"), "every part read: {}", pr.out);
        let ticket = w.run(&[], "", &["read", "card", "PRJ-2121"]);
        assert!(
            ticket.out.contains("Add the void flag to orders"),
            "{}",
            ticket.out
        );
        assert_eq!(w.run(&[], "", &["read", "card", "orders"]).code, 2);
        server.stop();
    }

    fn reading_world() -> World {
        let jira = jira_with_create(&[story("PRJ-2121", "Add the void flag to orders")]);
        let w = world_of(&jira, &[("acme/orders", "orders")]);
        w.s.config(
            &json!({"jira_site": jira.url, "me": "me", "jira_token": "shh-secret-value",
            "repos": [{"repo": "acme/orders", "name": "orders"}]})
            .to_string(),
        );
        w.s.world(
            &json!({"answers": [answer(&["api"], &["user/repos"], "acme/orders\ttrue\n".into())]})
                .to_string(),
        );
        w
    }

    #[test]
    fn every_read_address_answers_and_holds_no_secret() {
        let w = reading_world();
        let server = serve_at(&w, "reads", T0);
        for (address, _) in prw_reads::addresses::ADDRESSES {
            let run = w.s.prw(&["read", address]);
            for text in [&run.out, &run.err] {
                assert!(!text.contains("shh-secret-value"), "{address}: {text}");
                assert!(!text.contains(&server.token), "{address}: {text}");
            }
            if run.code == 0 {
                assert!(
                    serde_json::from_str::<Value>(&run.out).is_ok(),
                    "{address} gave no JSON: {}",
                    run.out
                );
            } else {
                assert!(
                    run.err.contains(&format!("{address} answered 4")),
                    "{address} did not answer with a refusal of its own: {}",
                    run.err
                );
            }
        }
        server.stop();
    }

    #[test]
    fn a_listed_query_takes_the_values_the_pages_send_and_refuses_what_could_break_the_request() {
        for address in [
            "/api/did?repo=orders&pr=201&at=2026-11-24T10:00:00Z",
            "/api/merged?repo=acme%2Forders",
            "/api/merged?repo=acme/orders",
            "/api/tickets/groups?keys=PRJ-2121,PRJ-2122",
        ] {
            assert!(
                prw_reads::addresses::Address(address).checked().is_ok(),
                "{address} is a read a chat must be able to make"
            );
        }
        for address in [
            "/api/did?repo=orders pr=201",
            "/api/did?repo=orders\r\nHost: x",
            "/api/did?repo=orders?pr=201",
            "/api/did?repo=\"orders\"",
        ] {
            assert!(
                prw_reads::addresses::Address(address).checked().is_err(),
                "{address:?} reaches the server's request line"
            );
        }
    }

    #[test]
    fn a_listed_address_with_nothing_kept_says_what_the_server_said() {
        let w = reading_world();
        let server = serve_at(&w, "reads", T0);
        let run = w.s.prw(&["read", "/api/map?repo=orders&number=999"]);
        assert_ne!(run.code, 0, "{}", run.out);
        assert!(
            run.err.contains("Nothing is kept for this PR."),
            "{}",
            run.err
        );
        assert!(!run.err.contains("is not an address"), "{}", run.err);
        server.stop();
    }

    #[test]
    fn tell_reaches_the_story_session_once_waits_for_a_working_one_and_sends_nothing_to_one_held_by_a_prompt(
    ) {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve_at(&w, "tell", T0);
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}));
        assert_eq!(started["ok"], true, "{started}");
        let story_id = session_id(Kind::Plan, "PRJ-2121", "orders", "");
        let plan_name = story_id;
        let id = open_started(&server, "Chat", json!({"key": "PRJ-2121"}));
        let mine = session_id(Kind::Chat, "PRJ-2121", "orders", "");
        assert!(
            wait(|| w.session(mine).is_some()),
            "the Ticket chat's own session"
        );
        let ticket_session = w.session(story_id).expect("the story's session");
        assert_ne!(ticket_session["id"], mine, "never the ticket's own session");

        let run = |words: &[&str]| say(&w, (mine, "tell"), words);
        let listed = run(&["sessions", &id, "list"]);
        assert_eq!(listed.code, 0, "{}", listed.err);
        assert!(listed.out.contains("story"), "{}", listed.out);
        assert!(listed.out.contains(story_id), "{}", listed.out);
        assert!(
            !listed.out.contains(mine),
            "its own session is never listed: {}",
            listed.out
        );

        let logs = w.s.home().join(".claude/projects/story");
        std::fs::create_dir_all(&logs).unwrap();
        let lines = [
            json!({"type": "user", "message": {"role": "user", "content": "Plan the void flag"}}),
            json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "The plan is ready."},
            {"type": "tool_use", "name": "Bash", "input": {"command": "secret tool output"}}]}}),
            json!({"type": "user", "message": {"content": [{"type": "tool_result", "content": "secret tool output"}]}}),
            json!({"type": "assistant", "message": {"content": [{"type": "text", "text": "x".repeat(900)}]}}),
        ];
        let text: Vec<String> = lines.iter().map(Value::to_string).collect();
        let claude = ticket_session["claude"].as_str().unwrap();
        std::fs::write(logs.join(format!("{claude}.jsonl")), text.join("\n")).unwrap();
        let history = run(&["sessions", &id, "read", "story", "--last", "3"]);
        assert_eq!(history.code, 0, "{}", history.err);
        assert!(
            history.out.contains("answer: The plan is ready."),
            "{}",
            history.out
        );
        assert!(
            history.out.contains("prompt: Plan the void flag"),
            "{}",
            history.out
        );
        assert!(
            !history.out.contains("secret tool output"),
            "{}",
            history.out
        );
        assert!(
            history
                .out
                .lines()
                .any(|line| line.len() == "answer: ".len() + 800),
            "800 characters each: {}",
            history.out
        );
        let last = run(&["sessions", &id, "read", plan_name, "--last", "1"]);
        assert_eq!(last.out.lines().count(), 1, "{}", last.out);

        let told = run(&[
            "sessions",
            &id,
            "tell",
            "story",
            "Please check the retry flag",
        ]);
        assert_eq!(told.code, 0, "{}", told.err);
        assert!(
            told.out.contains(&format!("Queued for {story_id}")),
            "{}",
            told.out
        );
        assert_eq!(log_lines(&w, "tell", "Please check the retry flag"), 0);

        assert_eq!(w.event("tell", story_id, "stop", "{}").code, 0);
        check(&w, "2026-11-02T09:02:00Z");
        assert!(wait(|| log_lines(
            &w,
            "tell",
            "Please check the retry flag"
        ) == 1));
        assert_eq!(log_lines(&w, "tell", &format!("chat {id}")), 1);
        check(&w, "2026-11-02T09:03:00Z");
        assert_eq!(
            log_lines(&w, "tell", "Please check the retry flag"),
            1,
            "once"
        );

        assert_eq!(w.event("tell", story_id, "approval", "{}").code, 0);
        let held = run(&["sessions", &id, "tell", "story", "Second thing"]);
        assert_eq!(held.code, 0, "{}", held.err);
        assert_eq!(log_lines(&w, "tell", "Second thing"), 0);
        let notes = of_kind(&server, &id, "status");
        assert!(
            notes.iter().any(|one| one["text"]
                .as_str()
                .unwrap()
                .contains("waits for your approval")),
            "{notes:?}"
        );

        let answered = say(
            &w,
            (story_id, "tell"),
            &["chat", &id, "say", "The flag is checked."],
        );
        assert_eq!(answered.code, 0, "{}", answered.err);
        let said: Vec<Value> = of_kind(&server, &id, "say")
            .into_iter()
            .filter(|one| one["who"] == "session")
            .collect();
        assert_eq!(said[0]["text"], "The flag is checked.");
        assert_eq!(said[0]["fields"]["from"], story_id);
        let twice = say(&w, (story_id, "tell"), &["chat", &id, "say", "And again."]);
        assert_eq!(twice.code, 2, "{}", twice.out);

        let outside = say(&w, (story_id, "tell"), &["sessions", &id, "list"]);
        assert_eq!(outside.code, 2, "{}", outside.out);
        let nobody = run(&["sessions", &id, "tell", "fix#999", "x"]);
        assert_eq!(nobody.code, 2, "{}", nobody.out);
        server.stop();
    }

    #[test]
    fn a_message_typed_while_a_work_sessions_question_is_open_goes_to_the_chats_own_session() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve_at(&w, "own", T0);
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}));
        assert_eq!(started["ok"], true, "{started}");
        let story_id = session_id(Kind::Plan, "PRJ-2121", "orders", "");
        let id = open_started(&server, "Chat", json!({"key": "PRJ-2121"}));
        let mine = session_id(Kind::Chat, "PRJ-2121", "orders", "");
        assert!(wait(|| w.session(mine).is_some()), "the chat's own session");
        let asked = say(
            &w,
            (story_id, "own"),
            &["ask", "PRJ-2121", "Which", "flag?"],
        );
        assert_eq!(asked.code, 0, "{}", asked.err);

        let sent = post(
            &server,
            "/api/chat/send",
            &json!({"id": id, "text": "The void flag"}),
        );
        assert_eq!(sent["ok"], true, "{sent}");
        assert!(wait(|| log_lines(&w, "own", "The void flag") >= 1));

        let yours = of_kind(&server, &id, "say");
        assert_eq!(yours.len(), 1, "{yours:?}");
        assert_eq!(yours[0]["who"], "you");
        assert_eq!(
            yours[0]["fields"]["sent"], true,
            "sent to the chat's own session, not taken as the ticket's answer: {sent}"
        );
        server.stop();
    }

    #[test]
    fn tell_reaches_any_session_and_your_own_and_never_a_private_review() {
        let (w, _jira) = setup(&[
            ticket("PRJ-2121", "Add the void flag to orders"),
            ticket("PRJ-2122", "Add the retry flag to orders"),
        ]);
        let server = serve_at(&w, "any", T0);
        for key in ["PRJ-2121", "PRJ-2122"] {
            let started = post(&server, "/api/tickets/start", &json!({"key": key}));
            assert_eq!(started["ok"], true, "{started}");
        }
        let other = session_id(Kind::Plan, "PRJ-2122", "orders", "");
        let id = open_started(&server, "Chat", json!({"key": "PRJ-2121"}));
        let mine = session_id(Kind::Chat, "PRJ-2121", "orders", "");
        assert!(
            wait(|| w.session(mine).is_some() && w.session(other).is_some()),
            "both sessions"
        );
        let run = |words: &[&str]| say(&w, (mine, "any"), words);

        let told = run(&["sessions", &id, "tell", other, "Check the other flag"]);
        assert_eq!(told.code, 0, "{}", told.err);
        assert!(
            told.out.contains(&format!("Queued for {other}")),
            "{}",
            told.out
        );
        assert_eq!(w.event("any", other, "stop", "{}").code, 0);
        check(&w, "2026-11-02T09:02:00Z");
        assert!(wait(|| log_lines(&w, "any", "Check the other flag") == 1));
        check(&w, "2026-11-02T09:03:00Z");
        assert_eq!(log_lines(&w, "any", "Check the other flag"), 1, "once");
        let answered = say(&w, (other, "any"), &["chat", &id, "say", "Checked."]);
        assert_eq!(answered.code, 0, "{}", answered.err);
        let said: Vec<Value> = of_kind(&server, &id, "say")
            .into_iter()
            .filter(|one| one["who"] == "session")
            .collect();
        assert_eq!(said[0]["fields"]["from"], other);

        assert_eq!(log_lines(&w, "any", "Check the other flag (reply with"), 1);

        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        let row = |name: &str, kind: &str, key: &str, pr: &str, state: &str| {
            db.execute(
                "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, began)
                 SELECT ?1, ?2, ?3, ?4, '', host, '', 1, ?5, 1793606400 FROM sessions WHERE id = ?6",
                [name, kind, key, pr, state, other],
            )
            .unwrap();
        };
        row("PRJ-2121-mine", "mine", "PRJ-2121", "", "working");
        row("conf-9", "conflict", "", "orders#8", "idle");
        row("check-9", "check", "", "orders#7", "idle");
        row("watch-9", "watch", "", "", "idle");
        row("rev-9", "review", "", "orders#9", "idle");

        let silent = [
            ("yours", "PRJ-2121-mine"),
            ("conf-9", "conf-9"),
            ("check-9", "check-9"),
            ("watch-9", "watch-9"),
        ];
        for (who, name) in silent {
            let text = format!("Pull first, {name}");
            let told = run(&["sessions", &id, "tell", who, &text]);
            assert_eq!(told.code, 0, "{who}: {}", told.err);
            let said = format!("{name}; it cannot answer here");
            assert!(told.out.contains(&said), "{}", told.out);
            assert!(wait(|| log_lines(&w, "any", &text) == 1), "{who} hears it");
            let asked = format!("{text} (reply with");
            assert_eq!(log_lines(&w, "any", &asked), 0, "{who} cannot reply");
            let kept: String = db
                .query_row(
                    "SELECT group_concat(state) FROM chat_asks WHERE session = ?1",
                    [name],
                    |row| row.get(0),
                )
                .unwrap();
            assert_eq!(kept, "replied", "nothing waits for {who}");
        }

        let private = run(&["sessions", &id, "tell", "rev-9", "x"]);
        assert_eq!(private.code, 2, "{}", private.out);
        assert!(
            private.err.contains("is a private review"),
            "{}",
            private.err
        );
        let own = run(&["sessions", &id, "tell", mine, "x"]);
        assert_eq!(own.code, 2, "{}", own.out);
        assert!(own.err.contains("no session called"), "{}", own.err);

        let auto = ["press", "auto", "PRJ-2121", "on"];
        let pressed = run(&auto);
        assert_eq!(pressed.code, 0, "{}", pressed.err);
        let terminal = w.s.prw(&auto);
        assert_eq!(terminal.code, 0, "{}", terminal.err);
        let sheet = get(&server, "/api/activity");
        let presses: Vec<&str> = sheet["items"]
            .as_array()
            .expect("items")
            .iter()
            .filter(|item| item["kind"] == "press")
            .filter_map(|item| item["text"].as_str())
            .collect();
        for by in ["(you via chat)", "(you)"] {
            let line = format!("prw press auto PRJ-2121 on {by}");
            assert!(presses.contains(&line.as_str()), "{line}: {presses:?}");
        }
        server.stop();
    }

    #[test]
    fn the_plan_card_loses_build_it_when_the_build_starts_by_itself() {
        let (w, _jira) = setup_with(
            &[ticket("PRJ-10", "Add the void flag to orders")],
            json!({"auto_build": true}),
            Some(json!({"on": true, "from": "08:00", "to": "19:00"})),
        );
        let server = serve_at(&w, "build", T0);
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-10"}));
        assert_eq!(started["ok"], true, "{started}");
        let id = (session_id(Kind::Plan, "PRJ-10", "orders", ""), "build");
        assert_eq!(say(&w, id, &["step", "PRJ-10", "plan"]).code, 0);
        assert_eq!(say(&w, id, &["ask", "PRJ-10", "Which", "flag?"]).code, 0);
        assert_eq!(say(&w, id, &["unask", "PRJ-10", "answered"]).code, 0);
        assert_eq!(say(&w, id, &["step", "PRJ-10", "planned"]).code, 0);

        let listed = get(&server, "/api/ticketchat?keys=PRJ-10");
        let chat_id = listed["chats"]["PRJ-10"]["id"]
            .as_str()
            .expect("a Ticket chat")
            .to_string();
        let kinds: Vec<Value> = thread(&server, &chat_id)
            .iter()
            .map(|one| one["kind"].clone())
            .collect();
        assert_eq!(kinds, ["ask", "status", "plan"].map(Value::from).to_vec());
        assert_eq!(
            listed["chats"]["PRJ-10"]["waits"], true,
            "the plan waits for you"
        );

        check_with(&w, "2026-11-02T09:01:00Z", "later");
        let after = thread(&server, &chat_id);
        let last = after.last().expect("a message");
        assert_eq!(last["kind"], "status");
        assert_eq!(last["text"], "PR Watch builds it by itself.");
        let listed = get(&server, "/api/ticketchat?keys=PRJ-10");
        assert_eq!(listed["chats"]["PRJ-10"]["waits"], false);
        server.stop();
    }
}

mod chat_ask_back {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::chatworld::{open_started, serve_at, thread};
    use common::ticketworld::{check, post, say, setup, ticket, T0};
    use common::{wait, World};
    use serde_json::json;

    fn story_id() -> &'static str {
        session_id(Kind::Plan, "PRJ-2131", "orders", "")
    }
    const RULE: &str = "a told session may only ask or say while its ask is open";

    fn sent(w: &World, tag: &str, needle: &str) -> Vec<String> {
        std::fs::read_to_string(w.log(tag))
            .unwrap_or_default()
            .lines()
            .filter(|line| line.contains(needle))
            .map(String::from)
            .collect()
    }

    fn told(tag: &str, tell: bool) -> (World, common::server::Server, String) {
        let (w, _jira) = setup(&[ticket("PRJ-2131", "Add the void flag to orders")]);
        let server = serve_at(&w, tag, T0);
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2131"}));
        assert_eq!(started["ok"], true, "{started}");
        let id = open_started(&server, "Chat", json!({"key": "PRJ-2131"}));
        let mine = session_id(Kind::Chat, "PRJ-2131", "orders", "");
        assert!(wait(|| w.session(mine).is_some()), "the chat's session");
        if tell {
            let told = say(
                &w,
                (mine, tag),
                &["sessions", &id, "tell", "story", "Add it"],
            );
            assert_eq!(told.code, 0, "{}", told.err);
            assert_eq!(w.event(tag, story_id(), "stop", "{}").code, 0);
            check(&w, "2026-11-02T09:02:00Z");
            assert!(wait(|| !sent(&w, tag, &format!("chat {id}")).is_empty()));
        }
        (w, server, id)
    }

    #[test]
    fn an_ask_back_keeps_the_ask_open_and_your_answer_goes_to_the_told_session() {
        let (w, server, id) = told("askback", true);
        let ask = say(
            &w,
            (story_id(), "askback"),
            &["chat", &id, "ask", "Which Nicu?"],
        );
        assert_eq!(ask.code, 0, "{}", ask.err);
        let asked: Vec<_> = thread(&server, &id)
            .into_iter()
            .filter(|one| one["kind"] == "ask")
            .collect();
        assert_eq!(asked.len(), 1, "{asked:?}");
        assert_eq!(asked[0]["who"], "session");
        assert_eq!(asked[0]["fields"]["from"], story_id());
        let again = say(
            &w,
            (story_id(), "askback"),
            &["chat", &id, "ask", "Or the other?"],
        );
        assert_eq!(again.code, 0, "still open: {}", again.err);
        assert_eq!(w.event("askback", story_id(), "stop", "{}").code, 0);
        let answer = post(
            &server,
            "/api/chat/send",
            &json!({"id": id, "text": "The second one"}),
        );
        assert_eq!(answer["ok"], true, "{answer}");
        assert!(wait(|| !sent(&w, "askback", "The second one").is_empty()));
        let prompts = sent(&w, "askback", "The second one");
        assert_eq!(prompts.len(), 1, "{prompts:?}");
        for part in [
            format!("[chat {id} · ask 1]"),
            "ask \"<question>\"".to_string(),
            "say \"<result>\"".to_string(),
        ] {
            assert!(prompts[0].contains(&part), "{part}: {}", prompts[0]);
        }
        server.stop();
    }

    #[test]
    fn a_say_after_an_ask_back_closes_the_ask() {
        let (w, server, id) = told("sayclose", true);
        let run =
            |kind: &str, text: &str| say(&w, (story_id(), "sayclose"), &["chat", &id, kind, text]);
        assert_eq!(run("ask", "Which Nicu?").code, 0);
        let said = run("say", "Added.");
        assert_eq!(said.code, 0, "{}", said.err);
        let kept: Vec<_> = thread(&server, &id)
            .into_iter()
            .filter(|one| one["kind"] == "say" && one["fields"]["from"] == story_id())
            .collect();
        assert_eq!(kept.len(), 1, "{kept:?}");
        assert_eq!(run("ask", "One more?").code, 2, "closed");
        server.stop();
    }

    #[test]
    fn a_told_session_is_refused_with_the_real_rule() {
        let (w, server, id) = told("rule", true);
        let refused = say(&w, (story_id(), "rule"), &["chat", &id, "working", "x"]);
        assert_eq!(refused.code, 2, "{}", refused.out);
        assert!(
            format!("{}{}", refused.out, refused.err).contains(RULE),
            "{} {}",
            refused.out,
            refused.err
        );
        server.stop();
    }

    #[test]
    fn a_session_with_no_open_ask_is_still_refused() {
        let (w, server, id) = told("noask", false);
        for kind in ["ask", "say"] {
            let run = say(&w, (story_id(), "noask"), &["chat", &id, kind, "x"]);
            assert_eq!(run.code, 2, "{kind}: {}", run.out);
            assert!(
                format!("{}{}", run.out, run.err).contains(RULE),
                "{kind}: {} {}",
                run.out,
                run.err
            );
        }
        assert!(
            thread(&server, &id)
                .iter()
                .all(|one| one["fields"]["from"].is_null()),
            "nothing kept"
        );
        server.stop();
    }

    #[test]
    fn a_told_session_that_says_a_kind_that_is_no_tool_is_refused_with_the_real_rule() {
        let (w, server, id) = told("notool", true);
        let refused = say(&w, (story_id(), "notool"), &["chat", &id, "plan", "x"]);
        assert_eq!(refused.code, 2, "{}", refused.out);
        assert!(
            format!("{}{}", refused.out, refused.err).contains(RULE),
            "{} {}",
            refused.out,
            refused.err
        );
        server.stop();
    }
}

mod chat_error_words {
    #[test]
    fn the_chat_errors_keep_their_words() {
        use prw_chat::Error;
        let said = |error: Error| error.to_string();
        assert_eq!(
            said(Error::from(rusqlite::Error::InvalidQuery)),
            format!("pr-watch.db: {}", rusqlite::Error::InvalidQuery)
        );
        assert_eq!(
            said(Error::from(prw_sessions::Error::NotKept("s1".into()))),
            "s1 is not kept"
        );
        assert_eq!(
            said(Error::Client(prw_core::session::ClientError::NotRunning(
                "s1".into()
            ))),
            "no session s1 is running"
        );
        assert_eq!(said(Error::Gone), "the chat is gone");
        assert_eq!(said(Error::NotStarted), "its session did not start");
        assert_eq!(String::from(Error::Gone), "the chat is gone");
    }
}

mod chat_widgets {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::chatworld::{of_kind, open_started, serve_at};
    use common::ticketworld::{check, jira_with, post, say, setup, ticket, world_of, T0};
    use common::{wait, World};
    use serde_json::{json, Value};

    const CREATE: &str = r#"{"version":"1.0","createSurface":{"surfaceId":"draft","components":[{"id":"root","component":"Button","child":"label","action":{"event":{"name":"create","context":{"key":"PRJ-2141"}}}},{"id":"label","component":"Text","text":"Create it"}]}}"#;

    fn sent(w: &World, tag: &str, needle: &str) -> Vec<String> {
        std::fs::read_to_string(w.log(tag))
            .unwrap_or_default()
            .lines()
            .filter(|line| line.contains(needle))
            .map(String::from)
            .collect()
    }

    #[test]
    fn a_widgets_action_reaches_the_session_as_one_line_and_a_second_press_sends_nothing() {
        let (w, _jira) = setup(&[ticket("PRJ-2141", "Add the void flag to orders")]);
        let server = serve_at(&w, "widget", T0);
        let id = open_started(&server, "Chat", json!({"about": "a draft"}));
        let mine = session_id(Kind::Chat, &id, "", "");
        assert!(wait(|| w.session(mine).is_some()), "its own session");

        let kept = say(&w, (mine, "widget"), &["chat", &id, "widget", CREATE]);
        assert_eq!(kept.code, 0, "{}", kept.err);
        assert!(kept.out.starts_with("kept surface draft #"), "{}", kept.out);
        let shown = of_kind(&server, &id, "surface");
        assert_eq!(shown.len(), 1, "{shown:?}");
        let press = json!({"id": id, "n": shown[0]["n"], "label": "Create it",
            "action": {"name": "create", "sourceComponentId": "root", "context": {"key": "PRJ-2141"}}});

        let first = post(&server, "/api/chat/widget", &press);
        let second = post(&server, "/api/chat/widget", &press);

        assert_eq!(first["ok"], true, "{first}");
        assert_eq!(second["ok"], true, "{second}");
        let needle = r#""sourceComponentId":"root""#;
        assert!(
            wait(|| !sent(&w, "widget", needle).is_empty()),
            "the action line"
        );
        assert_eq!(sent(&w, "widget", needle).len(), 1);
        let acts = of_kind(&server, &id, "action");
        assert_eq!(acts.len(), 1, "{acts:?}");
        assert_eq!(acts[0]["who"], "you");
        assert_eq!(acts[0]["text"], "Create it");
        let window = prw_window::chat::Thread::parse(&common::chatworld::chat(&server, &id));
        assert!(window.is_ok(), "the window reads the thread: {window:?}");
        assert_eq!(acts[0]["fields"]["a2ui"]["action"]["surfaceId"], "draft");
        server.stop();
    }

    const ROWS: &str = r#"{"version":"1.0","createSurface":{"surfaceId":"repos","components":[{"id":"root","component":"List","children":{"componentId":"pick","path":"/items"}},{"id":"pick","component":"Button","child":"label","action":{"event":{"name":"pick","context":{"repo":{"@path":"name"}}}}},{"id":"label","component":"Text","text":{"@path":"name"}}],"dataModel":{"items":[{"name":"orders"},{"name":"billing"}]}}}"#;

    #[test]
    fn each_row_of_a_list_of_buttons_is_pressed_once_on_its_own() {
        let (w, _jira) = setup(&[ticket("PRJ-2141", "Add the void flag to orders")]);
        let server = serve_at(&w, "rows", T0);
        let id = open_started(&server, "Chat", json!({"about": "repos"}));
        let mine = session_id(Kind::Chat, &id, "", "");
        assert!(wait(|| w.session(mine).is_some()), "its own session");
        let kept = say(&w, (mine, "rows"), &["chat", &id, "widget", ROWS]);
        assert_eq!(kept.code, 0, "{}", kept.err);
        let n = of_kind(&server, &id, "surface")[0]["n"].clone();
        let press = |row: usize, repo: &str| {
            json!({"id": id, "n": n, "label": repo, "key": format!("pick@/items/{row}"),
                "action": {"name": "pick", "sourceComponentId": "pick", "context": {"repo": repo}}})
        };

        let answers = [
            post(&server, "/api/chat/widget", &press(0, "orders")),
            post(&server, "/api/chat/widget", &press(1, "billing")),
            post(&server, "/api/chat/widget", &press(0, "orders")),
        ];

        for answer in &answers {
            assert_eq!(answer["ok"], true, "{answer}");
        }
        let needle = r#""sourceComponentId":"pick""#;
        assert!(
            wait(|| sent(&w, "rows", needle).len() == 2),
            "one action line per row"
        );
        let acts = of_kind(&server, &id, "action");
        let said: Vec<&str> = acts.iter().filter_map(|one| one["text"].as_str()).collect();
        assert_eq!(said, ["orders", "billing"]);
        let shown = of_kind(&server, &id, "surface");
        assert_eq!(
            shown[0]["fields"]["acted"],
            json!(["pick@/items/0", "pick@/items/1"])
        );
        server.stop();
    }

    const INSTRUCTIONS: &str = include_str!("../../../features/chat/a2ui/instructions.md");

    fn second_example() -> Vec<Value> {
        let block = INSTRUCTIONS
            .split("```json")
            .nth(2)
            .and_then(|rest| rest.split("```").next())
            .unwrap_or_default();
        serde_json::from_str(block).unwrap_or_default()
    }

    #[test]
    fn a_jira_comment_widget_posts_once_on_its_press_and_never_before() {
        let jira = jira_with(
            &[ticket("PRJ-2141", "Add the void flag to orders")],
            &[
                (
                    "GET /rest/api/3/issue/PRJ-2141/comment?startAt=0&maxResults=100&orderBy=-created",
                    r#"{"comments": [], "total": 0}"#,
                ),
                ("POST /rest/api/3/issue/PRJ-2141/comment", r#"{"id": "77"}"#),
            ],
        );
        let w = world_of(&jira, &[("acme/orders", "orders")]);
        check(&w, T0);
        let server = serve_at(&w, "comment", T0);
        let id = open_started(&server, "Chat", json!({"about": "a comment"}));
        let mine = session_id(Kind::Chat, &id, "", "");
        assert!(wait(|| w.session(mine).is_some()), "its own session");
        let file = w.s.home().join("comment.md");
        std::fs::write(&file, "The migration already adds both columns.\n").unwrap();
        let path = file.to_str().unwrap();
        let mut widget = second_example();
        assert_eq!(widget.len(), 1, "the second example of instructions.md");
        let button = widget[0]["createSurface"]["components"]
            .as_array_mut()
            .and_then(|all| all.iter_mut().find(|one| one["id"] == "post"))
            .expect("the Post it button");
        button["action"]["event"]["context"] = json!({"key": "PRJ-2141", "file": path});
        let context = button["action"]["event"]["context"].clone();

        let kept = say(
            &w,
            (mine, "comment"),
            &["chat", &id, "widget", &widget[0].to_string()],
        );

        assert_eq!(kept.code, 0, "{}", kept.err);
        let posts = |jira: &testkit::FakeJira| {
            jira.writes()
                .iter()
                .filter(|one| one.path == "/rest/api/3/issue/PRJ-2141/comment")
                .count()
        };
        assert_eq!(posts(&jira), 0, "nothing posted before the press");
        let n = of_kind(&server, &id, "surface")[0]["n"].clone();
        let press = json!({"id": id, "n": n, "label": "Post it",
            "action": {"name": "post-jira-comment", "sourceComponentId": "post", "context": context}});
        for _ in 0..2 {
            assert_eq!(post(&server, "/api/chat/widget", &press)["ok"], true);
        }
        let needle = r#""name":"post-jira-comment""#;
        assert!(
            wait(|| sent(&w, "comment", needle).len() == 1),
            "one action line"
        );
        assert_eq!(
            posts(&jira),
            0,
            "a press tells the session, it posts nothing itself"
        );

        let posted = say(
            &w,
            (mine, "comment"),
            &["jira", "comment", "PRJ-2141", path],
        );

        assert_eq!(posted.code, 0, "{}", posted.err);
        assert_eq!(posts(&jira), 1);
        assert_eq!(sent(&w, "comment", needle).len(), 1);
        server.stop();
    }

    #[test]
    fn a_typed_open_a_ticket_leads_the_session_to_the_draft_words() {
        let (w, _jira) = setup(&[ticket("PRJ-2141", "Add the void flag to orders")]);
        let server = serve_at(&w, "open", T0);
        let id = open_started(&server, "Chat", json!({}));
        let mine = session_id(Kind::Chat, &id, "", "");
        assert!(wait(|| w.session(mine).is_some()), "its own session");
        let first = common::ticketworld::prompt(&w, "open", 0);
        for words in [
            format!("prw ticket-draft {id} <word>"),
            "`set <field>=<value>...`".to_string(),
            "`show`".to_string(),
            format!("`prw ticket-draft {id} create` or `update`"),
            "\"open a ticket\", start the draft".to_string(),
        ] {
            assert!(first.contains(&words), "{words}: {first}");
        }

        for words in [
            &[
                "ticket-draft",
                &id,
                "set",
                "project=PRJ",
                "type=Task",
                "summary=Open a ticket",
            ][..],
            &["ticket-draft", &id, "show"],
        ] {
            let ran = say(&w, (mine, "open"), words);
            assert_eq!(ran.code, 0, "{words:?}: {}", ran.err);
        }

        let read = common::chatworld::get(&server, &format!("/api/newticket/draft?chat={id}"));
        assert_eq!(read["ready"], true, "{read}");
        server.stop();
    }
}

mod chat_questions {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::chatworld::{chat, open, open_started, serve_at};
    use common::ticketworld::{post, prompt, say, setup, ticket, T0};
    use serde_json::json;

    #[test]
    fn a_questions_chat_starts_with_its_parts_and_its_card() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve_at(&w, "t", T0);
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}));
        assert_eq!(started["ok"], true, "{started}");
        let parts = w.s.home().join("q.json");
        let asked = json!({"title": "Nullable flag", "why": "The ticket does not say.", "case": "An old order has no flag.",
            "rules": [{"name": "Orders rule", "link": "https://docs.example.test/r1", "says": "Flags default to false."}],
            "today": "The flag is a plain boolean.", "choices": ["Nullable", "Default false"],
            "pick": "b", "pickWhy": "it matches the rule.", "checked": "The rules and the code."});
        std::fs::write(&parts, asked.to_string()).unwrap();
        let said = say(
            &w,
            (session_id(Kind::Plan, "PRJ-2121", "orders", ""), "t"),
            &[
                "question",
                "PRJ-2121",
                "--for",
                "architect",
                "--blocks",
                "the build",
                "--file",
                parts.to_str().unwrap(),
            ],
        );
        assert_eq!(said.code, 0, "{}", said.err);

        let id = open(
            &server,
            "Chat",
            json!({"key": "PRJ-2121", "question": "q1"}),
        );
        let sent = post(
            &server,
            "/api/chat/send",
            &json!({"id": id, "text": "what do we pick?"}),
        );
        assert_eq!(sent["ok"], true, "{sent}");
        let first = prompt(&w, "t", 1);
        let question = "Question PRJ-2121/q1 for the architect: Nullable flag";
        for part in [
            question,
            "Why: The ticket does not say.",
            "Case: An old order has no flag.",
            "Rule: Orders rule (https://docs.example.test/r1): Flags default to false.",
            "Today: The flag is a plain boolean.",
            "a) Nullable\nb) Default false\nc) Something else",
            "Pick: b, it matches the rule.",
            "Blocks: the build",
            "Checked: The rules and the code.",
            "Card PRJ-2121,",
        ] {
            assert!(first.contains(part), "{part} in {first}");
        }
        assert!(
            first.find(question) < first.find("Card PRJ-2121,"),
            "the question stands before the card: {first}"
        );
        server.stop();
    }

    #[test]
    fn a_questions_chat_and_its_tickets_chat_each_hold_a_session_of_their_own() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve_at(&w, "t", T0);
        let card = open_started(&server, "Chat", json!({"key": "PRJ-2121"}));
        let first = open_started(
            &server,
            "Chat",
            json!({"key": "PRJ-2121", "question": "q1"}),
        );
        let second = open_started(
            &server,
            "Chat",
            json!({"key": "PRJ-2121", "question": "q2"}),
        );

        let sessions: Vec<String> = [&card, &first, &second]
            .iter()
            .map(|id| chat(&server, id)["session"].as_str().unwrap().to_string())
            .collect();
        assert_eq!(sessions[0], session_id(Kind::Chat, "PRJ-2121", "", ""));
        for (one, other) in [(0, 1), (0, 2), (1, 2)] {
            assert_ne!(sessions[one], sessions[other], "{sessions:?}");
        }
        for session in &sessions {
            assert_ne!(w.state_of(session), "ended", "{session}");
        }
        server.stop();
    }
}
