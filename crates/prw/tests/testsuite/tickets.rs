//! The tickets of prw, settled by running prw with the fake gh and the fake Jira: the Ticket chat and its answers, what
//! a start gives its session, the order of a story's subtasks with the questions for others, and a story's PRs.
mod chat {
    //! The Ticket chat and the answers to a ticket's question.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::chatworld::serve_at;
    use common::jiraworld::issue;
    use common::server::Server;
    use common::ticketworld::{
        check, jira_of, post, row, say, setup, stage, sub, ticket, world_of, T0,
    };
    use common::{gitworld, wait, World};
    use serde_json::json;
    use testkit::FakeJira;

    fn session_name() -> &'static str {
        session_id(Kind::Plan, "PRJ-2121", "orders", "")
    }

    fn screen(w: &World, id: &str) -> String {
        w.s.prw(&["screen", id]).out
    }

    /// PRJ-2121 started: its plan session runs and has asked a question.
    fn asking() -> (World, Server, FakeJira) {
        let (w, jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve_at(&w, "t", T0);
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}));
        assert_eq!(started["ok"], true, "{started}");
        assert!(
            wait(|| w.session(session_name()).is_some()),
            "the plan session"
        );
        let asked = say(
            &w,
            (session_name(), "t"),
            &["ask", "PRJ-2121", "Which flag name?"],
        );
        assert_eq!(asked.code, 0, "{}", asked.err);
        (w, server, jira)
    }

    #[test]
    fn a_long_answer_on_the_card_goes_in_a_file_of_the_tickets_folder() {
        let (w, server, _jira) = asking();
        let long = "a long answer ".repeat(200);
        let version = stage(&w, "PRJ-2121")["version"].clone();
        let sent = post(
            &server,
            "/api/tickets/answer",
            &json!({"key": "PRJ-2121", "text": long, "version": version}),
        );
        assert_eq!(sent["ok"], true, "{sent}");
        let file = w.s.state().join("tickets/PRJ-2121/answer.md");
        assert!(
            file.is_file(),
            "{} is not kept: a 2800-character answer goes into the message itself",
            file.display()
        );
        assert_eq!(std::fs::read_to_string(&file).unwrap(), long.trim());
        // the message names the file instead of carrying the answer
        assert!(
            wait(|| screen(&w, session_name()).contains("answer.md")),
            "the session is not told where it is: {}",
            screen(&w, session_name())
        );
        server.stop();
    }

    /// Your answer to the open question of PRJ-2121, as the card sends it.
    fn answer_card(w: &World, server: &Server, text: &str) {
        let version = stage(w, "PRJ-2121")["version"].clone();
        let sent = post(
            server,
            "/api/tickets/answer",
            &json!({"key": "PRJ-2121", "text": text, "version": version}),
        );
        assert_eq!(sent["ok"], true, "{sent}");
    }

    /// The groups' read of PRJ-2121: what My PRs draws its card from.
    fn groups(server: &Server) -> serde_json::Value {
        server
            .api("GET", "/api/tickets/groups?keys=PRJ-2121", &json!({}))
            .json()
    }

    #[test]
    fn a_running_tickets_question_is_on_its_my_prs_card_with_its_version() {
        let (w, server, _jira) = asking();
        let card = groups(&server)["tickets"]["PRJ-2121"]["card"].clone();
        assert_eq!(card["questions"][0]["text"], "Which flag name?", "{card}");
        assert_eq!(
            card["questions"][0]["version"],
            stage(&w, "PRJ-2121")["version"],
            "{card}"
        );
        server.stop();
    }

    /// May pass at once: the server already closes the question; this guards the card's address.
    #[test]
    fn an_answer_through_the_cards_address_closes_its_question() {
        let (_w, server, _jira) = asking();
        let version =
            groups(&server)["tickets"]["PRJ-2121"]["card"]["questions"][0]["version"].clone();
        let sent = post(
            &server,
            "/api/tickets/answer",
            &json!({"key": "PRJ-2121", "text": "Both", "version": version}),
        );
        assert_eq!(sent["ok"], true, "{sent}");
        let card = groups(&server)["tickets"]["PRJ-2121"]["card"].clone();
        assert_eq!(card["questions"], json!([]), "{card}");
        server.stop();
    }

    #[test]
    fn a_running_tickets_row_says_answer_its_question() {
        let (w, server, _jira) = asking();
        let line = row(&w, "PRJ-2121");
        assert_eq!(line["now"]["label"], "You:", "{line}");
        assert_eq!(line["now"]["tone"], "you", "{line}");
        assert!(
            line["now"]["text"]
                .as_str()
                .unwrap_or("")
                .starts_with("answer its question"),
            "{line}"
        );
        assert_eq!(line["onPrs"], "#my-prs/ticket/PRJ-2121", "{line}");
        server.stop();
    }

    #[test]
    fn a_question_taken_back_leaves_the_card_and_the_row() {
        let (w, server, _jira) = asking();
        assert_eq!(row(&w, "PRJ-2121")["now"]["label"], "You:");
        let run = say(
            &w,
            (session_name(), "t"),
            &["unask", "PRJ-2121", "answered in its window"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
        let card = groups(&server)["tickets"]["PRJ-2121"]["card"].clone();
        assert_eq!(card["questions"], json!([]), "{card}");
        assert_eq!(row(&w, "PRJ-2121")["now"], serde_json::Value::Null);
        server.stop();
    }

    fn again(w: &World, reply: &str) -> testkit::Run {
        say(
            w,
            (session_name(), "t"),
            &["ask", "PRJ-2121", "--again", reply],
        )
    }

    #[test]
    fn an_answer_that_is_a_question_gets_a_reply_and_the_same_question_opens_again() {
        let (w, server, _jira) = asking();
        answer_card(&w, &server, "Does PRJ-2108 add it?");
        let reply = "Yes, PRJ-2108 adds it; this one reads it";
        let run = again(&w, reply);
        assert_eq!(run.code, 0, "{}", run.err);
        let card = row(&w, "PRJ-2121")["card"].clone();
        assert_eq!(card["questions"][0]["text"], "Which flag name?", "{card}");
        assert_eq!(card["questions"][0]["reply"], reply, "{card}");
        assert!(
            card["owner"].as_str().unwrap_or("").starts_with("You"),
            "the row waits for you again: {card}"
        );
        let id = common::chatworld::open(&server, "Ticket", json!({"key": "PRJ-2121"}));
        let said = common::chatworld::of_kind(&server, &id, "say");
        assert_eq!(said.len(), 1, "{said:?}");
        assert_eq!(said[0]["text"], reply);
        assert_eq!(said[0]["who"], "session");
        answer_card(&w, &server, "Fine, flag it is");
        assert_eq!(row(&w, "PRJ-2121")["card"]["questions"], json!([]));
        let plain = say(
            &w,
            (session_name(), "t"),
            &["ask", "PRJ-2121", "Which name?"],
        );
        assert_eq!(plain.code, 0, "{}", plain.err);
        let card = row(&w, "PRJ-2121")["card"].clone();
        assert!(card["questions"][0]["reply"].is_null(), "{card}");
        server.stop();
    }

    #[test]
    fn ask_again_is_refused_unless_it_comes_right_after_your_answer() {
        let (w, server, _jira) = asking();
        let before = row(&w, "PRJ-2121")["card"].clone();
        let open = again(&w, "x");
        assert_ne!(open.code, 0);
        assert!(open.err.contains("has a question open"), "{}", open.err);
        let never = say(
            &w,
            (session_name(), "t"),
            &["ask", "PRJ-1444", "--again", "x"],
        );
        assert_ne!(never.code, 0);
        assert!(never.err.contains("never asked"), "{}", never.err);
        assert_eq!(row(&w, "PRJ-2121")["card"], before);
        answer_card(&w, &server, "Does PRJ-2108 add it?");
        let stepped = say(&w, (session_name(), "t"), &["step", "PRJ-2121", "plan"]);
        assert_eq!(stepped.code, 0, "{}", stepped.err);
        let late = again(&w, "x");
        assert_ne!(late.code, 0);
        assert!(late.err.contains("a step or a new ask"), "{}", late.err);
        assert_eq!(late.err.trim().lines().count(), 1, "{}", late.err);
        server.stop();
    }

    #[test]
    fn ask_again_refuses_an_empty_reply_and_one_over_2000_characters() {
        let (w, server, _jira) = asking();
        answer_card(&w, &server, "Does PRJ-2108 add it?");
        assert_ne!(again(&w, " ").code, 0);
        let long = again(&w, &"a".repeat(2001));
        assert_ne!(long.code, 0);
        assert!(long.err.contains("1 to 2000"), "{}", long.err);
        let fits = again(&w, &"a".repeat(2000));
        assert_eq!(fits.code, 0, "{}", fits.err);
        server.stop();
    }

    /// A story started (its first subtask's session runs), that session (named) asking under its subtask PRJ-2's key.
    fn story_asking() -> (World, Server, String) {
        let mine = [
            issue(
                "PRJ-1",
                "The story",
                "Story",
                ("To Do", "new"),
                Some("active"),
            ),
            sub("PRJ-2", ("To Do", "new"), "PRJ-1"),
        ];
        let jira = jira_of(&mine);
        let w = world_of(&jira, &[("acme/ops", "ops"), ("acme/orders", "orders")]);
        let _remote = gitworld::remote(&w.s);
        check(&w, T0);
        let server = serve_at(&w, "t", T0);
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-1"}));
        assert_eq!(started["ok"], true, "{started}");
        let session = w
            .sessions()
            .into_iter()
            .find(|one| one["key"] == "PRJ-2")
            .unwrap_or_else(|| panic!("a session on the first subtask: {started}"));
        let name = session["id"].as_str().unwrap().to_string();
        let asked = say(&w, (&name, "t"), &["ask", "PRJ-2", "Which flag name?"]);
        assert_eq!(asked.code, 0, "{}", asked.err);
        (w, server, name)
    }

    #[test]
    fn a_story_session_asks_under_a_subtasks_key_and_the_story_row_shows_it() {
        let (w, server, _session) = story_asking();
        assert_eq!(
            row(&w, "PRJ-1")["stage"]["asks"],
            "Which flag name?",
            "the story's card shows the question its session asked under the subtask's key"
        );
        server.stop();
    }

    #[test]
    fn a_story_whose_subtask_asks_has_a_row_that_says_so() {
        let (w, server, _session) = story_asking();
        let now = &row(&w, "PRJ-1")["now"];
        assert_eq!(now["label"], "You:", "{now}");
        assert_eq!(now["tone"], "you", "{now}");
        assert!(
            now["text"].as_str().unwrap_or("").contains("question"),
            "{now}"
        );
        server.stop();
    }

    #[test]
    fn the_story_card_lists_that_question_under_the_subtasks_key_and_the_answer_reaches_the_story_session(
    ) {
        let (w, server, session) = story_asking();
        let asked = &row(&w, "PRJ-1")["subtasks"][0]["card"]["questions"][0];
        assert_eq!(asked["key"], "PRJ-2", "the card lists {asked}");
        let sent = post(
            &server,
            "/api/tickets/answer",
            &json!({"key": "PRJ-2", "text": "Call it voidFlag"}),
        );
        assert_eq!(sent["ok"], true, "{sent}");
        assert!(
            wait(|| screen(&w, &session).contains("Call it voidFlag")),
            "the story's session never heard it; its screen: {}",
            screen(&w, &session)
        );
        server.stop();
    }
}
mod start {
    //! What a start gives its session (instructions and skills), the row menu "Start in my session", a ticket that left
    //! its sprint and when a session ends after its PR.
    use crate::common;

    use common::jiraworld::{base, issue, page, start, SEARCH};
    use common::ticketworld::{
        check, github, post, prompt, say, serve, setup, setup_with, ticket, world_of, CHECKS, T0,
    };
    use common::{gitworld, wait, World};
    use serde_json::{json, Value};
    use testkit::FakeJira;

    fn skill(w: &World, name: &str) {
        let folder = w.s.home().join(".claude/skills").join(name);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join("SKILL.md"),
            format!("---\nname: {name}\n---\nBe {name}.\n"),
        )
        .unwrap();
    }

    fn skills_path(work: &std::path::Path) -> String {
        work.join("skills.md").display().to_string()
    }

    /// The first prompt of PRJ-2121's plan session, started with these `tickets` settings.
    fn first_prompt(settings: Value) -> String {
        let (w, _jira) = setup_with(
            &[ticket("PRJ-2121", "Add the void flag to orders")],
            settings,
            None,
        );
        let server = serve(&w, "t");
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}));
        assert_eq!(started["ok"], true, "{started}");
        prompt(&w, "t", 0)
    }

    #[test]
    fn the_first_prompt_says_finish_in_jira_only_while_the_switch_is_on() {
        let on = first_prompt(json!({}));
        assert!(on.contains("\nFinish in Jira: on.\n"), "{on}");
        let off = first_prompt(json!({"finish_in_jira": false}));
        assert!(!off.contains("Finish in Jira"), "{off}");
    }

    #[test]
    fn a_start_writes_your_instructions_and_skills_into_the_tickets_folder_and_loads_the_skills() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        skill(&w, "prw-pr-implement");
        skill(&w, "my-style");
        let rules = w.s.state().join("instructions");
        std::fs::create_dir_all(&rules).unwrap();
        std::fs::write(
            rules.join("list.json"),
            r#"{"items": [{"id": 1, "where": "", "kind": "text", "value": "assertj"},
            {"id": 2, "where": "", "kind": "skill", "value": "my-style"},
            {"id": 3, "where": "", "kind": "text", "value": "story-only", "reach": "story"}]}"#,
        )
        .unwrap();
        std::fs::write(rules.join("assertj.md"), "Use AssertJ\n").unwrap();
        std::fs::write(rules.join("story-only.md"), "Ask the story first\n").unwrap();
        let server = serve(&w, "t");
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}));
        assert_eq!(started["ok"], true, "{started}");
        let work = w.s.state().join("tickets/PRJ-2121");
        let args = w.launched("t")["args"].to_string();
        let missing: Vec<&str> = [
            (work.join("instructions.md").is_file(), "instructions.md"),
            (work.join("skills.md").is_file(), "skills.md"),
            (
                args.contains("--append-system-prompt-file"),
                "--append-system-prompt-file",
            ),
        ]
        .iter()
        .filter(|(there, _)| !there)
        .map(|(_, what)| *what)
        .collect();
        assert!(missing.is_empty(), "a start leaves out {missing:?}");
        let read = |name: &str| std::fs::read_to_string(work.join(name)).unwrap();
        let (page, shared, skills) = (
            read("instructions.md"),
            read("instructions-shared.md"),
            read("skills.md"),
        );
        assert!(
            page.contains("1. Every repo: their text\n\nUse AssertJ"),
            "{page}"
        );
        assert!(page.contains("3. Every repo: their text\n\nAsk the story first"));
        assert!(
            shared.contains("Use AssertJ") && !shared.contains("Ask the story first"),
            "the private reviews read no text for the story's session alone: {shared}"
        );
        assert!(
            skills.contains("## Skill: prw-pr-implement")
                && skills.contains("Be prw-pr-implement.")
        );
        assert!(skills.contains("## Skill: my-style") && skills.contains("Be my-style."));
        assert!(
            args.contains(&skills_path(&work)),
            "the launch gives skills.md: {args}"
        );
        server.stop();
    }

    #[test]
    fn an_instruction_whose_file_is_gone_stops_the_start_and_the_row_says_which() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let rules = w.s.state().join("instructions");
        std::fs::create_dir_all(&rules).unwrap();
        std::fs::write(
            rules.join("list.json"),
            r#"{"items": [{"id": 1, "where": "", "kind": "file", "value": "/no/such/rules.md"}]}"#,
        )
        .unwrap();
        let server = serve(&w, "t");
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}));
        assert!(
            started["ok"] == false,
            "the start went on and left the gone file out: {}",
            started["message"]
        );
        assert!(
            started["message"]
                .as_str()
                .unwrap_or("")
                .contains("/no/such/rules.md"),
            "{started}"
        );
        server.stop();
    }

    /// One in-sprint task; Jira's answer for the issue itself has these `fields`.
    fn jira_with_issue(fields: Value) -> FakeJira {
        let mine = [issue(
            "PRJ-2",
            "Add the thing",
            "Task",
            ("In Progress", "indeterminate"),
            Some("active"),
        )];
        let mut routes = base(&mine);
        for _ in 0..CHECKS {
            routes.extend([(SEARCH.into(), page(&mine)), (SEARCH.into(), page(&[]))]);
        }
        routes.push((
            "GET /rest/api/3/issue/PRJ-2".into(),
            json!({"key": "PRJ-2", "fields": fields}).to_string(),
        ));
        start(&routes)
    }

    fn walk(w: &World, events: &[&str]) {
        for event in events {
            let by = if *event == "build_it" {
                "you"
            } else {
                "session:t"
            };
            let words = ["state", "move", "step", "PRJ-2", event, "--by", by];
            let run = w.run(&[], "", &words);
            assert_eq!(run.code, 0, "{event}: {}", run.err);
        }
    }

    #[test]
    fn a_ticket_that_left_its_sprint_stops_the_session_before_the_push() {
        let jira = jira_with_issue(json!({"assignee": {"accountId": "me-id"},
        "status": {"name": "In Progress", "statusCategory": {"key": "indeterminate"}},
        "customfield_10020": [{"id": 42, "name": "Sprint 42", "state": "closed"}]}));
        let w = world_of(&jira, &[("acme/orders", "orders")]);
        let _remote = gitworld::remote(&w.s);
        github(&w, &[]); // no PR, no branch on origin names the ticket
        check(&w, T0);
        let server = serve(&w, "t");
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2"}));
        assert_eq!(started["ok"], true, "{started}");
        walk(&w, &["plan", "written", "build_it", "test"]);
        let refused = say(&w, ("s", "word"), &["step", "PRJ-2", "pr"]);
        assert_eq!(
            refused.code, 3,
            "the ticket is out of Sprint 42 and the session goes on: {} {}",
            refused.out, refused.err
        );
        assert!(refused.err.contains("out of Sprint 42"), "{}", refused.err);
        server.stop();
    }

    /// PRJ-2 with its PR open and its build session running; `settings` are the Tickets settings.
    fn running_at_pr(settings: Value) -> (World, FakeJira, String) {
        // Jira shows it In Progress, as the start left it: a To Do status on a done ticket is a reopen
        let moving = issue(
            "PRJ-2",
            "Add the thing",
            "Story",
            ("In Progress", "indeterminate"),
            Some("active"),
        );
        let (w, jira) = setup_with(&[moving], settings, None);
        github(&w, &[(167, "PRJ-2", "open")]);
        walk(
            &w,
            &["read", "plan", "written", "build_it", "test", "pr_opened"],
        );
        let folder = w.folder("build").display().to_string();
        let id = w.start("b", "build", &["--ticket", "PRJ-2", "--folder", &folder])["id"]
            .as_str()
            .unwrap()
            .to_string();
        check(&w, "2026-11-02T09:01:00Z");
        github(&w, &[(167, "PRJ-2", "merged")]);
        check(&w, "2026-11-02T09:02:00Z");
        (w, jira, id)
    }

    #[test]
    fn a_session_ends_once_its_pr_merged_and_the_stay_open_time_passed() {
        let (w, _jira, id) = running_at_pr(json!({"finish_in_jira": false}));
        check(&w, "2026-11-02T09:31:00Z");
        assert_ne!(w.state_of(&id), "ended", "29 minutes after the merge");
        check(&w, "2026-11-02T09:33:00Z");
        assert!(wait(|| w.state_of(&id) == "ended"), "30 minutes after");
    }

    #[test]
    fn a_session_that_owes_its_delivery_runs_on_after_the_stay_open_time_until_it_says_done() {
        let (w, _jira, id) = running_at_pr(json!({}));
        check(&w, "2026-11-02T09:40:00Z");
        assert_ne!(w.state_of(&id), "ended", "told to finish: it owes done");
        walk(&w, &["delivered"]);
        check(&w, "2026-11-02T09:41:00Z");
        assert!(
            wait(|| w.state_of(&id) == "ended"),
            "done, and the time passed"
        );
    }
}
mod stories {
    //! Where a story's PRs stand and its map, and the key put under "Waiting on" for the session whose ask for a ticket
    //! was made.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::chatworld::{get, jira_with_create, serve_at, story};
    use common::ticketworld::{check, post, say, world_of, T0};
    use common::{wait, World};
    use serde_json::json;
    use testkit::FakeJira;

    fn needed_world() -> (World, FakeJira) {
        let mine = [story("PRJ-2121", "Add the void flag to orders")];
        let jira = jira_with_create(&mine);
        let w = world_of(&jira, &[("acme/orders", "orders")]);
        let _remote = common::gitworld::remote(&w.s);
        check(&w, T0);
        (w, jira)
    }

    #[test]
    fn a_created_ticket_is_told_to_its_session_with_where_to_put_it_in_the_status_comment() {
        let (w, _jira) = needed_world();
        let server = serve_at(&w, "nt", T0);
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}));
        assert_eq!(started["ok"], true, "{started}");
        let session = session_id(Kind::Plan, "PRJ-2121", "orders", "");
        let asked = say(
            &w,
            (session, "nt"),
            &[
                "ticket-needed",
                "PRJ-2121",
                "--what",
                "Add the audit line",
                "--why",
                "Out of scope here",
            ],
        );
        assert_eq!(asked.code, 0, "{}", asked.err);
        let id = asked
            .out
            .split("Its id is ")
            .nth(1)
            .expect("the id")
            .trim_end_matches(['.', '\n'])
            .to_string();
        let opened = post(
            &server,
            "/api/newticket/needed/open",
            &json!({"id": id, "how": "open"}),
        );
        assert_eq!(opened["ok"], true, "{opened}");
        let chat = opened["chat"]["id"].as_str().unwrap().to_string();
        let mine = session_id(Kind::Chat, chat.as_str(), "", "");
        assert!(wait(|| w.session(mine).is_some()), "the chat's session");
        let draft = |words: &[&str]| {
            let mut all = vec!["ticket-draft", chat.as_str()];
            all.extend_from_slice(words);
            let said = say(&w, (mine, "nt"), &all);
            assert_eq!(said.code, 0, "{}", said.err);
        };
        draft(&[
            "set",
            "type=Sub-task",
            "project=PRJ",
            "parent=PRJ-2121",
            "summary=Add the audit line",
        ]);
        draft(&["body", "# Add the audit line\n\nOne paragraph.\n"]);
        let version = get(&server, &format!("/api/newticket/draft?chat={chat}"))["version"].clone();
        let made = post(
            &server,
            "/api/newticket/create",
            &json!({"chat": chat, "version": version}),
        );
        assert_eq!(made["ok"], true, "{made}");
        let screen = || w.s.prw(&["screen", session]).out;
        assert!(
            wait(|| screen().contains("PRJ-2300")),
            "the session is told the key: {}",
            screen()
        );
        assert!(
            screen().contains("Waiting on"),
            "it is told where to put it, but only: {}",
            screen()
        );
        server.stop();
    }
}
mod subtasks {
    //! The order and the turn of a story's subtasks, the questions for others with their copy texts and their list, and
    //! the point "Waits for a decision" on a PR's card.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::chatworld::serve_at;
    use common::jiraworld::issue;
    use common::server::Server;
    use common::ticketworld::{
        check, check_with, github, jira_of, kept, post, say, setup, setup_with, sub, ticket, world,
        T0,
    };
    use common::World;
    use serde_json::{json, Value};
    use testkit::FakeJira;

    fn step(w: &World, key: &str, event: &str) {
        let words = ["state", "move", "step", key, event, "--by", "session:t"];
        let run = w.run(&[], "", &words);
        assert_eq!(run.code, 0, "{event}: {}", run.err);
    }

    fn story() -> Value {
        issue(
            "PRJ-1",
            "The story",
            "Story",
            ("In Progress", "indeterminate"),
            Some("active"),
        )
    }

    fn blocked_by(mut one: Value, by: &str) -> Value {
        one["fields"]["issuelinks"] = json!([{"type": {"inward": "is blocked by", "outward": "blocks"},
        "inwardIssue": {"key": by, "fields": {"status": {"statusCategory": {"key": "indeterminate"}}}}}]);
        one
    }

    fn state_of(w: &World, key: &str) -> String {
        kept(w, key)["state"].as_str().unwrap_or("").to_string()
    }

    #[test]
    fn the_next_subtask_starts_once_the_one_before_has_its_pr_open() {
        let mine = [
            story(),
            sub("PRJ-2", ("In Progress", "indeterminate"), "PRJ-1"),
            sub("PRJ-3", ("To Do", "new"), "PRJ-1"),
        ];
        let jira = jira_of(&mine);
        let w = world(&jira);
        github(&w, &[(167, "PRJ-2", "open")]);
        for event in ["plan", "written", "build_it", "test", "pr_opened"] {
            step(&w, "PRJ-2", event);
        }
        step(&w, "PRJ-3", "wait");
        check(&w, "2026-11-02T09:01:00Z");
        assert_eq!(
            state_of(&w, "PRJ-3"),
            "plan",
            "PRJ-2's PR is open and PRJ-3 still waits for it to merge"
        );
    }

    #[test]
    fn a_waiting_subtask_that_another_needs_goes_before_the_one_that_needs_it() {
        let mine = [
            story(),
            blocked_by(sub("PRJ-3", ("To Do", "new"), "PRJ-1"), "PRJ-4"),
            sub("PRJ-4", ("To Do", "new"), "PRJ-1"),
        ];
        let jira = jira_of(&mine);
        let w = world(&jira);
        github(&w, &[]);
        step(&w, "PRJ-3", "wait");
        step(&w, "PRJ-4", "wait");
        check(&w, "2026-11-02T09:01:00Z");
        let (first, second) = (state_of(&w, "PRJ-3"), state_of(&w, "PRJ-4"));
        assert_eq!(
            (first.as_str(), second.as_str()),
            ("waits", "plan"),
            "PRJ-3 is blocked by PRJ-4, which takes the turn first: PRJ-3 {first}, PRJ-4 {second}"
        );
    }

    fn depends_on(mut one: Value, on: &str) -> Value {
        one["fields"]["issuelinks"] = json!([{"type": {"inward": "is depended on by", "outward": "depends on"},
        "outwardIssue": {"key": on, "fields": {"status": {"statusCategory": {"key": "indeterminate"}}}}}]);
        one
    }

    /// A subtask of the story whose title names the repo, so Plan by itself can start it.
    fn part(key: &str) -> Value {
        let mut one = sub(key, ("To Do", "new"), "PRJ-1");
        one["fields"]["summary"] = json!(format!("Part {key} of orders"));
        one
    }

    /// Plan by itself on, PRJ-3 linked to its sibling PRJ-4 by `link`: the states of PRJ-3 and PRJ-4 after the first
    /// check, then PRJ-3's once PRJ-4's PR is open.
    fn planned_with(link: fn(Value, &str) -> Value) -> ((String, String), String) {
        let mine = [story(), link(part("PRJ-3"), "PRJ-4"), part("PRJ-4")];
        let (w, _jira) = setup_with(&mine, json!({"auto_plan": true, "at_once": 1}), None);
        check_with(&w, "2026-11-02T09:01:00Z", "auto");
        let first = (state_of(&w, "PRJ-3"), state_of(&w, "PRJ-4"));
        github(&w, &[(167, "PRJ-4", "open")]);
        for event in ["plan", "written", "build_it", "test", "pr_opened"] {
            step(&w, "PRJ-4", event);
        }
        check_with(&w, "2026-11-02T09:02:00Z", "auto");
        (first, state_of(&w, "PRJ-3"))
    }

    #[test]
    fn plan_by_itself_holds_a_subtask_a_sibling_blocks_until_the_siblings_pr_is_open() {
        let ((blocked, sibling), then) = planned_with(blocked_by);
        assert_eq!(
            (blocked.as_str(), sibling.as_str()),
            ("waits", "read"),
            "PRJ-4 starts and PRJ-3, blocked by it, waits"
        );
        assert_eq!(then, "plan", "PRJ-4's PR is open: PRJ-3 starts");
    }

    #[test]
    fn a_depends_on_link_orders_two_subtasks_as_is_blocked_by_does() {
        let ((needing, sibling), then) = planned_with(depends_on);
        assert_eq!(
            (needing.as_str(), sibling.as_str()),
            ("waits", "read"),
            "PRJ-4 starts and PRJ-3, which depends on it, waits"
        );
        assert_eq!(then, "plan", "PRJ-4's PR is open: PRJ-3 starts");
    }

    /// A ticket started, its plan session asking a question for the architect, in the old parts.
    fn asked() -> (World, Server, FakeJira) {
        asked_with(
            json!({"title": "Nullable flag", "why": "The ticket does not say.", "case": "An old order has no flag.",
        "rules": [{"name": "Orders rule", "link": "https://docs.example.test/r1", "says": "Flags default to false."}],
        "today": "The flag is a plain boolean.", "choices": ["Nullable", "Default false"],
        "pick": "b", "pickWhy": "it matches the rule.", "checked": "The rules and the code."}),
        )
    }

    /// The same question about a column's length, its parts full of code names.
    fn asked_about_code() -> (World, Server, FakeJira) {
        asked_with(
            json!({"title": "How long is market_type_code?", "why": "The ticket does not say.",
        "case": "Ticket PRJ-77 keeps `order_legs` rows, see https://docs.example.test/a_b first.",
        "rules": [{"name": "Orders rule", "link": "https://docs.example.test/r1", "says": "A code column is VARCHAR(50)."}],
        "today": "The order_legs table has market_type_code as VARCHAR(20).",
        "choices": ["Keep VARCHAR(20)", "Widen market_type_code to VARCHAR(50)"],
        "pick": "b", "pickWhy": "it matches order_legs.", "checked": "The rules and the code."}),
        )
    }

    /// A ticket started, its plan session asking the architect the question `one`.
    fn asked_with(one: Value) -> (World, Server, FakeJira) {
        let (w, jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve_at(&w, "t", T0);
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}));
        assert_eq!(started["ok"], true, "{started}");
        let parts = w.s.home().join("q.json");
        std::fs::write(&parts, one.to_string()).unwrap();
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
        (w, server, jira)
    }

    fn listed(server: &Server) -> Value {
        server
            .get(&format!("/api/tickets?t={}", server.token))
            .json()["questions"][0]
            .clone()
    }

    #[test]
    fn a_question_for_others_has_its_short_copy_for_pasting_anywhere() {
        let (_w, server, _jira) = asked();
        let plain = listed(&server)["copies"]["text"]["plain"].clone();
        let want = "PRJ-2121: Nullable flag\nThe ticket does not say.\nAn old order has no flag.\n\
- Orders rule (https://docs.example.test/r1): Flags default to false.\nToday: The flag is a plain boolean.\n\n\
Which one?\na) Nullable\nb) Default false\nc) Something else\n\nMy pick is b, it matches the rule.";
        assert_eq!(
            plain,
            json!(want),
            "the question as listed: {}",
            listed(&server)
        );
        server.stop();
    }

    #[test]
    fn a_question_for_others_has_its_copy_for_jira_in_wiki_markup() {
        let (_w, server, _jira) = asked();
        let plain = listed(&server)["copies"]["jira"]["plain"].clone();
        let text = plain.as_str().unwrap_or("");
        assert!(
        text.starts_with("*Question for the architect: Nullable flag* ([PRJ-2121|")
            && text.contains("*What the rules say*\n* [Orders rule|https://docs.example.test/r1]: Flags default to false.")
            && text.contains("*Waits on this*\nthe build"),
        "the Jira copy is {plain}"
    );
        server.stop();
    }

    #[test]
    fn the_short_copy_marks_each_code_name_with_backticks_in_plain_text() {
        let (_w, server, _jira) = asked_about_code();
        let plain = listed(&server)["copies"]["text"]["plain"].clone();
        let want = "PRJ-2121: How long is `market_type_code`?\nThe ticket does not say.\n\
Ticket PRJ-77 keeps `order_legs` rows, see https://docs.example.test/a_b first.\n\
- Orders rule (https://docs.example.test/r1): A code column is `VARCHAR(50)`.\n\
Today: The `order_legs` table has `market_type_code` as `VARCHAR(20)`.\n\n\
Which one?\na) Keep `VARCHAR(20)`\nb) Widen `market_type_code` to `VARCHAR(50)`\nc) Something else\n\n\
My pick is b, it matches `order_legs`.";
        assert_eq!(plain, json!(want));
        server.stop();
    }

    #[test]
    fn the_short_copy_marks_each_code_name_as_code_in_rich_text() {
        let (_w, server, _jira) = asked_about_code();
        let html = listed(&server)["copies"]["text"]["html"].clone();
        let text = html.as_str().unwrap_or("");
        let marked = [
            "How long is <code>market_type_code</code>?",
            "keeps <code>order_legs</code> rows, see https://docs.example.test/a_b first.",
            "A code column is <code>VARCHAR(50)</code>.",
            "b) Widen <code>market_type_code</code> to <code>VARCHAR(50)</code><br>",
        ];
        let missing: Vec<&str> = marked
            .into_iter()
            .filter(|one| !text.contains(one))
            .collect();
        assert!(
            missing.is_empty() && !text.contains('`'),
            "the rich text lacks {missing:?}: {text}"
        );
        server.stop();
    }

    #[test]
    fn the_jira_copy_marks_no_code_name() {
        let (_w, server, _jira) = asked_about_code();
        let jira = listed(&server)["copies"]["jira"].clone();
        let (plain, html) = (
            jira["plain"].as_str().unwrap_or(""),
            jira["html"].as_str().unwrap_or(""),
        );
        assert!(
        plain.contains(
            "*What the code does today*\nThe order_legs table has market_type_code as VARCHAR(20)."
        ) && plain.contains("keeps `order_legs` rows")
            && html.contains("The order_legs table has market_type_code as VARCHAR(20).<br>")
            && html.contains("keeps `order_legs` rows")
            && !html.contains("<code>"),
        "the Jira copy is {jira}"
    );
        server.stop();
    }

    #[test]
    fn the_questions_list_gives_each_its_kind_title_and_who_decides() {
        let (_w, server, _jira) = asked();
        let one = listed(&server);
        let got = [
            one["kind"].clone(),
            one["title"].clone(),
            one["role"].clone(),
        ];
        assert_eq!(
            got,
            [json!("blocks"), json!("Nullable flag"), json!("architect")],
            "the list row is {one}"
        );
        server.stop();
    }

    #[test]
    fn a_question_the_session_has_read_the_answer_of_leaves_the_list() {
        let (w, server, _jira) = asked();
        let id = (session_id(Kind::Plan, "PRJ-2121", "orders", ""), "t");
        let answered = post(
            &server,
            "/api/tickets/question",
            &json!({"key": "PRJ-2121", "id": "q1", "text": "Default false", "link": "https://chat.example.test/t/1"}),
        );
        assert_eq!(answered["ok"], true, "{answered}");
        let read = say(&w, id, &["decided", "PRJ-2121", "q1", "read it"]);
        assert_eq!(read.code, 0, "{}", read.err);
        let tab = server
            .get(&format!("/api/tickets?t={}", server.token))
            .json();
        assert_eq!(
            tab["questions"].as_array().map(Vec::len),
            Some(0),
            "the session read the answer and the question is still listed: {}",
            tab["questions"]
        );
        server.stop();
    }

    #[test]
    fn a_prs_card_says_it_waits_for_a_decision_while_a_question_blocks_its_ticket() {
        let (w, server, _jira) = asked();
        github(&w, &[(167, "PRJ-2121", "open")]);
        check(&w, "2026-11-02T09:01:00Z");
        let status = server.api("GET", "/api/status", &json!({})).json();
        let card = status["myPrs"]
            .as_array()
            .and_then(|all| all.iter().find(|one| one["number"] == 167))
            .cloned()
            .expect("a card for #167");
        let missing = card["ready"].to_string();
        assert!(
            missing.contains("Waits for a decision") && missing.contains("the architect"),
            "the card's missing points are {missing}"
        );
        server.stop();
    }
}

mod tickets_assignee {
    //! My tickets reads the assignee, end to end through the check's Jira read against the fake Jira: the search asks for
    //! `assignee`, your issue (the accountId of `/myself`) is yours, another's shows their name, an unassigned one Nobody.
    use crate::common;

    use common::ticketworld::{check, jira_of, row, ticket, world, T0};
    use serde_json::{json, Value};

    fn assigned(key: &str, who: Option<(&str, &str)>) -> Value {
        let mut one = ticket(key, "A story");
        one["fields"]["assignee"] = match who {
            Some((id, name)) => json!({"accountId": id, "displayName": name}),
            None => Value::Null,
        };
        one
    }

    #[test]
    fn the_search_asks_for_the_assignee_and_each_row_is_yours_theirs_or_nobodys() {
        let jira = jira_of(&[
            assigned("PRJ-1", Some(("me-id", "Me"))),
            assigned("PRJ-2", Some(("ann-id", "Ann"))),
            assigned("PRJ-3", None),
        ]);
        let w = world(&jira);
        check(&w, T0);

        let searches: Vec<Value> = jira
            .seen()
            .iter()
            .filter(|one| one.path == "/rest/api/3/search/jql")
            .map(|one| serde_json::from_str(&one.body).unwrap())
            .collect();
        assert!(!searches.is_empty());
        for body in &searches {
            assert!(
                body["fields"]
                    .as_array()
                    .unwrap()
                    .contains(&json!("assignee")),
                "the search names assignee: {body}"
            );
        }

        assert_ne!(row(&w, "PRJ-1")["now"]["kind"], "theirs", "yours");
        let ann = row(&w, "PRJ-2");
        assert_eq!(
            (&ann["now"]["kind"], &ann["now"]["text"]),
            (&json!("theirs"), &json!("Ann"))
        );
        assert_eq!(row(&w, "PRJ-3")["now"]["text"], "Nobody");
    }
}

mod tickets_auto {
    //! Tickets that start and build by themselves, end to end: `prw` run as a program in the sandbox with the fake Jira, the
    //! fake gh, the fake claude and a real git remote. Plan by itself starts the To Do tickets of an active sprint inside the
    //! working hours, as many as Sessions at once allows, never one an open "is blocked by" link holds; Build by itself
    //! builds a ready plan inside the working hours; the card's Fully automatic switch sets Auto-fix and Auto-push of the
    //! ticket's PRs, those open now and those that come.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{answer, node, open_prs_with};
    use common::jiraworld::issue;
    use common::ticketworld::{
        check_with, github, kept, post, save_tickets, say, serve, setup_with, ticket,
    };
    use serde_json::{json, Value};

    const IN: &str = "2026-11-02T09:01:00Z";
    const NIGHT: &str = "2026-11-02T22:30:00Z";

    fn blocked(key: &str, title: &str, by: &str) -> Value {
        let mut one = ticket(key, title);
        one["fields"]["issuelinks"] = json!([{"type": {"inward": "is blocked by", "outward": "blocks"},
        "inwardIssue": {"key": by, "fields": {"status": {"statusCategory": {"key": "indeterminate"}}}}}]);
        one
    }

    fn tickets() -> Vec<Value> {
        vec![
            ticket("PRJ-10", "Add the void flag to orders"),
            ticket("PRJ-11", "Add the audit line to orders"),
            blocked("PRJ-12", "Add the export to orders", "PRJ-9"),
            issue(
                "PRJ-13",
                "Already moving, orders",
                "Story",
                ("In Progress", "indeterminate"),
                Some("active"),
            ),
        ]
    }

    fn state_of(w: &common::World, key: &str) -> String {
        kept(w, key)["state"].as_str().unwrap_or("").to_string()
    }

    #[test]
    fn plan_by_itself_starts_to_do_tickets_inside_the_working_hours_up_to_sessions_at_once() {
        let (w, _jira) = setup_with(
            &tickets(),
            json!({"auto_plan": true, "at_once": 1}),
            Some(json!({"on": true, "from": "08:00", "to": "19:00"})),
        );

        // outside the working hours nothing starts
        check_with(&w, NIGHT, "auto");
        assert_eq!(state_of(&w, "PRJ-10"), "");

        // inside: the first To Do ticket in Jira's rank starts; the second waits for room; the blocked one and the one
        // already in progress are left alone
        check_with(&w, IN, "auto");
        assert_eq!(state_of(&w, "PRJ-10"), "read");
        assert!(
            w.session(session_id(Kind::Plan, "PRJ-10", "orders", ""))
                .is_some(),
            "its plan session"
        );
        for key in ["PRJ-11", "PRJ-12", "PRJ-13"] {
            assert_eq!(state_of(&w, key), "", "{key}");
        }
        check_with(&w, "2026-11-02T09:02:00Z", "auto");
        assert_eq!(state_of(&w, "PRJ-11"), "", "no room: Sessions at once is 1");

        // its PR is open: the session no longer counts, the next one starts
        let id = (session_id(Kind::Plan, "PRJ-10", "orders", ""), "auto");
        for word in ["plan", "planned", "build", "test", "pr"] {
            let words = ["step", "PRJ-10", word];
            if word == "build" {
                let _ = post_build(&w);
                continue;
            }
            if word == "pr" {
                // `step pr` is refused with no PR open: the PR itself is not this test's business
                let run = w.run(
                    &[],
                    "",
                    &[
                        "state",
                        "move",
                        "step",
                        "PRJ-10",
                        "pr_opened",
                        "--by",
                        "session:auto",
                    ],
                );
                assert_eq!(run.code, 0, "{}", run.err);
                continue;
            }
            assert_eq!(say(&w, id, &words).code, 0, "{word}");
        }
        check_with(&w, "2026-11-02T09:03:00Z", "auto");
        assert_eq!(state_of(&w, "PRJ-11"), "read");
        assert_eq!(state_of(&w, "PRJ-12"), "", "an open link still blocks it");
    }

    /// Build it as you press it, for the walk above.
    fn post_build(w: &common::World) -> Value {
        let run = w.run(
            &[],
            "",
            &["state", "move", "step", "PRJ-10", "build_it", "--by", "you"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
        Value::Null
    }

    #[test]
    fn build_by_itself_builds_a_ready_plan_inside_the_working_hours_only() {
        let (w, _jira) = setup_with(
            &[ticket("PRJ-10", "Add the void flag to orders")],
            json!({"auto_build": true}),
            Some(json!({"on": true, "from": "08:00", "to": "19:00"})),
        );
        let server = serve(&w, "build");
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-10"}));
        assert_eq!(started["ok"], true, "{started}");
        let id = (session_id(Kind::Plan, "PRJ-10", "orders", ""), "build");
        for word in ["plan", "planned"] {
            assert_eq!(say(&w, id, &["step", "PRJ-10", word]).code, 0);
        }
        check_with(&w, NIGHT, "later");
        assert_eq!(
            state_of(&w, "PRJ-10"),
            "plan_ready",
            "it waits for the hours"
        );

        check_with(&w, IN, "later");
        assert_eq!(state_of(&w, "PRJ-10"), "build");
        assert!(
            common::wait(|| common::ticketworld::sent(&w, "later", "Build it").len() == 1),
            "the same conversation goes on"
        );
        check_with(&w, "2026-11-02T09:02:00Z", "later");
        assert_eq!(
            common::ticketworld::sent(&w, "later", "Build it").len(),
            1,
            "once"
        );
        server.stop();
    }

    #[test]
    fn the_cards_fully_automatic_switch_sets_auto_fix_and_auto_push_of_its_prs() {
        let (w, _jira) = setup_with(
            &[
                ticket("PRJ-10", "Add the void flag to orders"),
                ticket("PRJ-11", "Add the audit line to orders"),
            ],
            json!({}),
            None,
        );
        let server = serve(&w, "switch");
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        let on = |pr: &str, name: &str| -> Option<i64> {
            db.query_row(
                "SELECT value FROM switches WHERE key = ?1 AND name = ?2",
                [pr, name],
                |row| row.get(0),
            )
            .ok()
        };
        let refused = post(
            &server,
            "/api/tickets/auto",
            &json!({"key": "PRJ-10", "on": false}),
        );
        assert_eq!(
            refused["ok"], false,
            "no session of PR Watch's is on it: {refused}"
        );

        // started with Fully automatic off: its PR comes with both switches off
        let started = post(
            &server,
            "/api/tickets/start",
            &json!({"key": "PRJ-10", "full": false}),
        );
        assert_eq!(started["ok"], true, "{started}");
        github(&w, &[(167, "PRJ-10", "open")]);
        check_with(&w, IN, "switch");
        assert_eq!(on("orders#167", "auto_fix"), Some(0));
        assert_eq!(on("orders#167", "auto_push"), Some(0));

        // the card's switch turns them on for its open PRs, and off again
        let flipped = post(
            &server,
            "/api/tickets/auto",
            &json!({"key": "PRJ-10", "on": true}),
        );
        assert_eq!(flipped["ok"], true, "{flipped}");
        assert_eq!(on("orders#167", "auto_fix"), Some(1));
        assert_eq!(on("orders#167", "auto_push"), Some(1));
        post(
            &server,
            "/api/tickets/auto",
            &json!({"key": "PRJ-10", "on": false}),
        );
        check_with(&w, "2026-11-02T09:02:00Z", "switch");
        assert_eq!(
            on("orders#167", "auto_fix"),
            Some(0),
            "a check does not set it again"
        );
        server.stop();
    }

    fn switch_of(w: &common::World, pr: &str, name: &str) -> Option<i64> {
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        db.query_row(
            "SELECT value FROM switches WHERE key = ?1 AND name = ?2",
            [pr, name],
            |row| row.get(0),
        )
        .ok()
    }

    #[test]
    fn a_ticket_follows_the_top_fully_automatic_switch_until_its_own_choice_is_set() {
        let (w, jira) = setup_with(
            &[
                ticket("PRJ-10", "Add the void flag to orders"),
                ticket("PRJ-11", "Add the audit line to orders"),
                ticket("PRJ-12", "Add the export to orders"),
            ],
            json!({"auto_full": true}),
            None,
        );
        let server = serve(&w, "top");
        // PRJ-10 follows the switch (on); PRJ-11 is set off by hand in Start's dialog; PRJ-12 follows too
        for body in [
            json!({"key": "PRJ-10"}),
            json!({"key": "PRJ-11", "full": false}),
            json!({"key": "PRJ-12", "full": true}), // like the switch: it follows
        ] {
            let started = post(&server, "/api/tickets/start", &body);
            assert_eq!(started["ok"], true, "{started}");
        }
        github(
            &w,
            &[
                (10, "PRJ-10", "open"),
                (11, "PRJ-11", "open"),
                (12, "PRJ-12", "open"),
            ],
        );
        check_with(&w, IN, "top");
        for (pr, want) in [("orders#10", 1), ("orders#11", 0), ("orders#12", 1)] {
            for name in ["auto_fix", "auto_push"] {
                assert_eq!(switch_of(&w, pr, name), Some(want), "{pr} {name}");
            }
        }

        // the top switch off, then on: only the tickets that follow it (PRJ-10, PRJ-12) and their open PRs change
        for (top, at, want) in [
            (false, "2026-11-02T09:02:00Z", 0),
            (true, "2026-11-02T09:03:00Z", 1),
        ] {
            save_tickets(&w, &jira, json!({"auto_full": top}), None);
            check_with(&w, at, "top");
            for (pr, want) in [("orders#10", want), ("orders#11", 0), ("orders#12", want)] {
                assert_eq!(
                    switch_of(&w, pr, "auto_fix"),
                    Some(want),
                    "{pr} with the switch {top}"
                );
            }
        }
        server.stop();
    }

    #[test]
    fn a_ticket_follows_the_top_switch_when_it_is_off_too() {
        let (w, _jira) = setup_with(
            &[ticket("PRJ-10", "Add the void flag to orders")],
            json!({"auto_full": false}),
            None,
        );
        let server = serve(&w, "topoff");
        post(&server, "/api/tickets/start", &json!({"key": "PRJ-10"}));
        github(&w, &[(10, "PRJ-10", "open")]);
        check_with(&w, IN, "topoff");
        assert_eq!(switch_of(&w, "orders#10", "auto_fix"), Some(0));
        assert_eq!(switch_of(&w, "orders#10", "auto_push"), Some(0));
        server.stop();
    }

    fn progressing(key: &str) -> Value {
        issue(
            key,
            &format!("Working on orders {key}"),
            "Story",
            ("In Progress", "indeterminate"),
            Some("active"),
        )
    }

    /// What origin says of the branches that name `key`.
    fn branches(key: &str, names: &[&str]) -> Value {
        let nodes: Vec<Value> = names.iter().map(|name| json!({"name": name})).collect();
        answer(
            &["api", "graphql"],
            &[&format!("key={key}")],
            json!({"data": {"repository": {"refs": {"nodes": nodes}}}}).to_string(),
        )
    }

    #[test]
    fn plan_by_itself_also_starts_an_in_progress_ticket_with_nothing_on_it() {
        let (w, jira) = setup_with(
            &[
                progressing("PRJ-20"),
                progressing("PRJ-21"),
                progressing("PRJ-22"),
                progressing("PRJ-23"),
            ],
            json!({}),
            None,
        );
        // PRJ-22 has a PR of yours; PRJ-21 a branch on origin that names it (PRJ-23's is "PRJ-230": another ticket's)
        open_prs_with(
            &w.s,
            &[(22, node(22, "me", "PRJ-22 Do the thing", json!({})))],
            vec![
                branches("PRJ-21", &["feature/prj-21-void"]),
                branches("PRJ-23", &["PRJ-230-other"]),
                branches("PRJ-20", &[]),
            ],
        );
        check_with(&w, IN, "idle");
        save_tickets(&w, &jira, json!({"auto_plan": true, "at_once": 4}), None);
        check_with(&w, "2026-11-02T09:02:00Z", "idle");
        assert_eq!(state_of(&w, "PRJ-20"), "read", "nothing on it");
        assert_eq!(state_of(&w, "PRJ-23"), "read", "a branch of another ticket");
        assert_eq!(state_of(&w, "PRJ-21"), "", "a branch on origin names it");
        assert_eq!(state_of(&w, "PRJ-22"), "", "a PR of yours");
        assert!(
            common::wait(|| common::ticketworld::sent(&w, "idle", "Ticket PRJ-20").len() == 1),
            "its plan session heard the ticket"
        );
        // a second check starts nothing twice
        check_with(&w, "2026-11-02T09:03:00Z", "idle");
        assert_eq!(
            common::ticketworld::sent(&w, "idle", "Ticket PRJ-20").len(),
            1
        );
    }

    #[test]
    fn a_ticket_with_a_pr_in_any_state_is_skipped_by_plan_by_itself_and_refused_by_start_with_the_pr_named(
    ) {
        let (w, jira) = setup_with(
            &[
                ticket("PRJ-30", "Merged one"),
                ticket("PRJ-31", "Closed one"),
                ticket("PRJ-32", "Open one"),
                ticket("PRJ-33", "Free one"),
            ],
            json!({}),
            None,
        );
        github(
            &w,
            &[
                (30, "PRJ-30", "merged"),
                (31, "PRJ-31", "closed"),
                (32, "PRJ-32", "open"),
            ],
        );
        check_with(&w, IN, "anystate");
        save_tickets(&w, &jira, json!({"auto_plan": true, "at_once": 4}), None);
        check_with(&w, "2026-11-02T09:02:00Z", "anystate");
        for key in ["PRJ-30", "PRJ-31", "PRJ-32"] {
            assert_eq!(state_of(&w, key), "", "{key}: Plan by itself leaves it");
        }
        assert_eq!(state_of(&w, "PRJ-33"), "read", "no PR: started");

        let server = serve(&w, "anystate");
        for key in ["PRJ-30", "PRJ-31", "PRJ-32"] {
            let refused = post(&server, "/api/tickets/start", &json!({"key": key}));
            assert_eq!(refused["ok"], false, "{key}: {refused}");
            let message = refused["message"].as_str().unwrap_or("");
            assert!(
                message.starts_with(&format!("{key} already has a PR: ")),
                "{key} names its PR: {refused}"
            );
            assert_eq!(state_of(&w, key), "", "{key}: Start leaves it");
        }
        server.stop();
    }
}

mod tickets_branch_errors {
    //! A repo whose branches on origin cannot be read is in the Errors panel, with the repo named, until a later check
    //! reads it; the branches it had are kept meanwhile.
    use crate::common;

    use common::ghworld::{answer, open_prs_with};
    use common::ticketworld::{check, row, setup, ticket};
    use serde_json::{json, Value};

    fn refs(names: &[&str]) -> String {
        json!({"data": {"repository": {"refs": {"nodes": names.iter().map(|name| json!({"name": name})).collect::<Vec<_>>(),
        "pageInfo": {"hasNextPage": false, "endCursor": null}}}}})
    .to_string()
    }

    fn world(w: &common::World, ops: Value) {
        open_prs_with(
            &w.s,
            &[] as &[(u32, Value)],
            vec![
                answer(
                    &["api", "graphql"],
                    &["name=orders", "refPrefix"],
                    refs(&["feature/prj-2-void"]),
                ),
                ops,
            ],
        );
    }

    fn listed(w: &common::World) -> Vec<Value> {
        w.s.prw(&["errors", "--json"]).json()["errors"]
            .as_array()
            .cloned()
            .unwrap_or_default()
    }

    #[test]
    fn a_repo_whose_branches_cannot_be_read_is_in_errors_until_a_check_reads_it() {
        let (w, _jira) = setup(&[ticket("PRJ-2", "Working on orders")]);
        let broken = json!({"args": ["api", "graphql"], "has": ["name=ops", "refPrefix"], "stdout": "",
        "stderr": "HTTP 502", "code": 1});
        world(&w, broken);
        check(&w, "2026-11-02T09:10:00Z");
        let errors = listed(&w);
        let ours: Vec<&Value> = errors
            .iter()
            .filter(|one| {
                one["message"]
                    .as_str()
                    .is_some_and(|text| text.contains("ops: its branches on origin cannot be read"))
            })
            .collect();
        assert_eq!(ours.len(), 1, "{errors:?}");
        assert!(ours[0]["recovered_at"].is_null(), "{ours:?}");
        assert_eq!(
            row(&w, "PRJ-2")["now"]["text"],
            "Branch feature/prj-2-void on origin",
            "orders was read"
        );

        world(
            &w,
            answer(&["api", "graphql"], &["name=ops", "refPrefix"], refs(&[])),
        );
        check(&w, "2026-11-02T09:11:00Z");
        let errors = listed(&w);
        assert!(
            !errors
                .iter()
                .any(|one| one.to_string().contains("ops: its branches")),
            "fixed: gone from the panel: {errors:?}"
        );
    }
}

mod tickets_choose {
    //! A ticket's card, end to end: the question dialog Claude Code opens in the session's window (read from its transcript)
    //! is answered by a click on a choice, which presses the keys a person would; and a question that names a draft lists
    //! the draft on the card, cut to its file name.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ticketworld::{post, row, say, serve, setup, ticket};
    use serde_json::{json, Value};

    const KEY: &str = "PRJ-2121";
    fn the_id() -> &'static str {
        session_id(Kind::Plan, "PRJ-2121", "orders", "")
    }

    fn asking(id: &str, multi: bool) -> String {
        json!({"type": "assistant", "message": {"content": [{"type": "tool_use", "id": id, "name": "AskUserQuestion",
        "input": {"questions": [{"question": "Which branch should the PR target?", "header": "Base",
            "multiSelect": multi, "options": [{"label": "main"}, {"label": "release/2.4"}]}]}}]}})
    .to_string()
    }

    fn answered(id: &str) -> String {
        json!({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": id, "content": "main"}]}})
        .to_string()
    }

    fn choice(id: &str, question: u32, choice: Value) -> Value {
        json!({"key": KEY, "id": id, "question": question, "choice": choice})
    }

    #[test]
    fn a_click_on_a_choice_of_the_dialog_presses_its_keys_in_the_window() {
        let (w, _jira) = setup(&[ticket(KEY, "Add the void flag to orders")]);
        let server = serve(&w, "choose");
        let started = post(&server, "/api/tickets/start", &json!({"key": KEY}));
        assert_eq!(started["ok"], true, "{started}");
        let claude = w.session(the_id()).unwrap()["claude"]
            .as_str()
            .unwrap()
            .to_string();
        let folder = w.s.home().join(".claude/projects/acme");
        std::fs::create_dir_all(&folder).unwrap();
        let log = folder.join(format!("{claude}.jsonl"));
        let typed = || std::fs::read_to_string(w.log("choose")).unwrap_or_default();

        // no dialog open: the card has none, and a click is refused
        assert_eq!(row(&w, KEY)["card"]["dialog"], json!(null));
        let none = post(
            &server,
            "/api/tickets/choose",
            &choice("toolu_1", 0, json!(1)),
        );
        assert_eq!(none["ok"], false, "{none}");

        // the dialog opens: the card holds its question and choices
        std::fs::write(&log, asking("toolu_1", false) + "\n").unwrap();
        let dialog = row(&w, KEY)["card"]["dialog"].clone();
        assert_eq!(dialog["id"], "toolu_1", "{dialog}");
        assert_eq!(dialog["text"], "Which branch should the PR target?");
        assert_eq!(dialog["choices"], json!(["main", "release/2.4"]));
        assert_eq!((&dialog["n"], &dialog["of"]), (&json!(0), &json!(1)));
        assert_eq!(dialog["multi"], false);

        // refused, and nothing is pressed: another dialog, a choice that is not there, a choice that is no number
        for body in [
            choice("toolu_9", 0, json!(1)),
            choice("toolu_1", 3, json!(1)),
            choice("toolu_1", 0, json!(2)),
            choice("toolu_1", 0, json!("1")),
        ] {
            let refused = post(&server, "/api/tickets/choose", &body);
            assert_eq!(refused["ok"], false, "{body}: {refused}");
        }
        assert!(typed().is_empty(), "{:?}", typed());

        // the second choice: Down, then Enter
        let sent = post(
            &server,
            "/api/tickets/choose",
            &choice("toolu_1", 0, json!(1)),
        );
        assert_eq!(sent["ok"], true, "{sent}");
        assert!(
            common::wait(|| typed().contains("\u{1b}[B")),
            "{:?}",
            typed()
        );
        // answered in the window at once: the same click again is refused until the dialog is answered there
        assert_eq!(row(&w, KEY)["card"]["dialog"], json!(null));
        let again = post(
            &server,
            "/api/tickets/choose",
            &choice("toolu_1", 0, json!(0)),
        );
        assert_eq!(again["ok"], false, "{again}");

        // a dialog of several choices is answered in its window
        let lines = [
            asking("toolu_1", false),
            answered("toolu_1"),
            asking("toolu_2", true),
        ];
        std::fs::write(&log, lines.join("\n") + "\n").unwrap();
        assert_eq!(row(&w, KEY)["card"]["dialog"]["multi"], true);
        let several = post(
            &server,
            "/api/tickets/choose",
            &choice("toolu_2", 0, json!(0)),
        );
        assert_eq!(several["ok"], false, "{several}");
        assert!(several["message"].as_str().unwrap().contains("window"));
        server.stop();
    }

    #[test]
    fn a_question_that_names_a_draft_lists_it_by_its_file_name() {
        let (w, _jira) = setup(&[ticket(KEY, "Add the void flag to orders")]);
        let server = serve(&w, "drafts");
        let started = post(&server, "/api/tickets/start", &json!({"key": KEY}));
        assert_eq!(started["ok"], true, "{started}");
        let folder = w.s.state().join("tickets").join(KEY);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("notes.md"), "my notes\n").unwrap();
        let path = folder.join("jira-comment-PRJ-2121.md");
        let text = format!(
            "I wrote {} for the other team and read notes.md and README.md: post it?",
            path.display()
        );
        let asked = say(&w, (the_id(), "drafts"), &["ask", KEY, &text]);
        assert_eq!(asked.code, 0, "{}", asked.err);

        let question = row(&w, KEY)["card"]["questions"][0].clone();
        assert_eq!(question["key"], KEY, "{question}");
        assert_eq!(question["answer"], json!(null));
        assert_eq!(
        question["text"],
        "I wrote jira-comment-PRJ-2121.md for the other team and read notes.md and README.md: post it?"
    );
        // the comment's draft and the ticket's own notes; a README of a repo is none
        assert_eq!(
            question["drafts"],
            json!([{"key": KEY, "name": "jira-comment-PRJ-2121.md"}, {"key": KEY, "name": "notes.md"}])
        );

        // a question with no draft has no list
        let plain = say(
            &w,
            (the_id(), "drafts"),
            &["unask", KEY, "answered elsewhere"],
        );
        assert_eq!(plain.code, 0, "{}", plain.err);
        let asked = say(
            &w,
            (the_id(), "drafts"),
            &["ask", KEY, "Use the main branch?"],
        );
        assert_eq!(asked.code, 0, "{}", asked.err);
        let question = row(&w, KEY)["card"]["questions"][0].clone();
        assert_eq!(question["drafts"], json!(null), "{question}");
        server.stop();
    }

    #[test]
    fn a_round_that_names_a_draft_lists_it_under_its_question() {
        let (w, _jira) = setup(&[ticket(KEY, "Add the void flag to orders")]);
        let server = serve(&w, "rounddrafts");
        let started = post(&server, "/api/tickets/start", &json!({"key": KEY}));
        assert_eq!(started["ok"], true, "{started}");
        let draft = json!({"key": KEY, "name": "jira-comment-ABC-9.md"});

        // one question with a recommended answer is a round: the draft by its name, never its path
        let folder = w.s.state().join("tickets").join(KEY);
        let text = format!("Post {}?", folder.join("jira-comment-ABC-9.md").display());
        let asked = say(
            &w,
            (the_id(), "rounddrafts"),
            &["ask", KEY, &text, "--recommended", "Yes"],
        );
        assert_eq!(asked.code, 0, "{}", asked.err);
        let question = row(&w, KEY)["card"]["questions"][0].clone();
        assert_eq!(
            question["text"], "Post jira-comment-ABC-9.md?",
            "{question}"
        );
        assert_eq!(question["drafts"], json!([draft]), "{question}");
        assert_eq!(question["round"][0]["text"], "Post jira-comment-ABC-9.md?");
        assert_eq!(question["round"][0]["drafts"], json!([draft]));

        // a round of two questions lists each draft once, under the first question that names it
        let gone = say(
            &w,
            (the_id(), "rounddrafts"),
            &["unask", KEY, "asked again"],
        );
        assert_eq!(gone.code, 0, "{}", gone.err);
        let asked = say(
            &w,
            (the_id(), "rounddrafts"),
            &[
                "ask",
                KEY,
                "Post jira-comment-ABC-9.md?",
                "--recommended",
                "Yes",
                "Is jira-comment-ABC-9.md short enough, and jira-comment-ABC-10.md?",
            ],
        );
        assert_eq!(asked.code, 0, "{}", asked.err);
        let question = row(&w, KEY)["card"]["questions"][0].clone();
        let other = json!({"key": KEY, "name": "jira-comment-ABC-10.md"});
        assert_eq!(question["drafts"], json!([draft, other]), "{question}");
        assert_eq!(question["round"][0]["drafts"], json!([draft]));
        assert_eq!(question["round"][1]["drafts"], json!([other]));
        server.stop();
    }
}

mod tickets_done_from_any_step {
    //! A ticket goes to Done when Jira shows a Done status, from any step (dev/specs/ticket-states.md, state 12): a
    //! working step, a waiting step, Not yours and a parked row, each from a check's picture. Nothing is written to Jira.
    use crate::common;

    use common::jiraworld::issue;
    use common::ticketworld::{check, jira_of, kept, world};
    use common::World;
    use serde_json::Value;

    const DONE: (&str, &str) = ("Done", "done");
    const OPEN: (&str, &str) = ("In Progress", "indeterminate");

    fn story(key: &str, status: (&str, &str)) -> Value {
        issue(key, "A story", "Story", status, Some("active"))
    }

    /// `key` walks `events`, each by the word that may say it.
    fn walk(w: &World, key: &str, events: &[&str]) {
        for event in events {
            let by = match *event {
                "claimed" | "build_it" => "you",
                _ => "session:t",
            };
            let run = w.run(&[], "", &["state", "move", "step", key, event, "--by", by]);
            assert_eq!(run.code, 0, "{key} {event}: {}", run.err);
        }
    }

    fn step_of(w: &World, key: &str) -> String {
        kept(w, key)["state"].as_str().unwrap_or("").to_string()
    }

    #[test]
    fn jira_done_ends_a_ticket_at_every_kind_of_step() {
        let mine = [
            story("PRJ-1", DONE),
            story("PRJ-2", DONE),
            story("PRJ-3", DONE),
            story("PRJ-4", DONE),
            story("PRJ-5", DONE),
            story("PRJ-6", OPEN),
        ];
        let jira = jira_of(&mine);
        let w = world(&jira);
        walk(
            &w,
            "PRJ-1",
            &["read", "plan", "written", "build_it", "test"],
        );
        walk(&w, "PRJ-2", &["wait"]);
        walk(&w, "PRJ-3", &["plan", "claimed"]);
        walk(&w, "PRJ-4", &["plan"]);
        let refused = w.run(
            &[],
            "",
            &[
                "state",
                "move",
                "step",
                "PRJ-4",
                "pr_opened",
                "--by",
                "session:t",
            ],
        );
        assert_eq!(refused.code, 1, "the bad move parks the row");
        assert_eq!(kept(&w, "PRJ-4")["parked"], true);
        walk(
            &w,
            "PRJ-5",
            &[
                "plan",
                "written",
                "build_it",
                "test",
                "pr_opened",
                "merged",
                "delivered",
            ],
        );
        walk(&w, "PRJ-6", &["plan"]);
        let before = jira.writes().len();
        check(&w, "2026-11-06T09:00:00Z");
        for key in ["PRJ-1", "PRJ-2", "PRJ-3", "PRJ-4", "PRJ-5"] {
            assert_eq!(step_of(&w, key), "done", "{key}");
        }
        assert_eq!(kept(&w, "PRJ-4")["parked"], false, "a move clears the mark");
        // Jira is not Done: it does not end. Its plan step has no session, so the read at its limit stops it.
        assert_eq!(step_of(&w, "PRJ-6"), "stopped", "Jira is not Done");
        assert_eq!(jira.writes().len(), before, "nothing is written to Jira");
    }
}

mod tickets_ended {
    //! A ticket whose session ended with no Stop of yours (dev/specs/ticket-states.md, side state Ended), end to end with
    //! the fake Jira and claude: the check starts the session again once (Plan on); after a second end the row says "Its
    //! session ended", goes amber with one record in Errors, and offers Resume, which takes the same conversation up again.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ticketworld::{check_with, post, row, say, serve, setup_with, ticket};
    use common::wait;
    use serde_json::{json, Value};
    use testkit::FakeJira;

    const KEY: &str = "PRJ-1849";
    fn the_id() -> (&'static str, &'static str) {
        (session_id(Kind::Plan, "PRJ-1849", "orders", ""), "ended")
    }
    const AT: &str = "2026-11-02T09:01:00Z";
    const LATER: &str = "2026-11-02T09:06:00Z";

    fn resume() -> Value {
        json!({"label": "Resume", "act": "start", "primary": false})
    }

    /// A ticket started by hand (Plan is on, so the check may start sessions again), planning.
    fn planning() -> (common::World, common::server::Server, FakeJira) {
        planning_with(&[])
    }

    /// `planning`, its server and the programs it starts with `more` in their environment.
    fn planning_with(more: &[(&str, &str)]) -> (common::World, common::server::Server, FakeJira) {
        let (w, jira) = setup_with(
            &[ticket(KEY, "Add the void flag to orders")],
            json!({"auto_plan": true}),
            None,
        );
        let (args, log) = (w.log(&format!("{}-args", the_id().1)), w.log(the_id().1));
        let env = [&common::tag_env(&args, &log)[..], more].concat();
        let server = common::server::Server::start(&w.s, &env);
        assert_eq!(
            post(&server, "/api/tickets/start", &json!({"key": KEY}))["ok"],
            true
        );
        w.launches(the_id().1, 1);
        assert_eq!(say(&w, the_id(), &["step", KEY, "plan"]).code, 0);
        (w, server, jira)
    }

    /// The program of the session quits and its host is gone; no word of it reaches prw.
    fn vanishes(w: &common::World) {
        w.s.prw(&["send", the_id().0, "quit"]);
        assert!(wait(|| w
            .sessions()
            .iter()
            .all(|one| one["id"] != the_id().0)));
    }

    fn errors(w: &common::World) -> Vec<Value> {
        w.s.prw(&["errors", "--json"]).json()["errors"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|one| one["message"].as_str().unwrap().contains(KEY))
            .cloned()
            .collect()
    }

    #[test]
    fn a_session_that_ended_with_no_stop_is_started_again_once_and_the_second_end_is_yours() {
        let (w, server, _jira) = planning();
        let claude = w.session(the_id().0).unwrap()["claude"]
            .as_str()
            .unwrap()
            .to_string();

        w.plant_log(&claude, &[]);
        // the first end: the check starts it again, with the same conversation, and the row says nothing is wrong
        vanishes(&w);
        check_with(&w, AT, the_id().1);
        assert!(
            wait(|| w.state_of(the_id().0) == "working"),
            "started again"
        );
        let again = w.launches(the_id().1, 2).remove(1);
        assert_eq!(
            common::flag(again["args"].as_array().unwrap(), "--resume"),
            claude
        );
        assert_eq!(row(&w, KEY)["now"], Value::Null);
        assert_eq!(row(&w, KEY)["button"], Value::Null);

        // the second end: no third start; the row says it, amber, with Resume; one record, however many checks
        vanishes(&w);
        check_with(&w, LATER, the_id().1);
        check_with(&w, "2026-11-02T09:11:00Z", the_id().1);
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert_eq!(w.state_of(the_id().0), "ended", "not started a third time");
        let drawn = row(&w, KEY);
        assert_eq!(drawn["now"]["text"], "Its session ended");
        assert_eq!(drawn["now"]["tone"], "you");
        assert_eq!(drawn["button"], resume());
        assert_eq!(errors(&w).len(), 1, "{:?}", errors(&w));
        assert_eq!(errors(&w)[0]["count"], 1);

        // Resume takes the same conversation up again; the record clears at the next check
        let pressed = post(&server, "/api/tickets/start", &json!({"key": KEY}));
        assert_eq!(pressed["ok"], true, "{pressed}");
        assert!(wait(|| w.state_of(the_id().0) == "working"), "resumed");
        let third = w.launches(the_id().1, 3).remove(2);
        assert_eq!(
            common::flag(third["args"].as_array().unwrap(), "--resume"),
            claude
        );
        check_with(&w, "2026-11-02T09:16:00Z", the_id().1);
        assert_eq!(row(&w, KEY)["now"], Value::Null);
        assert_eq!(errors(&w).len(), 0, "recovered");
        server.stop();
    }

    #[test]
    fn a_session_closed_in_starting_starts_again_once_with_its_first_prompt() {
        // its server on the tests' clock too, and a dialog holds every start before its first prompt
        let (w, server, _jira) = planning_with(&[
            ("FAKE_TTY_HELD", the_id().0),
            ("PRW_NOW", common::ticketworld::T0),
        ]);
        assert_eq!(
            w.state_of(the_id().0),
            "starting",
            "held before its first prompt"
        );
        let claude = w.session(the_id().0).unwrap()["claude"]
            .as_str()
            .unwrap()
            .to_string();
        w.plant_log(&claude, &[]);
        // a check at `now`, whose own start is held by a dialog too
        let held_check = |now: &str| {
            *w.now.borrow_mut() = now.into();
            let (args, log) = (w.log(&format!("{}-args", the_id().1)), w.log(the_id().1));
            let env = [
                &common::tag_env(&args, &log)[..],
                &[("FAKE_TTY_HELD", the_id().0)],
            ]
            .concat();
            let run = w.run(&env, "", &["check", "--once", "--json"]);
            assert_eq!(run.code, 0, "{}", run.err);
        };

        // 11 awake minutes in Starting: closed, then started again with its own first prompt, not `GO_ON`
        held_check("2026-11-02T09:11:00Z");
        assert_eq!(w.state_of(the_id().0), "starting", "held again");
        let again = w.launches(the_id().1, 2).remove(1);
        let args = again["args"].as_array().unwrap();
        assert_eq!(common::flag(args, "--resume"), claude, "{args:?}");
        let heard = args.last().unwrap().as_str().unwrap();
        assert!(heard.contains("The ticket's folder ("), "{heard}");
        assert!(!heard.contains("Go on where you stopped."), "{heard}");

        // 11 minutes after that start: closed again, and the second end is yours
        held_check("2026-11-02T09:22:00Z");
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert_eq!(w.state_of(the_id().0), "ended", "not started a third time");
        let starts = std::fs::read_to_string(w.log(&format!("{}-args", the_id().1))).unwrap();
        assert_eq!(starts.lines().count(), 2, "{starts}");
        assert_eq!(row(&w, KEY)["now"]["text"], "Its session ended");
        server.stop();
    }

    #[test]
    fn a_session_that_wrote_no_conversation_starts_fresh_with_its_brief_and_restarts_only_once() {
        let (w, server, _jira) = planning();
        let claude = w.session(the_id().0).unwrap()["claude"]
            .as_str()
            .unwrap()
            .to_string();
        let fresh = |launch: &Value| {
            let args = launch["args"].as_array().unwrap();
            assert!(!args.iter().any(|arg| arg == "--resume"), "{args:?}");
            assert_eq!(common::flag(args, "--session-id"), claude);
            assert!(
                args.last()
                    .unwrap()
                    .as_str()
                    .unwrap()
                    .contains("The ticket's folder ("),
                "the brief: {args:?}"
            );
        };

        vanishes(&w);
        check_with(&w, AT, the_id().1);
        assert!(
            wait(|| w.state_of(the_id().0) == "working"),
            "started again"
        );
        fresh(&w.launches(the_id().1, 2).remove(1));
        assert_eq!(w.session(the_id().0).unwrap()["claude"], claude);
        assert_eq!(w.sessions().len(), 1, "one record");

        vanishes(&w);
        check_with(&w, LATER, the_id().1);
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert_eq!(w.state_of(the_id().0), "ended", "not started a third time");
        assert_eq!(row(&w, KEY)["now"]["text"], "Its session ended");

        let pressed = post(&server, "/api/tickets/start", &json!({"key": KEY}));
        assert_eq!(pressed["ok"], true, "{pressed}");
        assert!(wait(|| w.state_of(the_id().0) == "working"), "resumed");
        fresh(&w.launches(the_id().1, 3).remove(2));
        check_with(&w, "2026-11-02T09:16:00Z", the_id().1);
        assert_eq!(row(&w, KEY)["now"], Value::Null);
        server.stop();
    }

    #[test]
    fn a_session_whose_end_word_came_twice_is_yours_to_resume_at_once() {
        // the end word started it again (the hook, once); the second left it ended, as PRJ-1849 on 2026-11-05
        let (w, server, _jira) = planning();
        for _ in 0..2 {
            vanishes(&w);
            assert_eq!(w.event(the_id().1, the_id().0, "end", "").code, 0);
            check_with(&w, AT, the_id().1);
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert_eq!(w.state_of(the_id().0), "ended");
        assert_eq!(row(&w, KEY)["now"]["text"], "Its session ended");
        assert_eq!(row(&w, KEY)["button"], resume());
        server.stop();
    }

    /// PR Watch's own idle close is no end "without your Stop" (PRJ-2110 on 2026-11-11): the closed program says its end
    /// word, as claude's hook does, and that spends no start; the ticket goes on asking you, with no record.
    #[cfg(unix)]
    #[test]
    fn a_session_closed_idle_with_its_question_open_goes_on_asking_you_with_no_start_and_no_record()
    {
        // its server on the tests' clock too: the session began at 09:00, not today
        let (w, server, _jira) = planning_with(&[
            ("FAKE_TTY_END_WORD", common::PRW),
            ("PRW_NOW", common::ticketworld::T0),
        ]);
        assert_eq!(say(&w, the_id(), &["ask", KEY, "Which flag?"]).code, 0);
        assert_eq!(w.event(the_id().1, the_id().0, "stop", "").code, 0);
        // 31 minutes idle: the check closes it, and its end word comes while it closes
        check_with(&w, "2026-11-02T09:31:00Z", the_id().1);
        assert_eq!(w.state_of(the_id().0), "ended", "closed: idle too long");
        let said = std::fs::read_to_string(w.log(the_id().1)).unwrap_or_default();
        assert!(said.contains("said end"), "the end word came: {said}");
        check_with(&w, "2026-11-02T09:36:00Z", the_id().1);
        std::thread::sleep(std::time::Duration::from_millis(300));

        assert_eq!(w.state_of(the_id().0), "ended", "not started again");
        let starts = std::fs::read_to_string(w.log(&format!("{}-args", the_id().1))).unwrap();
        assert_eq!(starts.lines().count(), 1, "one start, its first: {starts}");
        assert_eq!(errors(&w).len(), 0, "{:?}", errors(&w));
        let drawn = row(&w, KEY);
        assert_eq!(drawn["stage"]["asks"], "Which flag?", "it still asks you");
        assert_eq!(drawn["now"]["kind"], "asks", "its line is the question's");
        assert_ne!(drawn["now"]["text"], "Its session ended");
        assert_ne!(drawn["button"], resume());
        server.stop();
    }

    /// The watch alone says what an idle session with its step open becomes (`prw serve`'s watch): the check no longer
    /// closes it at 30 minutes before the watch told it and looked.
    #[cfg(unix)]
    #[test]
    fn an_idle_planning_session_with_its_step_open_is_not_closed_at_30_minutes() {
        let (w, server, _jira) = planning_with(&[("PRW_NOW", common::ticketworld::T0)]);
        assert_eq!(w.event(the_id().1, the_id().0, "stop", "").code, 0);
        check_with(&w, "2026-11-02T09:31:00Z", the_id().1);
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert_ne!(
            w.state_of(the_id().0),
            "ended",
            "the watch has not looked yet"
        );
        server.stop();
    }

    /// Ended is a side state of states 4 to 10: a ticket Jira shows in testing, or one whose PR merged, stays quiet.
    #[test]
    fn an_ended_session_on_a_ticket_in_testing_or_with_a_merged_pr_stays_quiet() {
        use common::jiraworld::issue;
        let jira = common::ticketworld::jira_of(&[
            issue(
                "PRJ-1850",
                "Add the void flag to orders",
                "Story",
                ("In Testing", "indeterminate"),
                Some("active"),
            ),
            issue(
                "PRJ-1934",
                "Add the audit line to orders",
                "Story",
                ("Verified on Dev", "indeterminate"),
                Some("active"),
            ),
        ]);
        let w = common::ticketworld::world(&jira);
        let _remote = common::gitworld::remote(&w.s);
        common::ticketworld::check(&w, AT);
        common::ticketworld::save_tickets(&w, &jira, json!({"auto_plan": true}), None);
        common::ticketworld::github(&w, &[]);
        let server = serve(&w, the_id().1);
        let keys = ["PRJ-1850", "PRJ-1934"];
        for key in keys {
            let said = post(&server, "/api/tickets/start", &json!({"key": key}));
            assert_eq!(said["ok"], true, "{key}: {said}");
        }
        w.launches(the_id().1, 2);
        for key in keys {
            let id = session_id(Kind::Plan, key, "orders", "");
            assert_eq!(say(&w, (id, the_id().1), &["step", key, "plan"]).code, 0);
            w.s.prw(&["send", id, "quit"]);
        }
        assert!(wait(|| w.sessions().is_empty()));
        common::ticketworld::github(&w, &[(167, "PRJ-1934", "merged")]);
        check_with(&w, LATER, the_id().1);
        check_with(&w, "2026-11-02T09:11:00Z", the_id().1);
        std::thread::sleep(std::time::Duration::from_millis(300));

        for key in keys {
            assert_eq!(
                w.state_of(session_id(Kind::Plan, key, "orders", "")),
                "ended",
                "{key}"
            );
            let drawn = row(&w, key);
            assert_ne!(drawn["now"]["text"], "Its session ended", "{key}: {drawn}");
            assert_eq!(drawn["button"], Value::Null, "{key}");
        }
        assert!(w.sessions().is_empty(), "none started again");
        let all = w.s.prw(&["errors", "--json"]).json()["errors"].to_string();
        assert!(
            !all.contains("PRJ-1850") && !all.contains("PRJ-1934"),
            "{all}"
        );
        server.stop();
    }

    /// PRJ-1934 on 2026-11-06: its PR merged on 2026-10-27, before this store began, so no picture of it is kept and
    /// `Pr::by_ticket` knows none. Jira's "Verified on Dev" is all the row has: delivered, so no words and no button. A
    /// ticket in Pending, as PRJ-1849, whose session ended, still gets both.
    #[test]
    fn an_ended_session_on_a_delivered_ticket_stays_quiet_with_no_merged_pr_kept() {
        use common::jiraworld::issue;
        let jira = common::ticketworld::jira_of(&[
            issue(
                "PRJ-1849",
                "Add the void flag to orders",
                "Story",
                ("Pending", "indeterminate"),
                Some("active"),
            ),
            issue(
                "PRJ-1934",
                "Add the audit line to orders",
                "Story",
                ("Verified on Dev", "indeterminate"),
                Some("active"),
            ),
        ]);
        let w = common::ticketworld::world(&jira);
        let _remote = common::gitworld::remote(&w.s);
        common::ticketworld::check(&w, AT);
        common::ticketworld::save_tickets(&w, &jira, json!({}), None);
        common::ticketworld::github(&w, &[]);
        let server = serve(&w, the_id().1);
        let keys = ["PRJ-1849", "PRJ-1934"];
        for key in keys {
            let said = post(&server, "/api/tickets/start", &json!({"key": key}));
            assert_eq!(said["ok"], true, "{key}: {said}");
        }
        w.launches(the_id().1, 2);
        for key in keys {
            let id = session_id(Kind::Plan, key, "orders", "");
            assert_eq!(say(&w, (id, the_id().1), &["step", key, "plan"]).code, 0);
            w.s.prw(&["send", id, "quit"]);
        }
        assert!(wait(|| w.sessions().is_empty()));
        check_with(&w, LATER, the_id().1);

        let quiet = row(&w, "PRJ-1934");
        assert_ne!(quiet["now"]["text"], "Its session ended", "{quiet}");
        assert_eq!(quiet["button"], Value::Null, "{quiet}");
        let owed = row(&w, "PRJ-1849");
        assert_eq!(owed["now"]["text"], "Its session ended", "{owed}");
        assert_eq!(owed["button"], resume(), "{owed}");
        let all = w.s.prw(&["errors", "--json"]).json()["errors"].to_string();
        assert!(!all.contains("PRJ-1934"), "{all}");
        server.stop();
    }

    /// PRJ-1934 on 2026-11-06: its PR merged days ago and its picture is gone, so the ticket looked undelivered.
    #[test]
    fn an_ended_session_on_a_ticket_whose_merged_pr_is_no_longer_kept_stays_quiet() {
        let (w, server, _jira) = planning();
        common::ticketworld::github(&w, &[(167, KEY, "merged")]);
        check_with(&w, AT, the_id().1);
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        db.execute("DELETE FROM pictures WHERE tbl = 'pr'", [])
            .unwrap();
        common::ticketworld::github(&w, &[]);
        for _ in 0..2 {
            vanishes(&w);
            assert_eq!(w.event(the_id().1, the_id().0, "end", "").code, 0);
            check_with(&w, LATER, the_id().1);
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert_eq!(w.state_of(the_id().0), "ended");
        assert_ne!(row(&w, KEY)["now"]["text"], "Its session ended");
        assert_eq!(row(&w, KEY)["button"], Value::Null);
        assert!(errors(&w).is_empty(), "{:?}", errors(&w));
        server.stop();
    }

    #[test]
    fn a_tickets_own_map_runs_blue_only_while_a_session_is_on_it() {
        let (w, server, _jira) = planning();
        let running = |server: &common::server::Server| {
            common::chatworld::get(server, &format!("/api/map?ticket={KEY}"))["now"]["running"]
                .clone()
        };
        assert_eq!(running(&server), true, "its session is alive");

        // the session ends twice with no Stop: Resume is on the row, so the map must not say it runs
        vanishes(&w);
        check_with(&w, AT, the_id().1);
        assert!(
            wait(|| w.state_of(the_id().0) == "working"),
            "started again"
        );
        // the start is not instant: quitting before it registered would leave the new session alive after "ending"
        w.launches(the_id().1, 2);
        assert!(wait(|| w
            .sessions()
            .iter()
            .any(|one| one["id"] == the_id().0)));
        assert_eq!(running(&server), true, "started again, so alive");
        vanishes(&w);
        check_with(&w, LATER, the_id().1);
        assert_eq!(row(&w, KEY)["button"], resume());
        let map = common::chatworld::get(&server, &format!("/api/map?ticket={KEY}"));
        assert_eq!(map["now"]["state"], "Planning", "{map}");
        assert_eq!(map["now"]["running"], false, "the map is {map}");
    }

    #[test]
    fn a_session_the_watch_closed_is_not_started_again_by_the_check() {
        let (w, server, _jira) = planning();
        let closed = w.run(&[], "", &["watch", "close", the_id().0, "it", "loops"]);
        assert_eq!(closed.code, 0, "{}", closed.err);
        assert_eq!(w.state_of(the_id().0), "ended");
        check_with(&w, AT, the_id().1);
        std::thread::sleep(std::time::Duration::from_millis(500));
        assert_eq!(
            w.state_of(the_id().0),
            "ended",
            "the step is parked: your call"
        );
        assert_eq!(w.launches(the_id().1, 1).len(), 1, "no second start");
        server.stop();
    }
}

mod tickets_finish {
    //! The end of a ticket's work, end to end: `prw` run as a program in the sandbox with the fake Jira, the fake gh and the
    //! fake claude. The merge brings the build session back with the word to finish the delivery (once, and only with
    //! Finish in Jira on), a teammate's comment brings it back with the comment (once per comment, never your own), and
    //! `prw step <KEY> pr` asks Jira first: a ticket that left you or is Done stops the session with exit 3.
    use crate::common;

    use common::jiraworld::{base, issue, page, start, SEARCH};
    use common::ticketworld::{
        check, check_with, github, kept, row, say, sent, world, CHECKS, MOVES, T0,
    };
    use common::World;
    use serde_json::{json, Value};
    use testkit::FakeJira;

    const TO_TEST: [&str; 4] = ["plan", "written", "build_it", "test"];

    fn one_task() -> Vec<Value> {
        vec![issue(
            "PRJ-2",
            "Add the thing",
            "Task",
            ("In Progress", "indeterminate"),
            Some("active"),
        )]
    }

    /// The usual Jira world of one task, and these routes more (each listed again is the next answer).
    fn jira_with(extra: &[(&str, String)]) -> FakeJira {
        let mine = one_task();
        let mut routes = base(&mine);
        for _ in 0..CHECKS {
            routes.extend([(SEARCH.into(), page(&mine)), (SEARCH.into(), page(&[]))]);
        }
        routes.extend(
            extra
                .iter()
                .map(|(route, body)| (route.to_string(), body.clone())),
        );
        start(&routes)
    }

    fn walk(w: &World, events: &[&str]) {
        for event in events {
            let by = if *event == "build_it" {
                "you"
            } else {
                "session:t"
            };
            let run = w.run(
                &[],
                "",
                &["state", "move", "step", "PRJ-2", event, "--by", by],
            );
            assert_eq!(run.code, 0, "{event}: {}", run.err);
        }
    }

    /// A ticket at pr with its build session ended, as the check leaves it.
    fn at_pr(w: &World) -> String {
        github(w, &[(167, "PRJ-2", "open")]);
        walk(w, &["plan", "written", "build_it", "test", "pr_opened"]);
        let folder = w.folder("build").display().to_string();
        let id = w.start("b", "build", &["--ticket", "PRJ-2", "--folder", &folder])["id"]
            .as_str()
            .unwrap()
            .to_string();
        check(w, "2026-11-02T09:01:00Z");
        assert_ne!(w.state_of(&id), "ended", "its PR is open: it runs on");
        id
    }

    /// The program of session `id` quits twice (a program that ends with no done is started again once): it is over.
    fn end(w: &World, id: &str) {
        for _ in 0..2 {
            w.s.prw(&["send", id, "quit"]);
            assert!(common::wait(|| w
                .sessions()
                .iter()
                .all(|one| one["id"] != id)));
            assert_eq!(w.event("b", id, "end", "").code, 0);
        }
        assert_eq!(w.state_of(id), "ended");
    }

    /// How many lines the build session `at_pr` started (tag `b`) was typed with this word.
    fn heard(w: &World, word: &str) -> usize {
        let log = std::fs::read_to_string(w.log("b")).unwrap_or_default();
        log.lines().filter(|line| line.contains(word)).count()
    }

    #[test]
    fn the_merge_tells_the_running_session_to_finish_once() {
        let jira = jira_with(&[]);
        let w = world(&jira);
        at_pr(&w);
        github(&w, &[(167, "PRJ-2", "merged")]);
        check_with(&w, "2026-11-02T09:02:00Z", "fin");
        assert_eq!(kept(&w, "PRJ-2")["state"], "finishing");
        assert!(common::wait(|| heard(&w, "PRJ-2's PR #167 merged") == 1));
        assert!(heard(&w, "After the merge") == 1 && heard(&w, "step PRJ-2 done") == 1);

        // the same picture again tells nothing more, and the session's word ends it
        check_with(&w, "2026-11-02T09:03:00Z", "fin");
        assert_eq!(heard(&w, "PRJ-2's PR #167 merged"), 1);
        assert_eq!(say(&w, ("x", "fin"), &["step", "PRJ-2", "done"]).code, 0);
        assert_eq!(kept(&w, "PRJ-2")["state"], "moving_jira");
    }

    #[test]
    fn step_done_with_by_hand_makes_an_own_task_with_no_button() {
        let jira = jira_with(&[]);
        let w = world(&jira);
        at_pr(&w);
        let folder = w.s.state().join("tickets").join("PRJ-2");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join("plan.md"),
            "Repo: orders\nBy hand: walk the void flow in staging\n",
        )
        .unwrap();
        github(&w, &[(167, "PRJ-2", "merged")]);
        check_with(&w, "2026-11-02T09:02:00Z", "hand");
        assert_eq!(kept(&w, "PRJ-2")["state"], "finishing");
        let done = say(&w, ("x", "hand"), &["step", "PRJ-2", "done"]);
        assert_eq!(done.code, 0, "{}", done.err);
        assert!(done.out.contains("your own task"), "{}", done.out);
        assert_eq!(kept(&w, "PRJ-2")["state"], "moving_jira");
        // the next check moves the ticket in Jira and the step is done
        check_with(&w, "2026-11-02T09:05:00Z", "hand");
        assert_eq!(kept(&w, "PRJ-2")["state"], "done");
        let row = row(&w, "PRJ-2");
        assert!(row["button"].is_null(), "{row}");
        assert_eq!(
            row["stage"]["text"],
            "Your own task · walk the void flow in staging"
        );
        // it still reminds after four hours
        let notes = w.s.home().join("notices.log");
        let notes = notes.to_str().unwrap().to_string();
        *w.now.borrow_mut() = "2026-11-02T14:00:00Z".into();
        let run = w.run(&[("PRW_NOTIFY_LOG", &notes)], "", &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let told = std::fs::read_to_string(&notes).unwrap_or_default();
        assert_eq!(
            told.lines().filter(|l| l.contains("PRJ-2")).count(),
            1,
            "{told}"
        );
    }

    #[test]
    fn with_finish_in_jira_off_the_merge_tells_no_session() {
        let jira = jira_with(&[]);
        let w = world(&jira);
        let moves: Value = serde_json::from_str(MOVES).unwrap();
        w.s.config(
            &json!({"jira_site": jira.url, "me": "me", "check_interval": 0,
            "repos": [{"repo": "acme/orders", "name": "orders"}],
            "tickets": {"jira_moves": moves, "finish_in_jira": false}})
            .to_string(),
        );
        at_pr(&w);
        github(&w, &[(167, "PRJ-2", "merged")]);
        check_with(&w, "2026-11-02T09:02:00Z", "fin");
        assert_eq!(kept(&w, "PRJ-2")["state"], "finishing");
        assert!(heard(&w, "merged") == 0, "no word to the session");
    }

    #[test]
    fn a_session_that_did_not_say_done_in_two_hours_is_one_error_ends_and_the_step_is_over() {
        let jira = jira_with(&[]);
        let w = world(&jira);
        let id = at_pr(&w);
        github(&w, &[(167, "PRJ-2", "merged")]);
        check_with(&w, "2026-11-02T09:02:00Z", "late");
        assert!(common::wait(|| heard(&w, "merged") >= 1));
        assert!(
            common::wait(|| w.state_of(&id) != "ended"),
            "told, so it runs"
        );
        // only the delivery's errors: the fake gh has no answer for the reviewers lookup
        let errors = |w: &World| {
            let all = w.run(&[], "", &["errors", "--json"]).json()["errors"].clone();
            let ours: Vec<Value> = all
                .as_array()
                .unwrap()
                .iter()
                .filter(|e| e["message"].as_str().unwrap().contains("PRJ-2:"))
                .cloned()
                .collect();
            Value::Array(ours)
        };

        check_with(&w, "2026-11-02T11:01:00Z", "late");
        assert_eq!(errors(&w).as_array().unwrap().len(), 0, "not yet two hours");
        assert_ne!(w.state_of(&id), "ended");

        check_with(&w, "2026-11-02T11:03:00Z", "late");
        let list = errors(&w);
        let list = list.as_array().unwrap();
        assert_eq!(list.len(), 1, "{list:?}");
        let message = list[0]["message"].as_str().unwrap();
        assert!(
            message.contains("PRJ-2: its session did not finish the delivery after PR #167 merged"),
            "{message}"
        );
        assert!(
            common::wait(|| w.state_of(&id) == "ended"),
            "the session ends"
        );
        assert_eq!(kept(&w, "PRJ-2")["state"], "over", "the step is over");

        check_with(&w, "2026-11-02T11:04:00Z", "late");
        assert_eq!(
            errors(&w).as_array().unwrap().len(),
            1,
            "once, not at each check"
        );
        assert_eq!(heard(&w, "PRJ-2's PR #167 merged"), 1, "no second word");
    }

    #[test]
    fn a_ticket_at_finishing_with_no_plan_or_build_session_is_over_at_the_next_check_with_no_error()
    {
        let jira = jira_with(&[]);
        let w = world(&jira);
        github(&w, &[(167, "PRJ-2", "open")]);
        walk(&w, &["plan", "written", "build_it", "test", "pr_opened"]);
        check(&w, "2026-11-02T09:01:00Z");
        github(&w, &[(167, "PRJ-2", "merged")]);
        check_with(&w, "2026-11-02T09:02:00Z", "late");
        assert_eq!(kept(&w, "PRJ-2")["state"], "over", "nobody finishes it");

        check_with(&w, "2026-11-02T11:04:00Z", "late");
        let errors = w.run(&[], "", &["errors", "--json"]).json()["errors"].clone();
        let late: Vec<&Value> = errors
            .as_array()
            .unwrap()
            .iter()
            .filter(|e| e["message"].as_str().unwrap().contains("did not finish"))
            .collect();
        assert!(late.is_empty(), "nobody was told: {late:?}");
        assert_eq!(kept(&w, "PRJ-2")["state"], "over");
    }

    fn comment(id: &str, who: &str, text: &str) -> Value {
        json!({"id": id, "created": "2026-11-02T09:05:00.000+0000", "author": {"displayName": who},
        "body": {"type": "doc", "version": 1, "content": [{"type": "paragraph",
            "content": [{"type": "text", "text": text}]}]}})
    }

    /// The Jira world of a teammate's comment (id 9) and your own (id 8) that arrive at the second check.
    fn commented() -> FakeJira {
        let none = json!({"comments": [], "total": 0}).to_string();
        let theirs = json!({"comments": [comment("9", "Ana", "Please check the null case"),
        comment("8", "Me", "The status comment")], "total": 2})
        .to_string();
        let route = "GET /rest/api/3/issue/PRJ-2/comment";
        jira_with(&[(route, none), (route, theirs)])
    }

    #[test]
    fn a_teammates_comment_is_typed_into_the_running_session_once_and_your_own_is_not() {
        let jira = commented();
        let w = world(&jira);
        at_pr(&w);
        assert_eq!(
            heard(&w, "teammate"),
            0,
            "the first read only marks what is there"
        );
        check_with(&w, "2026-11-02T09:02:00Z", "back");
        assert!(common::wait(|| heard(&w, "teammate commented") == 1));
        assert_eq!(heard(&w, "Please check the null case"), 1);
        assert_eq!(heard(&w, "The status comment"), 0);

        // the same comment again tells nothing more
        check_with(&w, "2026-11-02T09:03:00Z", "back");
        assert_eq!(heard(&w, "teammate commented"), 1);
    }

    #[test]
    fn a_teammates_comment_brings_an_ended_session_back_with_the_same_conversation() {
        let jira = commented();
        let w = world(&jira);
        let id = at_pr(&w);
        let claude = w.sheet().into_iter().find(|one| one["id"] == id).unwrap()["claude"].clone();
        end(&w, &id);
        check_with(&w, "2026-11-02T09:02:00Z", "back");
        assert!(common::wait(|| !sent(&w, "back", "teammate").is_empty()));
        let told = sent(&w, "back", "teammate").remove(0);
        assert!(told.contains("Ana"), "{told}");
        assert!(told.contains("Please check the null case"), "{told}");
        assert!(!told.contains("The status comment"), "{told}");
        assert_eq!(w.session(&id).unwrap()["claude"], claude);

        // the same comment again tells nothing more
        check_with(&w, "2026-11-02T09:03:00Z", "back");
        assert_eq!(sent(&w, "back", "teammate").len(), 1);
    }

    #[test]
    fn step_pr_asks_jira_first_and_stops_a_session_whose_ticket_left_you() {
        let theirs = json!({"key": "PRJ-2", "fields": {"assignee": {"accountId": "other"},
        "status": {"name": "In Progress", "statusCategory": {"key": "indeterminate"}}}})
        .to_string();
        let yours = json!({"key": "PRJ-2", "fields": {"assignee": {"accountId": "me-id"},
        "status": {"name": "In Progress", "statusCategory": {"key": "indeterminate"}}}})
        .to_string();
        let done = json!({"key": "PRJ-2", "fields": {"assignee": {"accountId": "me-id"},
        "status": {"name": "Closed", "statusCategory": {"key": "done"}}}})
        .to_string();
        let route = "GET /rest/api/3/issue/PRJ-2";
        let jira = jira_with(&[(route, theirs), (route, done), (route, yours)]);
        let w = world(&jira);
        check(&w, T0);
        walk(&w, &TO_TEST);
        // its PR is open, so only Jira can stop the word
        github(&w, &[(167, "PRJ-2", "open")]);
        check(&w, "2026-11-02T09:01:00Z");
        let session = ("s", "word");
        for why in ["not yours", "done"] {
            let refused = say(&w, session, &["step", "PRJ-2", "pr"]);
            assert_eq!(refused.code, 3, "{why}: {}", refused.out);
            assert!(refused.err.contains("Stop"), "{why}: {}", refused.err);
            assert_eq!(kept(&w, "PRJ-2")["state"], "test", "{why}: nothing moved");
        }
        assert_eq!(say(&w, session, &["step", "PRJ-2", "pr"]).code, 0);
        assert_eq!(kept(&w, "PRJ-2")["state"], "pr");
    }
}

mod tickets_first_pr {
    //! A ticket's first PR, end to end: `prw` run as a program in the sandbox with the fake Jira, the fake gh, the fake claude
    //! and a real git remote. The build session stages its change in the ticket's folder and says `prw pr-staged`: PR Watch
    //! makes the branch named after the key from the plan's base, commits with the session's message file, pushes the
    //! branch and opens the PR ready for review (never a draft). A second word opens no second PR, and My PRs shows the PR.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{answer, node, open_prs_with};
    use common::gitworld::git;
    use common::ticketworld::{
        check, check_with, kept, post, save_tickets, say, serve, setup_with_remote, ticket,
    };
    use serde_json::{json, Value};

    const KEY: &str = "PRJ-10";
    fn the_id() -> &'static str {
        session_id(Kind::Plan, "PRJ-10", "orders", "")
    }
    const URL: &str = "https://github.com/acme/orders/pull/167";

    fn creates(w: &common::World) -> Vec<Vec<String>> {
        w.s.gh_calls()
            .into_iter()
            .filter(|call| call.starts_with(&["pr".to_string(), "create".to_string()]))
            .collect()
    }

    #[test]
    fn the_staged_word_opens_the_first_pr_from_the_plans_base_and_a_second_opens_none() {
        let (w, _jira, remote) = setup_with_remote(&[ticket(KEY, "Add the void flag to orders")]);
        let server = serve(&w, "first");
        let started = post(&server, "/api/tickets/start", &json!({"key": KEY}));
        assert_eq!(started["ok"], true, "{started}");
        // the start made the folder and the session: the server's own checks must not touch the folder or the store while
        // the test stages and says its words (a lock held under load failed the word)
        server.stop();
        let me = (the_id(), "first");
        for word in ["plan", "planned"] {
            assert_eq!(say(&w, me, &["step", KEY, word]).code, 0, "{word}");
        }
        let built = w.run(
            &[],
            "",
            &["state", "move", "step", KEY, "build_it", "--by", "you"],
        );
        assert_eq!(built.code, 0, "{}", built.err);

        // the plan names the base; the session stages its change and writes its texts
        let work = w.s.state().join("tickets").join(KEY);
        std::fs::create_dir_all(&work).unwrap();
        std::fs::write(
            work.join("plan.md"),
            "# PRJ-10\n\nRepo: orders\nBase: main, nothing it needs is only in an open PR\n",
        )
        .unwrap();
        let folder = w.s.state().join("checkouts/tickets/orders-PRJ-10");
        std::fs::write(folder.join("void.txt"), "the void flag\n").unwrap();
        git(&w.s, &folder, &["add", "void.txt"]);
        let (message, body) = (work.join("commit.md"), work.join("description.md"));
        std::fs::write(
            &message,
            "Add the void flag to orders\n\nWhy: it was missing.\n",
        )
        .unwrap();
        std::fs::write(&body, "What: the void flag.\nWhy: PRJ-10.\n").unwrap();
        let words = |title: &'static str| {
            [
                "pr-staged",
                KEY,
                "--title",
                title,
                "--message-file",
                message.to_str().unwrap(),
                "--body-file",
                body.to_str().unwrap(),
            ]
            .map(String::from)
        };
        let said = |title| {
            let owned = words(title);
            let args: Vec<&str> = owned.iter().map(String::as_str).collect();
            say(&w, me, &args)
        };

        // only after the tests: the step is Building, not Testing
        w.s.world(
            &json!({"answers": [answer(&["pr", "create"], &[], format!("{URL}\n"))]}).to_string(),
        );
        let early = said("Add the void flag");
        assert_eq!(early.code, 2, "{}", early.out);
        assert!(early.err.contains("step"), "{}", early.err);
        assert!(creates(&w).is_empty());
        assert_eq!(say(&w, me, &["step", KEY, "test"]).code, 0);

        // the word: one branch named after the key, one commit with the message file, one PR, ready for review
        let opened = said("Add the void flag");
        assert_eq!(opened.code, 0, "{}", opened.err);
        assert!(opened.out.contains(URL), "{}", opened.out);
        assert_eq!(kept(&w, KEY)["state"], "pr");
        assert_eq!(remote.commits_over(&w.s, "main", KEY), 1);
        assert_eq!(remote.file_of(&w.s, KEY, "void.txt"), "the void flag");
        assert_eq!(
            git(&w.s, &remote.dir, &["log", "-1", "--format=%s", KEY]),
            "Add the void flag to orders"
        );
        let made = creates(&w);
        assert_eq!(made.len(), 1, "{made:?}");
        let at = |flag: &str| {
            let place = made[0].iter().position(|arg| arg == flag).unwrap();
            made[0][place + 1].clone()
        };
        assert_eq!(
            (at("--base"), at("--head"), at("--title")),
            (
                "main".into(),
                KEY.into(),
                "[PRJ-10] Add the void flag".into()
            )
        );
        assert_eq!(at("--body-file"), body.to_str().unwrap());
        assert!(!made[0].iter().any(|arg| arg.contains("draft")), "{made:?}");
        // the ticket's folder lets go of the branch for the PR's own fix session
        assert_eq!(
            git(&w.s, &folder, &["rev-parse", "--abbrev-ref", "HEAD"]),
            "HEAD"
        );

        // a second word opens no second PR and pushes nothing new, before the check has shown the PR as well
        w.s.world(
            &json!({"answers": [
                answer(&["pr", "list"], &[], format!("{URL}\n")),
                answer(&["pr", "create"], &[], format!("{URL}\n")),
            ]})
            .to_string(),
        );
        let again = said("Add the void flag");
        assert_eq!(again.code, 0, "{}", again.err);
        assert!(again.out.contains("no second PR"), "{}", again.out);
        assert_eq!(creates(&w).len(), 1);
        assert_eq!(remote.commits_over(&w.s, "main", KEY), 1);

        // My PRs shows it at the next check
        let pr: Value = node(
            167,
            "me",
            "[PRJ-10] Add the void flag",
            json!({"headRefName": KEY}),
        );
        open_prs_with(&w.s, &[(167, pr)], vec![]);
        check(&w, "2026-11-02T09:05:00Z");
        let cards = w.run(&[], "", &["cards", "--json"]).json();
        assert!(
            cards["cards"]
                .as_array()
                .unwrap()
                .iter()
                .any(|card| card["key"] == "orders#167"),
            "{cards}"
        );
    }

    #[test]
    fn a_word_with_nothing_staged_opens_no_pr() {
        let (w, _jira, _remote) = setup_with_remote(&[ticket(KEY, "Add the void flag to orders")]);
        let server = serve(&w, "bare");
        assert_eq!(
            post(&server, "/api/tickets/start", &json!({"key": KEY}))["ok"],
            true
        );
        // the server's own checks must not touch the folder or the store while the test says its words
        server.stop();
        let me = (the_id(), "bare");
        for word in ["plan", "planned"] {
            assert_eq!(say(&w, me, &["step", KEY, word]).code, 0);
        }
        assert_eq!(
            w.run(
                &[],
                "",
                &["state", "move", "step", KEY, "build_it", "--by", "you"]
            )
            .code,
            0
        );
        assert_eq!(say(&w, me, &["step", KEY, "test"]).code, 0);
        let text = w.s.home().join("text.md");
        std::fs::write(&text, "x\n").unwrap();
        let t = text.to_str().unwrap();
        w.s.world(
            &json!({"answers": [answer(&["pr", "create"], &[], format!("{URL}\n"))]}).to_string(),
        );
        let run = say(
            &w,
            me,
            &[
                "pr-staged",
                KEY,
                "--title",
                "Add it",
                "--message-file",
                t,
                "--body-file",
                t,
            ],
        );
        assert_eq!(run.code, 2, "{}", run.out);
        assert!(run.err.contains("nothing is staged"), "{}", run.err);
        assert!(creates(&w).is_empty());
        assert_eq!(kept(&w, KEY)["state"], "test");
    }

    /// A started ticket whose session said its steps up to test, with a change staged in its folder and the texts written.
    fn at_test(name: &str) -> (common::World, (std::path::PathBuf, std::path::PathBuf)) {
        let (w, _remote, texts) = at_test_on(name, "main");
        (w, texts)
    }

    /// `at_test` with the plan naming `base`, and the remote.
    fn at_test_on(
        name: &str,
        base: &str,
    ) -> (
        common::World,
        common::gitworld::Remote,
        (std::path::PathBuf, std::path::PathBuf),
    ) {
        let (w, _jira, remote) = setup_with_remote(&[ticket(KEY, "Add the void flag to orders")]);
        let server = serve(&w, name);
        assert_eq!(
            post(&server, "/api/tickets/start", &json!({"key": KEY}))["ok"],
            true
        );
        server.stop();
        for word in ["plan", "planned"] {
            assert_eq!(say(&w, (the_id(), name), &["step", KEY, word]).code, 0);
        }
        let built = w.run(
            &[],
            "",
            &["state", "move", "step", KEY, "build_it", "--by", "you"],
        );
        assert_eq!(built.code, 0, "{}", built.err);
        let work = w.s.state().join("tickets").join(KEY);
        std::fs::create_dir_all(&work).unwrap();
        std::fs::write(
            work.join("plan.md"),
            format!("# PRJ-10\n\nRepo: orders\nBase: {base}\n"),
        )
        .unwrap();
        let folder = w.s.state().join("checkouts/tickets/orders-PRJ-10");
        std::fs::write(folder.join("void.txt"), "the void flag\n").unwrap();
        git(&w.s, &folder, &["add", "void.txt"]);
        let (message, body) = (work.join("commit.md"), work.join("description.md"));
        std::fs::write(&message, "Add the void flag\n\nWhy: it was missing.\n").unwrap();
        std::fs::write(&body, "What: the void flag.\nWhy: PRJ-10.\n").unwrap();
        (w, remote, (message, body))
    }

    #[test]
    fn a_ticket_on_pr_with_no_pr_open_gets_its_pr_from_the_staged_word() {
        let (w, (message, body)) = at_test("lost");
        // the step word of 2026-11-09: said before any PR existed, it left the ticket on pr with nothing open
        let lost = w.run(
            &[],
            "",
            &["state", "move", "step", KEY, "test", "--by", "session:lost"],
        );
        assert_eq!(lost.code, 0, "{}", lost.err);
        let lost = w.run(
            &[],
            "",
            &[
                "state",
                "move",
                "step",
                KEY,
                "pr_opened",
                "--by",
                "session:lost",
            ],
        );
        assert_eq!(lost.code, 0, "{}", lost.err);
        w.s.world(
            &json!({"answers": [
                answer(&["pr", "list"], &[], String::new()),
                answer(&["pr", "create"], &[], format!("{URL}\n")),
            ]})
            .to_string(),
        );
        let opened = say(
            &w,
            (the_id(), "lost"),
            &[
                "pr-staged",
                KEY,
                "--title",
                "Add the void flag",
                "--message-file",
                message.to_str().unwrap(),
                "--body-file",
                body.to_str().unwrap(),
            ],
        );
        assert_eq!(opened.code, 0, "{}", opened.err);
        assert!(opened.out.contains(URL), "{}", opened.out);
        assert_eq!(creates(&w).len(), 1);
        assert_eq!(kept(&w, KEY)["state"], "pr");
    }

    #[test]
    fn the_step_word_pr_is_refused_while_no_pr_is_open() {
        let (w, _texts) = at_test("early");
        assert_eq!(say(&w, (the_id(), "early"), &["step", KEY, "test"]).code, 0);
        let early = say(&w, (the_id(), "early"), &["step", KEY, "pr"]);
        assert_ne!(early.code, 0, "{}", early.out);
        assert!(
            early
                .err
                .contains("PRJ-10: no PR is open; `prw pr-staged` opens it and moves the step"),
            "{}",
            early.err
        );
        assert_eq!(kept(&w, KEY)["state"], "test");
    }

    fn folder_of(w: &common::World) -> std::path::PathBuf {
        w.s.state().join("checkouts/tickets/orders-PRJ-10")
    }

    /// A started ticket at Plan ready whose plan names `base`; `before` changes the folder, then Build it is clicked.
    /// The click's answer and the remote.
    fn built_on(
        name: &str,
        base: &str,
        before: impl FnOnce(&std::path::Path),
    ) -> (common::World, common::gitworld::Remote, Value) {
        let (w, _jira, remote) = setup_with_remote(&[ticket(KEY, "Add the void flag to orders")]);
        let server = serve(&w, name);
        assert_eq!(
            post(&server, "/api/tickets/start", &json!({"key": KEY}))["ok"],
            true
        );
        for word in ["plan", "planned"] {
            assert_eq!(say(&w, (the_id(), name), &["step", KEY, word]).code, 0);
        }
        let work = w.s.state().join("tickets").join(KEY);
        std::fs::create_dir_all(&work).unwrap();
        std::fs::write(
            work.join("plan.md"),
            format!("# PRJ-10\n\nRepo: orders\nBase: {base}\n"),
        )
        .unwrap();
        before(&folder_of(&w));
        let version = common::ticketworld::stage(&w, KEY)["version"].clone();
        let built = post(
            &server,
            "/api/tickets/build",
            &json!({"key": KEY, "version": version}),
        );
        server.stop();
        (w, remote, built)
    }

    fn head_of_folder(w: &common::World) -> String {
        git(&w.s, &folder_of(w), &["rev-parse", "HEAD"])
    }

    #[test]
    fn build_it_puts_the_folder_on_the_plans_base() {
        let branch = common::gitworld::BRANCH;
        let (w, remote, built) = built_on("onbase", branch, |folder| {
            std::fs::write(folder.join("mine.txt"), "untracked\n").unwrap();
        });
        assert_eq!(built["ok"], true, "{built}");
        assert_eq!(head_of_folder(&w), remote.head_of(&w.s, branch));
        assert_ne!(head_of_folder(&w), remote.head_of(&w.s, "main"));
        let folder = folder_of(&w);
        assert_eq!(
            git(&w.s, &folder, &["rev-parse", "--abbrev-ref", "HEAD"]),
            "HEAD"
        );
        assert!(folder.join("mine.txt").exists(), "untracked files stay");
    }

    #[test]
    fn build_it_with_base_main_leaves_the_folder_on_main() {
        let (w, remote, built) = built_on("onmain", "main", |_| {});
        assert_eq!(built["ok"], true, "{built}");
        assert_eq!(head_of_folder(&w), remote.head_of(&w.s, "main"));
    }

    #[test]
    fn build_it_leaves_a_folder_with_a_tracked_change_alone() {
        let (w, remote, built) = built_on("dirty", common::gitworld::BRANCH, |folder| {
            std::fs::write(folder.join("a.txt"), "changed\n").unwrap();
        });
        assert_eq!(built["ok"], true, "{built}");
        assert_eq!(head_of_folder(&w), remote.head_of(&w.s, "main"));
        assert_eq!(
            std::fs::read_to_string(folder_of(&w).join("a.txt")).unwrap(),
            "changed\n"
        );
    }

    const AUTO_AT: &str = "2026-11-02T09:01:00Z";

    /// A ticket at Plan ready whose plan names `base`, Build by itself on; `prep` runs on the world first. The check that
    /// starts its build is not made yet.
    fn planned_for_auto(
        name: &str,
        base: &str,
        prep: impl FnOnce(&common::World, &common::gitworld::Remote),
    ) -> (
        common::World,
        common::gitworld::Remote,
        (common::server::Server, testkit::FakeJira),
    ) {
        let (w, jira, remote) = setup_with_remote(&[ticket(KEY, "Add the void flag to orders")]);
        prep(&w, &remote);
        save_tickets(&w, &jira, json!({"auto_build": true}), None);
        let server = serve(&w, name);
        assert_eq!(
            post(&server, "/api/tickets/start", &json!({"key": KEY}))["ok"],
            true
        );
        for word in ["plan", "planned"] {
            assert_eq!(say(&w, (the_id(), name), &["step", KEY, word]).code, 0);
        }
        let work = w.s.state().join("tickets").join(KEY);
        std::fs::create_dir_all(&work).unwrap();
        std::fs::write(
            work.join("plan.md"),
            format!("# PRJ-10\n\nRepo: orders\nBase: {base}\n"),
        )
        .unwrap();
        (w, remote, (server, jira))
    }

    /// How many times the build session heard `needle` under `tag`: as its first words or as a line sent to it.
    fn heard(w: &common::World, tag: &str, needle: &str) -> usize {
        let log = std::fs::read_to_string(w.log(tag)).unwrap_or_default();
        common::ticketworld::sent(w, tag, needle).len() + log.matches(needle).count()
    }

    fn heard_once(w: &common::World, tag: &str, needle: &str) -> bool {
        common::wait(|| heard(w, tag, needle) == 1)
    }

    #[test]
    fn build_by_itself_puts_the_folder_on_the_plans_base() {
        let branch = common::gitworld::BRANCH;
        let (w, remote, _held) = planned_for_auto("autobase", branch, |_, _| {});
        std::fs::write(folder_of(&w).join("mine.txt"), "untracked\n").unwrap();
        check_with(&w, AUTO_AT, "autobase");
        assert_eq!(common::ticketworld::kept(&w, KEY)["state"], "build");
        assert_eq!(head_of_folder(&w), remote.head_of(&w.s, branch));
        let folder = folder_of(&w);
        assert_eq!(
            git(&w.s, &folder, &["rev-parse", "--abbrev-ref", "HEAD"]),
            "HEAD"
        );
        assert!(folder.join("mine.txt").exists(), "untracked files stay");
    }

    #[test]
    fn build_by_itself_leaves_a_dirty_folder_and_says_why() {
        let (w, remote, _held) = planned_for_auto("autodirty", common::gitworld::BRANCH, |_, _| {});
        std::fs::write(folder_of(&w).join("a.txt"), "changed\n").unwrap();
        check_with(&w, AUTO_AT, "autodirty");
        let line = "It has a change that is not committed";
        assert!(heard_once(&w, "autodirty", line));
        assert_eq!(head_of_folder(&w), remote.head_of(&w.s, "main"));
        assert_eq!(
            std::fs::read_to_string(folder_of(&w).join("a.txt")).unwrap(),
            "changed\n"
        );
        check_with(&w, "2026-11-02T09:02:00Z", "autodirty");
        assert_eq!(heard(&w, "autodirty", line), 1, "said once");
    }

    #[test]
    fn build_by_itself_on_base_main_says_nothing() {
        let (w, remote, _held) = planned_for_auto("automain", "main", |_, _| {});
        check_with(&w, AUTO_AT, "automain");
        assert_eq!(common::ticketworld::kept(&w, KEY)["state"], "build");
        assert_eq!(head_of_folder(&w), remote.head_of(&w.s, "main"));
        assert_eq!(heard(&w, "automain", "Your folder"), 0);
    }

    fn build_id() -> &'static str {
        session_id(Kind::Build, "PRJ-10", "orders", "")
    }

    /// The check that starts the build, then the fake claude's prompt hook: it lands a moment after the start, so a hook
    /// the test sends before it would be overwritten and the session would look mid-turn.
    fn build_started(w: &common::World, tag: &str) {
        check_with(w, AUTO_AT, tag);
        assert!(common::wait(|| w.state_of(build_id()) == "working"));
    }

    /// Ten lines in big.txt on main, the build started on it, an edit staged in the folder (line 1, or line 10 when
    /// `mine_on_10`); main then changes line 10. The check that follows is made under `name`.
    fn base_moved_under_an_edit(
        name: &str,
        mine_on_10: bool,
        hook: &str,
    ) -> (
        common::World,
        common::gitworld::Remote,
        (common::server::Server, testkit::FakeJira),
    ) {
        base_moved_under_an_edit_and(name, mine_on_10, hook, |_, _| {})
    }

    /// `base_moved_under_an_edit`, with `also` changing the folder before main moves again.
    fn base_moved_under_an_edit_and(
        name: &str,
        mine_on_10: bool,
        hook: &str,
        also: impl FnOnce(&common::World, &std::path::Path),
    ) -> (
        common::World,
        common::gitworld::Remote,
        (common::server::Server, testkit::FakeJira),
    ) {
        let ten = |last: &str| format!("{}{last}\n", "line\n".repeat(9));
        let (w, remote, held) = planned_for_auto(name, "main", |w, remote| {
            remote.main_moves(&w.s, "big.txt", &ten("last"));
        });
        build_started(&w, name);
        assert_eq!(common::ticketworld::kept(&w, KEY)["state"], "build");
        assert_eq!(w.event(name, build_id(), hook, "{}").code, 0);
        let folder = folder_of(&w);
        let mine = if mine_on_10 {
            ten("mine")
        } else {
            ten("last").replacen("line", "first", 1)
        };
        std::fs::write(folder.join("big.txt"), mine).unwrap();
        git(&w.s, &folder, &["add", "big.txt"]);
        also(&w, &folder);
        remote.main_moves(&w.s, "big.txt", &ten("theirs"));
        check_with(&w, "2026-11-02T09:02:00Z", name);
        (w, remote, held)
    }

    #[test]
    fn a_merged_base_moves_the_folder_and_keeps_the_change() {
        let (w, remote, _held) = base_moved_under_an_edit("merged", false, "stop");
        assert!(heard_once(
            &w,
            "merged",
            "Your folder moved to origin/main at"
        ));
        assert_eq!(head_of_folder(&w), remote.head_of(&w.s, "main"));
        let folder = folder_of(&w);
        assert_eq!(
            git(&w.s, &folder, &["diff", "--cached", "--name-only"]),
            "big.txt"
        );
        let kept = std::fs::read_to_string(folder.join("big.txt")).unwrap();
        assert!(
            kept.starts_with("first\n") && kept.ends_with("theirs\n"),
            "{kept}"
        );
    }

    #[test]
    fn a_base_that_moves_mid_turn_waits_for_the_stop() {
        let (w, remote, _held) = base_moved_under_an_edit("midturn", false, "tool");
        assert_ne!(head_of_folder(&w), remote.head_of(&w.s, "main"));
        assert_eq!(heard(&w, "midturn", "Your folder moved"), 0);
        assert_eq!(w.event("midturn", build_id(), "stop", "{}").code, 0);
        check_with(&w, "2026-11-02T09:03:00Z", "midturn");
        assert_eq!(head_of_folder(&w), remote.head_of(&w.s, "main"));
    }

    #[test]
    fn a_base_that_moves_during_a_run_in_the_background_waits_for_the_run() {
        let (w, remote, _held) = planned_for_auto("running", "main", |w, remote| {
            remote.main_moves(&w.s, "big.txt", "one\n");
        });
        build_started(&w, "running");
        let claude = w.session(build_id()).unwrap()["claude"]
            .as_str()
            .unwrap()
            .to_string();
        let run = json!({"type": "assistant", "message": {"content": [
            {"type": "tool_use", "input": {"command": "./mvnw verify", "run_in_background": true}}]}});
        w.plant_log(&claude, std::slice::from_ref(&run));
        assert_eq!(w.event("running", build_id(), "stop", "{}").code, 0);
        remote.main_moves(&w.s, "big.txt", "two\n");
        check_with(&w, "2026-11-02T09:02:00Z", "running");
        assert_ne!(head_of_folder(&w), remote.head_of(&w.s, "main"));
        assert_eq!(heard(&w, "running", "Your folder moved"), 0);

        // the run's result starts a later turn, which ends with no run going
        let result = json!({"type": "user", "message": {"content": "the run ended"}});
        w.plant_log(&claude, &[run, result]);
        assert_eq!(w.event("running", build_id(), "stop", "{}").code, 0);
        check_with(&w, "2026-11-02T09:03:00Z", "running");
        assert_eq!(head_of_folder(&w), remote.head_of(&w.s, "main"));
        assert_eq!(heard(&w, "running", "Your folder moved"), 1);
    }

    #[test]
    fn a_folder_that_was_not_committed_at_the_start_follows_the_base_later() {
        let branch = common::gitworld::BRANCH;
        let (w, remote, _held) = planned_for_auto("latefollow", branch, |_, _| {});
        let folder = folder_of(&w);
        std::fs::write(folder.join("a.txt"), "changed\n").unwrap();
        build_started(&w, "latefollow");
        assert!(heard_once(&w, "latefollow", "not committed"));
        assert_eq!(w.event("latefollow", build_id(), "stop", "{}").code, 0);
        check_with(&w, "2026-11-02T09:02:00Z", "latefollow");
        assert_eq!(head_of_folder(&w), remote.head_of(&w.s, branch));
        assert_eq!(
            std::fs::read_to_string(folder.join("a.txt")).unwrap(),
            "changed\n"
        );
    }

    #[test]
    fn a_folder_whose_head_is_not_behind_the_base_stays() {
        let (w, _remote, _held) = planned_for_auto("ahead", common::gitworld::BRANCH, |_, _| {});
        let folder = folder_of(&w);
        std::fs::write(folder.join("mine.txt"), "mine\n").unwrap();
        git(&w.s, &folder, &["add", "mine.txt"]);
        git(
            &w.s,
            &folder,
            &[
                "-c",
                "user.name=a",
                "-c",
                "user.email=a@b",
                "commit",
                "-qm",
                "mine",
            ],
        );
        let before = head_of_folder(&w);
        check_with(&w, AUTO_AT, "ahead");
        assert!(heard_once(&w, "ahead", "is not behind origin/"));
        assert_eq!(head_of_folder(&w), before);
    }

    #[test]
    fn a_change_that_does_not_fit_stays_and_says_why() {
        let (w, remote, _held) = base_moved_under_an_edit("nofit", true, "stop");
        assert!(heard_once(&w, "nofit", "does not fit on origin/main"));
        assert_ne!(head_of_folder(&w), remote.head_of(&w.s, "main"));
        let kept = std::fs::read_to_string(folder_of(&w).join("big.txt")).unwrap();
        assert!(kept.ends_with("mine\n"), "{kept}");
    }

    #[test]
    fn a_folder_that_does_not_fit_hears_the_next_step_and_no_recorded_preimage() {
        let (w, _remote, _held) =
            base_moved_under_an_edit_and("nextstep", true, "stop", |w, folder| {
                git(&w.s, folder, &["config", "rerere.enabled", "true"]);
            });
        assert!(heard_once(
            &w,
            "nextstep",
            "Make your change fit and end your turn: PR Watch tries again at each check. Stage only after it says your folder moved."
        ));
        assert_eq!(heard(&w, "nextstep", "Recorded preimage"), 0);
    }

    fn mark_intent_to_add(w: &common::World, folder: &std::path::Path) {
        std::fs::write(folder.join("new.txt"), "new\n").unwrap();
        git(&w.s, folder, &["add", "-N", "new.txt"]);
    }

    #[test]
    fn a_folder_with_an_intent_to_add_file_moves_and_the_file_stays_marked() {
        let (w, remote, _held) =
            base_moved_under_an_edit_and("merged-n", false, "stop", mark_intent_to_add);
        assert!(heard_once(
            &w,
            "merged-n",
            "Your folder moved to origin/main at"
        ));
        assert_eq!(head_of_folder(&w), remote.head_of(&w.s, "main"));
        let folder = folder_of(&w);
        assert_eq!(
            std::fs::read_to_string(folder.join("new.txt")).unwrap(),
            "new\n"
        );
        let status = git(&w.s, &folder, &["status", "--porcelain"]);
        assert!(status.lines().any(|line| line == " A new.txt"), "{status}");
    }

    #[test]
    fn a_move_that_does_not_fit_keeps_the_intent_to_add_file_and_its_mark() {
        let (w, remote, _held) =
            base_moved_under_an_edit_and("nofit-n", true, "stop", mark_intent_to_add);
        assert!(heard_once(&w, "nofit-n", "does not fit on origin/main"));
        assert_ne!(head_of_folder(&w), remote.head_of(&w.s, "main"));
        let folder = folder_of(&w);
        assert_eq!(
            std::fs::read_to_string(folder.join("new.txt")).unwrap(),
            "new\n"
        );
        let status = git(&w.s, &folder, &["status", "--porcelain"]);
        assert!(status.lines().any(|line| line == " A new.txt"), "{status}");
    }

    #[test]
    fn an_untracked_file_stays_untracked_after_a_move() {
        let (w, remote, _held) =
            base_moved_under_an_edit_and("merged-u", false, "stop", |_, folder| {
                std::fs::write(folder.join("new.txt"), "new\n").unwrap();
            });
        assert_eq!(head_of_folder(&w), remote.head_of(&w.s, "main"));
        let status = git(&w.s, &folder_of(&w), &["status", "--porcelain"]);
        assert!(status.lines().any(|line| line == "?? new.txt"), "{status}");
    }

    #[test]
    fn a_squash_merged_base_moves_a_clean_folder_to_main() {
        let branch = common::gitworld::BRANCH;
        let (w, remote, _held) = planned_for_auto("squashed", branch, |_, _| {});
        build_started(&w, "squashed");
        assert_eq!(head_of_folder(&w), remote.head_of(&w.s, branch));
        assert_eq!(w.event("squashed", build_id(), "stop", "{}").code, 0);
        // the base merged as one new commit on main: the branch's head is not behind it
        remote.main_moves(&w.s, "squash.txt", "the branch, squashed\n");
        std::fs::write(
            w.s.state().join("tickets").join(KEY).join("plan.md"),
            "# PRJ-10\n\nRepo: orders\nBase: main\n",
        )
        .unwrap();
        check_with(&w, "2026-11-02T09:02:00Z", "squashed");
        assert_eq!(head_of_folder(&w), remote.head_of(&w.s, "main"));
        assert!(heard_once(
            &w,
            "squashed",
            "Your folder moved to origin/main"
        ));
    }

    #[test]
    fn a_build_session_that_ended_and_starts_again_hears_the_base_line_again() {
        let (w, _remote, held) = planned_for_auto("again", common::gitworld::BRANCH, |_, _| {});
        std::fs::write(folder_of(&w).join("a.txt"), "changed\n").unwrap();
        check_with(&w, AUTO_AT, "again");
        let line = "It has a change that is not committed";
        assert!(heard_once(&w, "again", line));
        let claude = w.session(build_id()).unwrap()["claude"]
            .as_str()
            .unwrap()
            .to_string();
        w.plant_log(&claude, &[]);
        w.s.prw(&["send", build_id(), "quit"]);
        assert!(common::wait(|| w
            .sessions()
            .iter()
            .all(|one| one["id"] != build_id())));
        check_with(&w, "2026-11-02T09:02:00Z", "again");
        let pressed = post(&held.0, "/api/tickets/start", &json!({"key": KEY}));
        assert_eq!(pressed["ok"], true, "{pressed}");
        assert!(common::wait(|| w.state_of(build_id()) == "working"));
        let again = w.launches("again", 2).remove(1);
        let said = again["args"]
            .as_array()
            .unwrap()
            .last()
            .unwrap()
            .to_string();
        assert!(said.contains(line), "{said}");
    }

    #[test]
    fn a_base_not_on_origin_stays_and_says_why() {
        let (w, remote, _held) = planned_for_auto("gone", "gone/branch", |_, _| {});
        check_with(&w, AUTO_AT, "gone");
        assert!(heard_once(
            &w,
            "gone",
            "gone/branch is not a branch on origin"
        ));
        assert_eq!(head_of_folder(&w), remote.head_of(&w.s, "main"));
    }

    #[test]
    fn the_staged_word_branches_from_a_base_other_than_main_and_opens_the_pr_against_it() {
        let base = common::gitworld::BRANCH;
        let (w, remote, (message, body)) = at_test_on("stacked", base);
        assert_eq!(
            say(&w, (the_id(), "stacked"), &["step", KEY, "test"]).code,
            0
        );
        w.s.world(
            &json!({"answers": [
                answer(&["pr", "list"], &[], String::new()),
                answer(&["pr", "create"], &[], format!("{URL}\n")),
            ]})
            .to_string(),
        );
        // the folder's head is main, the change is staged, the plan names the other base
        assert_eq!(head_of_folder(&w), remote.head_of(&w.s, "main"));
        let opened = say(
            &w,
            (the_id(), "stacked"),
            &[
                "pr-staged",
                KEY,
                "--title",
                "Add the void flag",
                "--message-file",
                message.to_str().unwrap(),
                "--body-file",
                body.to_str().unwrap(),
            ],
        );
        assert_eq!(opened.code, 0, "{}", opened.err);
        assert_eq!(remote.commits_over(&w.s, base, KEY), 1);
        assert_eq!(remote.file_of(&w.s, KEY, "b.txt"), "the thing");
        assert_eq!(remote.file_of(&w.s, KEY, "void.txt"), "the void flag");
        let made = creates(&w);
        assert_eq!(made.len(), 1, "{made:?}");
        let place = made[0].iter().position(|arg| arg == "--base").unwrap();
        assert_eq!(made[0][place + 1], base);
    }
}

mod tickets_flow {
    //! A ticket's step kept and moved on events, end to end: `prw` run as a program in the sandbox with the fake Jira, the
    //! fake gh and the fake claude. Each check sends the ticket's whole picture (its PRs, Jira's status, its subtasks) to
    //! its step: the last PR merged moves it to finishing and resumes its build session, a Jira Done or all PRs closed
    //! ends it, a subtask's end starts its sibling once, and a state that waits for you reminds once. The tab's row reads
    //! the kept step and the ticket's open PR, and a click that read an old version is refused.
    use crate::common;

    use common::jiraworld::issue;
    use common::server::Server;
    use common::ticketworld::{check, github, github_with, jira_of, kept, row, sub, world};
    use common::World;
    use serde_json::{json, Value};

    /// `prw state move step <key> <event>`, by the sender the table lists.
    fn step(w: &World, key: &str, event: &str) {
        let by = if event == "build_it" {
            "you"
        } else {
            "session:t"
        };
        let run = w.run(&[], "", &["state", "move", "step", key, event, "--by", by]);
        assert_eq!(run.code, 0, "{event}: {}", run.err);
    }

    fn walk(w: &World, key: &str, events: &[&str]) {
        for event in events {
            step(w, key, event);
        }
    }

    const TO_PR: [&str; 5] = ["plan", "written", "build_it", "test", "pr_opened"];

    fn one_task(status: (&str, &str)) -> Vec<Value> {
        vec![issue(
            "PRJ-2",
            "Add the thing",
            "Task",
            status,
            Some("active"),
        )]
    }

    #[test]
    fn the_last_pr_merged_moves_the_ticket_to_finishing_and_tells_its_build_session() {
        let jira = jira_of(&one_task(("In Progress", "indeterminate")));
        let w = world(&jira);
        github(&w, &[(167, "PRJ-2", "open")]);
        walk(&w, "PRJ-2", &TO_PR);
        let folder = w.folder("build").display().to_string();
        let started = w.start("b", "build", &["--ticket", "PRJ-2", "--folder", &folder]);
        let id = started["id"].as_str().unwrap().to_string();
        let claude = w.session(&id).unwrap()["claude"].clone();

        // moving to pr leaves the build session running
        check(&w, "2026-11-02T09:01:00Z");
        assert_ne!(w.state_of(&id), "ended", "its PR is open: it runs on");
        assert_eq!(kept(&w, "PRJ-2")["state"], "pr");

        // the PR merged: finishing, and the same conversation is told
        github(&w, &[(167, "PRJ-2", "merged")]);
        check(&w, "2026-11-02T09:02:00Z");
        assert_eq!(kept(&w, "PRJ-2")["state"], "finishing");
        assert_ne!(w.state_of(&id), "ended");
        assert_eq!(w.session(&id).unwrap()["claude"], claude);
        assert_eq!(
            w.sheet().iter().filter(|one| one["key"] == "PRJ-2").count(),
            1
        );

        // the same picture again changes nothing
        let version = kept(&w, "PRJ-2")["version"].clone();
        check(&w, "2026-11-02T09:03:00Z");
        assert_eq!(kept(&w, "PRJ-2")["version"], version);
    }

    #[test]
    fn a_jira_done_in_pr_with_every_pr_closed_moves_the_ticket_to_done() {
        let jira = jira_of(&one_task(("Done", "done")));
        let w = world(&jira);
        github(&w, &[(167, "PRJ-2", "closed")]);
        walk(&w, "PRJ-2", &TO_PR);
        check(&w, "2026-11-02T09:01:00Z");
        assert_eq!(kept(&w, "PRJ-2")["state"], "done");
    }

    #[test]
    fn a_closed_unmerged_last_pr_is_over_and_a_jira_done_with_a_pr_still_open_waits() {
        let jira = jira_of(&one_task(("In Progress", "indeterminate")));
        let w = world(&jira);
        github(&w, &[(167, "PRJ-2", "closed")]);
        walk(&w, "PRJ-2", &TO_PR);
        check(&w, "2026-11-02T09:01:00Z");
        assert_eq!(kept(&w, "PRJ-2")["state"], "over");

        let jira = jira_of(&one_task(("Done", "done")));
        let w = world(&jira);
        github(&w, &[(167, "PRJ-2", "open")]);
        walk(&w, "PRJ-2", &TO_PR);
        check(&w, "2026-11-02T09:01:00Z");
        assert_eq!(kept(&w, "PRJ-2")["state"], "pr", "an open PR is not over");
    }

    #[test]
    fn a_subtasks_end_starts_its_sibling_once_and_a_waiting_subtask_is_not_in_plan() {
        let story = issue(
            "PRJ-1",
            "The story",
            "Story",
            ("In Progress", "indeterminate"),
            Some("active"),
        );
        let mine = [
            story,
            sub("PRJ-2", ("Done", "done"), "PRJ-1"),
            sub("PRJ-3", ("To Do", "new"), "PRJ-1"),
        ];
        let jira = jira_of(&mine);
        let w = world(&jira);
        github(&w, &[(167, "PRJ-2", "merged")]);
        walk(&w, "PRJ-2", &TO_PR);
        step(&w, "PRJ-3", "wait");
        check(&w, "2026-11-02T09:01:00Z");
        // the sibling's turn has come: it is in plan, once
        assert_eq!(kept(&w, "PRJ-3")["state"], "plan");
        let waits = |w: &World| {
            w.run(&[], "", &["state", "moves", "--json"]).json()["moves"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|one| one["key"] == "PRJ-3" && one["event"] == "sibling_done")
                .count()
        };
        assert_eq!(waits(&w), 1);
        check(&w, "2026-11-02T09:02:00Z");
        assert_eq!(waits(&w), 1, "once");
    }

    #[test]
    fn a_subtask_that_waits_for_a_sibling_says_so_and_is_not_in_plan() {
        let mine = [
            issue(
                "PRJ-1",
                "The story",
                "Story",
                ("In Progress", "indeterminate"),
                Some("active"),
            ),
            sub("PRJ-2", ("In Progress", "indeterminate"), "PRJ-1"),
            sub("PRJ-3", ("To Do", "new"), "PRJ-1"),
        ];
        let jira = jira_of(&mine);
        let w = world(&jira);
        // PRJ-2 builds and has no PR yet: its sibling's turn comes once that PR is open (tickets/subtasks.rs)
        walk(&w, "PRJ-2", &TO_PR[..3]);
        step(&w, "PRJ-3", "wait");
        check(&w, "2026-11-02T09:01:00Z");
        assert_eq!(kept(&w, "PRJ-3")["state"], "waits");
        assert_eq!(
            row(&w, "PRJ-3")["stage"]["text"],
            "Waits for a subtask · waits for PRJ-2"
        );
    }

    #[test]
    fn a_task_and_a_story_under_one_epic_never_wait_for_each_other() {
        let under = |key: &str, kind: &str| {
            let mut one = issue(key, "Part", kind, ("To Do", "new"), Some("active"));
            one["fields"]["parent"] = json!({"key": "PRJ-1", "fields": {"summary": "The epic"}});
            one
        };
        let mine = [
            issue(
                "PRJ-1",
                "The epic",
                "Epic",
                ("In Progress", "indeterminate"),
                Some("active"),
            ),
            under("PRJ-2", "Story"),
            under("PRJ-3", "Task"),
        ];
        let jira = jira_of(&mine);
        let w = world(&jira);
        github(&w, &[(167, "PRJ-9", "merged")]);
        step(&w, "PRJ-3", "wait");
        check(&w, "2026-11-02T09:01:00Z");
        assert_eq!(kept(&w, "PRJ-3")["state"], "plan", "no sibling to wait for");
    }

    #[test]
    fn the_row_reads_the_open_pr_while_any_pr_is_open_and_the_steps_word_for_a_build() {
        let jira = jira_of(&one_task(("In Progress", "indeterminate")));
        let w = world(&jira);
        github(&w, &[(169, "PRJ-2", "merged"), (172, "PRJ-2", "open")]);
        walk(&w, "PRJ-2", &TO_PR);
        check(&w, "2026-11-02T09:01:00Z");
        let text = row(&w, "PRJ-2")["now"]["text"]
            .as_str()
            .unwrap()
            .to_string();
        assert!(text.starts_with("#172 open · "), "{text}");
        assert!(!text.contains("after-merge waits"), "{text}");
        assert_eq!(kept(&w, "PRJ-2")["state"], "pr", "one PR is still open");

        // a plan session on a ticket whose step is build: the row says Building
        let jira = jira_of(&one_task(("In Progress", "indeterminate")));
        let w = world(&jira);
        github(&w, &[(167, "PRJ-2", "open")]);
        walk(&w, "PRJ-2", &["plan", "written", "build_it"]);
        let folder = w.folder("plan").display().to_string();
        w.start("p", "plan", &["--ticket", "PRJ-2", "--folder", &folder]);
        check(&w, "2026-11-02T09:01:00Z");
        assert_eq!(row(&w, "PRJ-2")["stage"]["text"], "Building · working");

        // every PR merged or closed: only now the after-merge line
        let jira = jira_of(&one_task(("In Progress", "indeterminate")));
        let w = world(&jira);
        github(&w, &[(169, "PRJ-2", "merged"), (172, "PRJ-2", "closed")]);
        walk(&w, "PRJ-2", &TO_PR);
        // its session is on it: with none the check ends the step as Over (`finish_late` in tickets/ticket.rs)
        let folder = w.folder("plan").display().to_string();
        w.start("p", "plan", &["--ticket", "PRJ-2", "--folder", &folder]);
        check(&w, "2026-11-02T09:01:00Z");
        assert_eq!(
            row(&w, "PRJ-2")["now"]["text"],
            "#169 merged · after-merge waits"
        );
    }

    #[test]
    fn a_click_that_read_an_old_version_is_refused_and_a_current_one_moves_plan_ready_to_building()
    {
        let jira = jira_of(&one_task(("In Progress", "indeterminate")));
        let w = world(&jira);
        github(&w, &[(167, "PRJ-2", "open")]);
        walk(&w, "PRJ-2", &["plan", "written"]);
        check(&w, "2026-11-02T09:01:00Z");
        let shown = row(&w, "PRJ-2");
        let version = shown["stage"]["version"].clone();
        assert_eq!(shown["stage"]["state"], "plan_ready");
        let server = Server::start(&w.s, &[]);
        let old = server.api(
            "POST",
            "/api/tickets/build",
            &json!({"key": "PRJ-2", "version": "0"}),
        );
        assert_eq!(old.code, 409, "a stale click is a conflict");
        assert_eq!(old.json()["ok"], false);
        assert_eq!(old.json()["message"], "This ticket changed: reload");
        assert_eq!(kept(&w, "PRJ-2")["state"], "plan_ready");
        let right = server.api(
            "POST",
            "/api/tickets/build",
            &json!({"key": "PRJ-2", "version": version}),
        );
        assert_eq!(right.json()["ok"], true, "{}", right.json());
        assert_eq!(kept(&w, "PRJ-2")["state"], "build");
        server.stop();
    }

    #[test]
    fn a_state_that_waits_for_you_reminds_once_after_its_hours() {
        let jira = jira_of(&one_task(("In Progress", "indeterminate")));
        let w = world(&jira);
        github(&w, &[(167, "PRJ-2", "open")]);
        let notes = w.s.home().join("notices.log");
        let notes = notes.to_str().unwrap().to_string();
        let run = |now: &str| {
            *w.now.borrow_mut() = now.into();
            let run = w.run(&[("PRW_NOTIFY_LOG", &notes)], "", &["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        };
        walk(&w, "PRJ-2", &["plan", "written"]);
        let told = || {
            std::fs::read_to_string(&notes)
                .unwrap_or_default()
                .lines()
                .count()
        };
        run("2026-11-02T12:30:00Z");
        assert_eq!(told(), 0, "waited 3 h 30 min of 4 h");
        run("2026-11-02T13:01:00Z");
        assert_eq!(told(), 1);
        assert!(std::fs::read_to_string(&notes).unwrap().contains("PRJ-2"));
        run("2026-11-02T14:00:00Z");
        assert_eq!(told(), 1, "once");
        assert!(row(&w, "PRJ-2")["stage"]["reminded"]
            .as_str()
            .is_some_and(|at| !at.is_empty()));
    }

    /// A PR of yours in Fixing with Auto-fix off and a finding open waits on you: it reminds after 4 hours, once.
    #[test]
    fn fixing_with_auto_fix_off_reminds_after_four_hours() {
        let jira = jira_of(&one_task(("In Progress", "indeterminate")));
        let w = world(&jira);
        let finding = json!({"id": "t1", "isResolved": false, "isOutdated": false, "path": "a.rs", "line": 1,
        "comments": {"nodes": [{"author": {"login": "me"}, "body": "rename it", "url": "https://x/t1",
            "createdAt": "2026-11-02T08:00:00Z"}]}});
        let more = json!({"reviewThreads": {"nodes": [finding]}});
        github_with(&w, &[(167, "PRJ-2", "open")], &more);
        let notes = w.s.home().join("notices.log");
        let notes = notes.to_str().unwrap().to_string();
        let run = |now: &str| {
            *w.now.borrow_mut() = now.into();
            let run = w.run(&[("PRW_NOTIFY_LOG", &notes)], "", &["check", "--once"]);
            assert_eq!(run.code, 0, "{}", run.err);
        };
        let told = || {
            std::fs::read_to_string(&notes)
                .unwrap_or_default()
                .lines()
                .map(String::from)
                .collect::<Vec<_>>()
        };
        run("2026-11-02T09:00:00Z");
        let fixing = w.run(&[], "", &["state", "list", "pr", "--json"]).json();
        assert!(fixing.to_string().contains("\"fixing\""), "{fixing}");
        run("2026-11-02T12:59:00Z");
        assert!(told().is_empty(), "{:?}", told());
        run("2026-11-02T13:01:00Z");
        assert_eq!(told().len(), 1, "{:?}", told());
        assert!(told()[0].contains("orders#167"), "{:?}", told());
        run("2026-11-02T14:00:00Z");
        assert_eq!(told().len(), 1, "once");
    }

    /// A PR in Quiet never reminds, whoever wrote it. (A teammate's passed before the change, by the skip for it; the
    /// skip is gone, and Quiet is a wait the table says has no reminder.)
    #[test]
    fn a_pr_moved_to_quiet_never_reminds() {
        let told_for = |author: Option<&str>| {
            let jira = jira_of(&one_task(("In Progress", "indeterminate")));
            let w = world(&jira);
            let more = author.map_or(
                json!({}),
                |login| json!({"author": {"login": login, "name": "Dana"}}),
            );
            github_with(&w, &[(167, "PRJ-2", "open")], &more);
            let notes = w.s.home().join("notices.log");
            let notes = notes.to_str().unwrap().to_string();
            let run = |now: &str| {
                *w.now.borrow_mut() = now.into();
                let run = w.run(&[("PRW_NOTIFY_LOG", &notes)], "", &["check", "--once"]);
                assert_eq!(run.code, 0, "{}", run.err);
            };
            run("2026-11-02T09:00:00Z");
            let hold = w.run(
                &[],
                "",
                &["state", "move", "pr", "orders#167", "hold", "--by", "you"],
            );
            assert_eq!(hold.code, 0, "{}", hold.err);
            run("2026-11-02T12:59:00Z");
            run("2026-11-02T13:01:00Z");
            std::fs::read_to_string(&notes)
                .unwrap_or_default()
                .lines()
                .map(String::from)
                .collect::<Vec<_>>()
        };
        let theirs = told_for(Some("dana"));
        assert!(theirs.is_empty(), "{theirs:?}");
        let yours = told_for(None);
        assert!(yours.is_empty(), "{yours:?}");
    }

    /// A PR of yours in Fixing with Auto-fix on, held by your own session of its ticket, reminds after 4 hours; without the
    /// session it does not (the fix session owns the wait).
    #[test]
    fn fixing_held_by_your_session_reminds_after_four_hours_and_without_it_does_not() {
        let reminds = |holder: bool| {
            let jira = jira_of(&one_task(("In Progress", "indeterminate")));
            let w = world(&jira);
            let finding = json!({"id": "t1", "isResolved": false, "isOutdated": false, "path": "a.rs", "line": 1,
            "comments": {"nodes": [{"author": {"login": "me"}, "body": "rename it",
                "url": "https://x/t1", "createdAt": "2026-11-02T08:00:00Z"}]}});
            let more = json!({"reviewThreads": {"nodes": [finding]}});
            github_with(&w, &[(167, "PRJ-2", "open")], &more);
            let notes = w.s.home().join("notices.log");
            let notes = notes.to_str().unwrap().to_string();
            let run = |now: &str| {
                *w.now.borrow_mut() = now.into();
                let run = w.run(&[("PRW_NOTIFY_LOG", &notes)], "", &["check", "--once"]);
                assert_eq!(run.code, 0, "{}", run.err);
            };
            run("2026-11-02T09:00:00Z");
            let on = w.s.prw(&["switch", "orders#167", "auto_fix", "on"]);
            assert_eq!(on.code, 0, "{}", on.err);
            run("2026-11-02T09:01:00Z");
            if holder {
                // what the fix tick keeps while your session holds the ticket (`replies.rs` block `held_session_told` drives that tick)
                let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
                let at = prw_core::clock::parse("2026-11-02T09:01:00Z").unwrap();
                for (kind, value) in [
                    ("holdsince", at.to_string()),
                    ("claim", "a terminal".into()),
                ] {
                    db.execute(
                        "INSERT INTO serve (name, value) VALUES (?1, ?2)",
                        rusqlite::params![format!("note:{kind}:orders#167"), value],
                    )
                    .unwrap();
                }
            }
            run("2026-11-02T12:59:00Z");
            let early = std::fs::read_to_string(&notes).unwrap_or_default();
            assert!(early.is_empty(), "not at 3 hours: {early}");
            run("2026-11-02T13:01:00Z");
            let told = std::fs::read_to_string(&notes).unwrap_or_default();
            told.contains("orders#167")
        };
        assert!(reminds(true), "the hold reminds");
        assert!(!reminds(false), "the fix session alone does not");
    }

    #[test]
    fn nothing_is_written_to_jira_by_the_flow() {
        let jira = jira_of(&one_task(("In Progress", "indeterminate")));
        let w = world(&jira);
        github(&w, &[(167, "PRJ-2", "merged")]);
        walk(&w, "PRJ-2", &TO_PR);
        check(&w, "2026-11-02T09:01:00Z");
        assert!(jira.writes().is_empty(), "{:?}", jira.writes());
    }
}

mod tickets_folders {
    //! The folders a ticket's plan and build sessions work in, end to end: Start launches the plan session, and the guard
    //! hook it was launched with (run as Claude Code runs it) lets it write the ticket's folder (`$WORK`) and read the
    //! skills, and nothing else outside its worktree and the temp folder.
    use crate::common::session_id;
    use prw_core::session::Kind;
    use std::io::Write;
    use std::path::Path;
    use std::process::{Command, Stdio};

    use crate::common;
    use crate::common::ticketworld::{post, prompt, serve, setup, ticket};
    use serde_json::{json, Value};

    /// The hook command of the plan session's launch (the `--settings` it got).
    fn hook_of(w: &common::World) -> String {
        let launched = w.launches("work", 1).remove(0);
        let args: Vec<&str> = launched["args"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        let at = args.iter().position(|arg| *arg == "--settings").unwrap();
        let settings: Value = serde_json::from_str(args[at + 1]).unwrap();
        settings["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
            .as_str()
            .unwrap()
            .to_string()
    }

    /// Whether the hook lets `tool` on `path` run: exit 0, else 2.
    fn allowed(w: &common::World, hook: &str, folder: &str, tool: &str, path: &Path) -> bool {
        let call = json!({"tool_name": tool, "tool_input": {"file_path": path}, "cwd": folder});
        let mut child = Command::new("sh")
            .args(["-c", hook])
            .env("HOME", w.s.home())
            // the temp folder is elsewhere: the sandbox's home is in it, and every session may use it
            .env("TMPDIR", "/var/empty")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(call.to_string().as_bytes())
            .unwrap();
        child.wait().unwrap().code() == Some(0)
    }

    #[test]
    fn a_plan_session_writes_its_ticket_folder_and_reads_the_skills_and_nothing_else() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        // a skill linked from PR Watch's own folder, as the installed ones are
        let skill = w.s.home().join(".pr-watch/skills/code-style-rules");
        std::fs::create_dir_all(skill.join("tests")).unwrap();
        std::fs::write(skill.join("tests/rules.md"), "rules\n").unwrap();
        let skills = w.s.home().join(".claude/skills");
        std::fs::create_dir_all(&skills).unwrap();
        std::os::unix::fs::symlink(&skill, skills.join("code-style-rules")).unwrap();
        std::fs::write(w.s.home().join(".claude/settings.json"), "{}").unwrap();
        let server = serve(&w, "work");
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}));
        assert_eq!(started["ok"], true, "{started}");

        let work = w.s.state().join("tickets/PRJ-2121");
        let first = prompt(&w, "work", 0);
        assert!(
            first.contains(&format!("($WORK): {}", work.display())),
            "{first}"
        );
        let folder = w
            .session(session_id(Kind::Plan, "PRJ-2121", "orders", ""))
            .unwrap()["folder"]
            .as_str()
            .unwrap()
            .to_string();
        let hook = hook_of(&w);
        let ok = |tool: &str, path: &Path| allowed(&w, &hook, &folder, tool, path);

        // $WORK is writable, the user's own tickets folder and the state folder beside it are not
        assert!(ok("Write", &work.join("plan.md")));
        assert!(!ok("Write", &w.s.home().join("tickets/PRJ-2121/plan.md")));
        assert!(!ok("Write", &w.s.state().join("tickets/PRJ-2122/plan.md")));
        assert!(!ok("Write", &w.s.state().join("config.json")));

        // the skills are readable through their links, never writable; the rest of ~/.claude is not readable
        let rules = skills.join("code-style-rules/tests/rules.md");
        assert!(ok("Read", &rules));
        assert!(!ok("Write", &rules));
        assert!(!ok("Read", &w.s.home().join(".claude/settings.json")));
        server.stop();
    }
}

mod tickets_instructions {
    //! Your instructions and a session's drafts, end to end: `prw serve` in the sandbox. Settings › Claude Code adds, edits and
    //! removes your files, skills and texts and picks the skill of Start in my session, each change a line in the settings
    //! log and the list after it in the answer; a session's draft is read from its ticket's folder alone.
    use crate::common;

    use common::server::Server;
    use common::ticketworld::{serve, setup, ticket};
    use serde_json::{json, Value};

    const LIST: &str = "/api/tickets/instructions";

    fn change(server: &Server, what: &str, body: &Value) -> (u16, Value) {
        let reply = server.api("POST", &format!("{LIST}/{what}"), body);
        (reply.code, reply.json())
    }

    fn skill(home: &std::path::Path, name: &str) {
        let folder = home.join(".claude/skills").join(name);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("SKILL.md"), "---\nname: x\n---\n").unwrap();
    }

    #[test]
    fn you_add_edit_and_remove_instructions_and_pick_your_session_skill() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let state = w.s.state();
        skill(&w.s.home(), "my-style");
        skill(&w.s.home(), "prw-pr-implement");
        let rules = w.s.home().join("rules.md");
        std::fs::write(&rules, "Be kind\n").unwrap();
        let server = serve(&w, "instructions");

        // a text: its file is named for its first words, the list comes back with it
        let (code, said) = change(
            &server,
            "add",
            &json!({"kind": "text", "where": "", "value": "Use AssertJ, never Hamcrest\n"}),
        );
        assert_eq!((code, &said["ok"]), (200, &json!(true)), "{said}");
        assert_eq!(said["items"][0]["value"], "use-assertj-never-hamcrest");
        assert_eq!(said["items"][0]["text"], "Use AssertJ, never Hamcrest\n");
        assert_eq!(
            said["skills"],
            json!(["my-style"]),
            "prw-pr-implement is no pick"
        );
        let kept = state.join("instructions/use-assertj-never-hamcrest.md");
        assert_eq!(
            std::fs::read_to_string(&kept).unwrap(),
            "Use AssertJ, never Hamcrest\n"
        );

        // a file and a skill, the file for one repo; the ids go up
        let path = rules.to_string_lossy().to_string();
        let (_, said) = change(
            &server,
            "add",
            &json!({"kind": "file", "where": "orders", "value": path}),
        );
        assert_eq!(said["items"][1]["id"], 2, "{said}");
        let (_, said) = change(
            &server,
            "add",
            &json!({"kind": "skill", "where": "", "value": "my-style"}),
        );
        assert_eq!(said["items"][2]["id"], 3, "{said}");

        // what cannot be kept is refused in Settings' words, and nothing is written
        let refused = [
            (
                json!({"kind": "file", "where": "", "value": "rules.md"}),
                "Write the file's whole path, from / or ~/",
            ),
            (
                json!({"kind": "file", "where": "", "value": "/no/such/file"}),
                "No file at /no/such/file",
            ),
            (
                json!({"kind": "skill", "where": "", "value": "prw-pr-implement"}),
                "No installed skill named prw-pr-implement",
            ),
            (
                json!({"kind": "text", "where": "billing", "value": "x"}),
                "billing is not one of your repos",
            ),
            (
                json!({"kind": "text", "where": "", "value": "  "}),
                "Write the text",
            ),
            (
                json!({"kind": "note", "where": "", "value": "x"}),
                "No kind note: file, skill, text",
            ),
        ];
        for (body, why) in refused {
            let (code, said) = change(&server, "add", &body);
            assert_eq!((code, said["message"].as_str()), (400, Some(why)), "{body}");
        }
        let listed = server.get(&format!("{LIST}?t={}", server.token)).json();
        assert_eq!(listed["items"].as_array().unwrap().len(), 3, "{listed}");

        // an edit changes the repo and the words, never the kind; the text's file is rewritten
        let (_, said) = change(
            &server,
            "edit",
            &json!({"id": 1, "where": "ops", "value": "Use AssertJ only"}),
        );
        assert_eq!(said["ok"], true, "{said}");
        assert_eq!(said["items"][0]["where"], "ops");
        assert_eq!(said["items"][0]["kind"], "text");
        assert_eq!(said["items"][0]["value"], "use-assertj-never-hamcrest");
        assert_eq!(
            std::fs::read_to_string(&kept).unwrap(),
            "Use AssertJ only\n"
        );
        let (code, said) = change(
            &server,
            "edit",
            &json!({"id": 9, "where": "", "value": "x"}),
        );
        assert_eq!(code, 400);
        assert_eq!(
            said["message"],
            "That instruction is gone already: Settings shows the list again"
        );

        // a remove takes the text's file with it
        let (_, said) = change(&server, "remove", &json!({"id": 1}));
        assert_eq!(said["items"].as_array().unwrap().len(), 2, "{said}");
        assert!(!kept.exists(), "the text's file goes with it");
        assert_eq!(said["items"][0]["id"], 2);

        // Start in my session: a skill that is installed, shown in the list
        let (code, said) = change(&server, "mine", &json!({"skill": "no-such"}));
        assert_eq!(code, 400);
        assert_eq!(said["message"], "No installed skill named no-such");
        let (_, said) = change(&server, "mine", &json!({"skill": "my-style"}));
        assert_eq!(
            said["mine"],
            json!({"skill": "my-style", "gone": "", "said": "", "choices": [["", "None"], ["my-style", "my-style"]]}),
            "{said}"
        );
        std::fs::remove_dir_all(w.s.home().join(".claude/skills/my-style")).unwrap();
        let listed = server.get(&format!("{LIST}?t={}", server.token)).json();
        assert_eq!(
            listed["mine"]["gone"], "your skill is gone: my-style",
            "{listed}"
        );
        let (_, said) = change(&server, "mine", &json!({"skill": ""}));
        assert_eq!(said["mine"]["skill"], "", "{said}");

        // each change is a line in the settings log
        let log = std::fs::read_to_string(state.join("logs/settings.log")).unwrap();
        for line in [
            "config changed: your instructions: text use-assertj-never-hamcrest (Every repo) added",
            "config changed: your instructions: file ",
            "config changed: your instructions: skill my-style (Every repo) added",
            "config changed: your instructions: text use-assertj-never-hamcrest (ops) edited",
            "config changed: your instructions: text use-assertj-never-hamcrest (ops) removed",
            "config changed: Start in my session: my-style",
            "config changed: Start in my session: none",
        ] {
            assert!(log.contains(line), "{line}\n{log}");
        }
        server.stop();
    }

    #[test]
    fn a_draft_is_read_from_its_tickets_folder_alone() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let folder = w.s.state().join("tickets/PRJ-2121");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("jira-comment-PRJ-2121.md"), "Done in #172\n").unwrap();
        std::fs::write(w.s.state().join("tickets/secret.md"), "not yours\n").unwrap();
        let server = serve(&w, "drafts");
        let read = |query: &str| {
            let reply = server.get(&format!("/api/tickets/draft?{query}&t={}", server.token));
            (reply.code, reply.json())
        };

        let (code, said) = read("key=PRJ-2121&name=jira-comment-PRJ-2121.md");
        assert_eq!(code, 200, "{said}");
        assert_eq!(said["text"], "Done in #172\n");
        assert_eq!(said["name"], "jira-comment-PRJ-2121.md");
        let (code, said) = read("key=PRJ-2121&name=gone.md");
        assert_eq!(
            (code, said["message"].as_str()),
            (404, Some("Draft not found: gone.md"))
        );
        for query in [
            "key=PRJ-2121&name=..%2Fsecret.md",
            "key=..&name=secret.md",
            "key=PRJ-2121&name=a.txt",
        ] {
            let (code, said) = read(query);
            assert_eq!(code, 400, "{query}: {said}");
            assert_eq!(
                said["message"],
                "Name a ticket's key and a draft's file name"
            );
        }
        server.stop();
    }
}

mod tickets_jira {
    //! My tickets and Jira moves, end to end: `prw` run as a program in the sandbox with the fake Jira, the fake gh. A
    //! check reads the sprint's tickets and their statuses; Its PR opens moves a ticket by two transitions to Pending; a
    //! status no path reaches moves nothing and the row says why; "Can QA test it: No" moves to Closed at the merge; Ask
    //! me puts a question on the row and Move moves it; a failed move is one line in Errors, tried again at the next
    //! check; and the fake Jira saw no other write.
    use crate::common;

    use common::ghworld::{commit_checks, node, open_prs, open_prs_with};
    use common::jiraworld::{
        base, board, check, issue, page, sandbox, sandbox_full, start, SEARCH,
    };
    use common::server::Server;
    use common::shape::reads;
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::{FakeJira, Sandbox};

    fn transitions(listed: &[(&str, &str, &str, &str)]) -> String {
        let moves: Vec<Value> = listed
        .iter()
        .map(|(id, name, to, category)| json!({"id": id, "name": name, "to": {"name": to, "statusCategory": {"key": category}}}))
        .collect();
        json!({"transitions": moves}).to_string()
    }

    fn ticket_status(name: &str, category: &str) -> String {
        json!({"fields": {"status": {"name": name, "statusCategory": {"key": category}},
        "issuetype": {"name": "Task"}, "project": {"key": "PRJ"}}})
        .to_string()
    }

    fn status_comment(says: &str) -> String {
        let text = format!("Status\nCan QA test it: {says}. Only code.");
        json!({"total": 1, "comments": [{"id": "5", "created": "2026-10-28T09:00:00.000+0000", "author": {"displayName": "Me"},
        "body": {"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": text}]}]}}]})
    .to_string()
    }

    /// A status comment in the shape the skill writes: a "Status" heading, then a "For QA" heading with `under` as paragraphs.
    fn skill_status_comment(under: &[&str]) -> String {
        let block = |kind: &str, text: &str| json!({"type": kind, "content": [{"type": "text", "text": text}]});
        let mut content = vec![block("heading", "Status"), block("paragraph", "Done.")];
        content.push(block("heading", "For QA"));
        content.extend(under.iter().map(|line| block("paragraph", line)));
        json!({"total": 1, "comments": [{"id": "5", "created": "2026-10-28T09:00:00.000+0000", "author": {"displayName": "Me"},
        "body": {"type": "doc", "content": content}}]})
        .to_string()
    }

    fn moves(pr: (&str, &str), merge: (&str, &str), story: (&str, &str)) -> Value {
        let one = |(status, how): (&str, &str)| json!({"status": status, "how": how});
        json!({"start": {"status": "—", "how": "auto"}, "pr": one(pr), "merge": one(merge), "story": one(story)})
    }

    /// GitHub: your PR 167 for PRJ-2, open or merged.
    fn pr(s: &Sandbox, merged: bool) {
        open_prs(
            s,
            &[(
                167,
                node(
                    167,
                    "me",
                    "PRJ-2 Add the thing",
                    json!({"merged": merged, "closed": merged}),
                ),
            )],
        );
    }

    /// PRJ-2's session plans before anyone has a PR on it: the rule keeps a plan session off a ticket someone is on.
    fn session_planned(s: &Sandbox) {
        for (event, by) in [("plan", "session:t"), ("written", "session:t")] {
            let run = s.prw(&["state", "move", "step", "PRJ-2", event, "--by", by]);
            assert_eq!(run.code, 0, "{event}: {}", run.err);
        }
    }

    /// PRJ-2's session reports its PR: the step walks to "pr", as the session's own `step` words do.
    fn session_opened_pr(s: &Sandbox) {
        for (event, by) in [
            ("build_it", "you"),
            ("test", "session:t"),
            ("pr_opened", "session:t"),
        ] {
            let run = s.prw(&["state", "move", "step", "PRJ-2", event, "--by", by]);
            assert_eq!(run.code, 0, "{event}: {}", run.err);
        }
    }

    /// PRJ-2's kept step word, "" before any step.
    fn step_of(s: &Sandbox) -> String {
        let list = s.prw(&["state", "list", "step", "--json"]).json();
        list["states"]
            .as_array()
            .unwrap()
            .iter()
            .find(|one| one["key"] == "PRJ-2")
            .map_or(String::new(), |one| {
                one["state"].as_str().unwrap_or("").to_string()
            })
    }

    /// PRJ-2 walked to Moving in Jira by the words each step takes, from the step it is on: its plan, build and PR by
    /// its session, its last merge by the check, its delivery by its session.
    fn at_moving(s: &Sandbox) {
        const WALK: [(&str, &str, &str); 7] = [
            ("", "plan", "session:t"),
            ("plan", "written", "session:t"),
            ("plan_ready", "build_it", "you"),
            ("build", "test", "session:t"),
            ("test", "pr_opened", "session:t"),
            ("pr", "merged", "check"),
            ("finishing", "delivered", "session:t"),
        ];
        let at = step_of(s);
        let from = WALK.iter().position(|(from, ..)| *from == at);
        for (_, event, by) in &WALK[from.unwrap_or(WALK.len())..] {
            let run = s.prw(&["state", "move", "step", "PRJ-2", event, "--by", by]);
            assert_eq!(run.code, 0, "{event}: {}", run.err);
        }
    }

    /// GitHub: your PR 167 for PRJ-2 merged, and PRJ-2 at Moving in Jira.
    fn merged(s: &Sandbox) {
        at_moving(s);
        pr(s, true);
    }

    fn sent(jira: &FakeJira) -> Vec<(String, String)> {
        jira.writes()
            .iter()
            .map(|one| {
                (
                    one.path.clone(),
                    serde_json::from_str::<Value>(&one.body).map_or(String::new(), |b| {
                        b["transition"]["id"].as_str().unwrap_or("").to_string()
                    }),
                )
            })
            .collect()
    }

    fn tab(s: &Sandbox) -> Value {
        s.prw(&["tickets", "--json"]).json()
    }

    fn row<'a>(tab: &'a Value, key: &str) -> &'a Value {
        tab["groups"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|group| group["rows"].as_array().unwrap())
            .find(|row| row["key"] == key)
            .unwrap_or_else(|| panic!("{key} is on the tab: {tab:#}"))
    }

    #[test]
    fn an_open_pr_moves_a_ticket_to_pending_only_once_a_session_reported_it() {
        let mine = [issue(
            "PRJ-2",
            "Add the thing",
            "Task",
            ("In Progress", "indeterminate"),
            Some("active"),
        )];
        let mut routes = base(&mine);
        routes.extend([
            (SEARCH.into(), page(&mine)),
            (SEARCH.into(), page(&[])),
            (
                "GET /rest/api/3/issue/PRJ-2?fields=status,issuetype,project".into(),
                ticket_status("In Progress", "indeterminate"),
            ),
            (
                "GET /rest/api/3/issue/PRJ-2/transitions".into(),
                transitions(&[("21", "Pend", "Pending", "indeterminate")]),
            ),
            (
                "POST /rest/api/3/issue/PRJ-2/transitions".into(),
                String::new(),
            ),
        ]);
        let jira = start(&routes);
        let s = sandbox(
            &jira,
            moves(("Pending", "auto"), ("—", "auto"), ("—", "auto")),
        );
        session_planned(&s);
        pr(&s, false);
        check(&s);
        assert!(
            jira.writes().is_empty(),
            "an open PR with no session of PR Watch moves nothing: {:?}",
            jira.writes()
        );
        session_opened_pr(&s);
        check(&s);
        assert_eq!(
            sent(&jira),
            [(
                "/rest/api/3/issue/PRJ-2/transitions".to_string(),
                "21".to_string()
            )],
            "the session's PR is one transition"
        );
    }

    #[test]
    fn my_tickets_list_the_sprint_and_its_pr_opens_moves_a_ticket_by_two_transitions() {
        let mine = [
            issue(
                "PRJ-1",
                "The story",
                "Story",
                ("In Progress", "indeterminate"),
                Some("active"),
            ),
            issue(
                "PRJ-2",
                "Add the thing",
                "Task",
                ("To Do", "new"),
                Some("active"),
            ),
            issue(
                "PRJ-3",
                "Done thing",
                "Task",
                ("Done", "done"),
                Some("active"),
            ),
        ];
        let mut pending = mine.clone();
        pending[1]["fields"]["status"] =
            json!({"name": "Pending", "statusCategory": {"key": "indeterminate"}});
        let mut routes = base(&mine);
        routes.extend([
            (
                SEARCH.into(),
                page(&[json!({"key": "PRJ-9", "fields": {"status": {"name": "In Progress"}}})]),
            ),
            // the next check reads the same two pages, PRJ-2 now at Pending
            (SEARCH.into(), page(&pending)),
            (SEARCH.into(), page(&[])),
            (
                "GET /rest/api/3/issue/PRJ-2?fields=status,issuetype,project".into(),
                ticket_status("To Do", "new"),
            ),
            (
                "GET /rest/api/3/issue/PRJ-2/transitions".into(),
                transitions(&[("11", "Start", "In Progress", "indeterminate")]),
            ),
            (
                "GET /rest/api/3/issue/PRJ-2/transitions".into(),
                transitions(&[("21", "Pend", "Pending", "indeterminate")]),
            ),
            (
                "GET /rest/api/3/issue/PRJ-9/transitions".into(),
                transitions(&[("21", "Pend", "Pending", "indeterminate")]),
            ),
            (
                "POST /rest/api/3/issue/PRJ-2/transitions".into(),
                String::new(),
            ),
        ]);
        let jira = start(&routes);
        let s = sandbox(
            &jira,
            moves(
                ("Pending", "auto"),
                ("Closed", "auto"),
                ("Ready to Test", "ask"),
            ),
        );
        session_planned(&s);
        pr(&s, false);
        session_opened_pr(&s);

        let done = check(&s);
        assert_eq!(done["jira"]["state"], "done", "{done}");
        // two transitions, one after the other, and no other write
        assert_eq!(
            sent(&jira),
            [
                (
                    "/rest/api/3/issue/PRJ-2/transitions".to_string(),
                    "11".to_string()
                ),
                (
                    "/rest/api/3/issue/PRJ-2/transitions".to_string(),
                    "21".to_string()
                ),
            ]
        );
        // My tickets lists the sprint's tickets with their statuses
        let shown = tab(&s);
        reads(&shown, "tickets");
        assert_eq!(shown["groups"][0]["title"], "Sprint 42");
        assert_eq!(row(&shown, "PRJ-1")["status"], "In Progress");
        assert_eq!(
            row(&shown, "PRJ-2")["now"]["text"],
            "#167 open · waits for GitHub"
        );
        assert_eq!(row(&shown, "PRJ-3")["status"], "Done");
        assert_eq!(row(&shown, "PRJ-2")["points"], "3 pts");
        // the point is final: the next check moves nothing more
        check(&s);
        assert_eq!(jira.writes().len(), 2);
        // the same through the page's addresses
        let server = Server::start(&s, &[]);
        reads(
            &server.api("GET", "/api/tickets", &json!({})).json(),
            "tickets",
        );
        reads(
            &server
                .api("GET", "/api/tickets/groups?keys=PRJ-2,PRJ-7", &json!({}))
                .json(),
            "ticketgroups",
        );
        let groups = server
            .api("GET", "/api/tickets/groups?keys=PRJ-2,PRJ-7", &json!({}))
            .json();
        assert_eq!(groups["tickets"]["PRJ-2"]["listed"], true);
        assert_eq!(groups["tickets"]["PRJ-7"]["listed"], false);
        reads(
            &server
                .api("GET", "/api/tickets/jiramoves", &json!({}))
                .json(),
            "jiramoves",
        );
        let shown = server
            .api("POST", "/api/tickets/jiramoves/read", &json!({}))
            .json();
        assert_eq!(
            shown["names"],
            json!([
                "To Do",
                "In Progress",
                "Pending",
                "Ready to Test",
                "Verified on Dev",
                "Closed",
                "Blocked"
            ])
        );
        assert_eq!(
            shown["rows"]["pr"],
            json!({"status": "Pending", "how": "auto"})
        );
        server.stop();
    }

    #[test]
    fn a_status_no_path_reaches_moves_nothing_and_the_row_says_why() {
        let mut routes = base(&[issue(
            "PRJ-2",
            "Add the thing",
            "Task",
            ("To Do", "new"),
            Some("active"),
        )]);
        routes.extend([
            (
                SEARCH.into(),
                page(&[json!({"key": "PRJ-9", "fields": {"status": {"name": "In Progress"}}})]),
            ),
            (
                "GET /rest/api/3/issue/PRJ-2?fields=status,issuetype,project".into(),
                ticket_status("To Do", "new"),
            ),
            (
                "GET /rest/api/3/issue/PRJ-2/transitions".into(),
                transitions(&[("11", "Start", "In Progress", "indeterminate")]),
            ),
            (
                "GET /rest/api/3/issue/PRJ-9/transitions".into(),
                transitions(&[("12", "Block", "Blocked", "indeterminate")]),
            ),
        ]);
        let jira = start(&routes);
        let s = sandbox(
            &jira,
            moves(
                ("Pending", "auto"),
                ("Closed", "auto"),
                ("Ready to Test", "ask"),
            ),
        );
        session_planned(&s);
        pr(&s, false);
        session_opened_pr(&s);
        check(&s);
        assert!(
            jira.writes().is_empty(),
            "no path: no write: {:?}",
            jira.writes()
        );
        let shown = tab(&s);
        let said = &row(&shown, "PRJ-2")["jira"];
        assert_eq!(said["stuck"], true, "{shown:#}");
        assert_eq!(said["text"], "Jira has no way from To Do to Pending.");
        assert!(said["hover"]
            .as_str()
            .unwrap()
            .contains("Jira offers In Progress from To Do."));
    }

    #[test]
    fn can_qa_test_it_no_goes_to_closed_at_the_merge_never_ready_to_test() {
        for (says, moved) in [("No", "31"), ("Yes", "41")] {
            let mut routes = base(&[issue(
                "PRJ-2",
                "Add the thing",
                "Task",
                ("Pending", "indeterminate"),
                Some("active"),
            )]);
            routes.extend([
                (
                    "GET /rest/api/3/issue/PRJ-2?fields=status,issuetype,project".into(),
                    ticket_status("Pending", "indeterminate"),
                ),
                (
                    "GET /rest/api/3/issue/PRJ-2/comment?startAt=0&maxResults=100&orderBy=-created"
                        .into(),
                    status_comment(says),
                ),
                (
                    "GET /rest/api/3/issue/PRJ-2/transitions".into(),
                    transitions(&[
                        ("31", "Close", "Closed", "done"),
                        ("41", "Test", "Ready to Test", "indeterminate"),
                    ]),
                ),
                (
                    "POST /rest/api/3/issue/PRJ-2/transitions".into(),
                    String::new(),
                ),
            ]);
            let jira = start(&routes);
            // the PR opened before: only the story point of its merge is wanted here
            let s = sandbox(
                &jira,
                moves(("—", "auto"), ("—", "auto"), ("Ready to Test", "auto")),
            );
            merged(&s);
            check(&s);
            assert_eq!(
                sent(&jira),
                [(
                    "/rest/api/3/issue/PRJ-2/transitions".to_string(),
                    moved.to_string()
                )],
                "QA says {says}"
            );
        }
    }

    #[test]
    fn the_for_qa_heading_with_no_under_it_goes_to_closed_and_steps_under_it_go_to_ready_to_test() {
        let steps = ["Open the page.", "No spinner shows."];
        for (under, moved) in [
            (&["No: only test code changes"][..], "31"),
            (&steps[..], "41"),
        ] {
            let mut routes = base(&[issue(
                "PRJ-2",
                "Add the thing",
                "Task",
                ("Pending", "indeterminate"),
                Some("active"),
            )]);
            routes.extend([
                (
                    "GET /rest/api/3/issue/PRJ-2?fields=status,issuetype,project".into(),
                    ticket_status("Pending", "indeterminate"),
                ),
                (
                    "GET /rest/api/3/issue/PRJ-2/comment?startAt=0&maxResults=100&orderBy=-created"
                        .into(),
                    skill_status_comment(under),
                ),
                (
                    "GET /rest/api/3/issue/PRJ-2/transitions".into(),
                    transitions(&[
                        ("31", "Close", "Closed", "done"),
                        ("41", "Test", "Ready to Test", "indeterminate"),
                    ]),
                ),
                (
                    "POST /rest/api/3/issue/PRJ-2/transitions".into(),
                    String::new(),
                ),
            ]);
            let jira = start(&routes);
            let s = sandbox(
                &jira,
                moves(("—", "auto"), ("—", "auto"), ("Ready to Test", "auto")),
            );
            merged(&s);
            check(&s);
            assert_eq!(
                sent(&jira),
                [(
                    "/rest/api/3/issue/PRJ-2/transitions".to_string(),
                    moved.to_string()
                )],
                "under the heading: {under:?}"
            );
        }
    }

    /// A Task under an epic is a lone ticket, not a subtask of a story: its own comment says No, so it goes to Closed.
    #[test]
    fn a_task_under_an_epic_is_a_lone_ticket_and_can_qa_test_it_no_closes_it() {
        for how in ["auto", "ask"] {
            let mut task = issue(
                "PRJ-2",
                "Add the thing",
                "Task",
                ("Pending", "indeterminate"),
                Some("active"),
            );
            task["fields"]["parent"] =
                json!({"key": "PRJ-1199", "fields": {"summary": "The epic"}});
            let mut routes = base(&[task]);
            routes.extend([
                (
                    "GET /rest/api/3/issue/PRJ-2?fields=status,issuetype,project".into(),
                    ticket_status("Pending", "indeterminate"),
                ),
                (
                    "GET /rest/api/3/issue/PRJ-2/comment?startAt=0&maxResults=100&orderBy=-created"
                        .into(),
                    status_comment("No"),
                ),
                (
                    "GET /rest/api/3/issue/PRJ-2/transitions".into(),
                    transitions(&[
                        ("31", "Close", "Closed", "done"),
                        ("41", "Test", "Ready to Test", "indeterminate"),
                    ]),
                ),
                (
                    "POST /rest/api/3/issue/PRJ-2/transitions".into(),
                    String::new(),
                ),
            ]);
            let jira = start(&routes);
            let s = sandbox(
                &jira,
                moves(("—", "auto"), ("—", "auto"), ("Ready to Test", how)),
            );
            merged(&s);
            check(&s);
            if how == "auto" {
                assert_eq!(
                    sent(&jira),
                    [(
                        "/rest/api/3/issue/PRJ-2/transitions".to_string(),
                        "31".to_string()
                    )]
                );
            } else {
                assert!(jira.writes().is_empty(), "Ask me sends nothing yet");
                let shown = tab(&s);
                let asked = &row(&shown, "PRJ-2")["jira"];
                assert!(
                    asked["text"]
                        .as_str()
                        .unwrap()
                        .ends_with("Move it to Closed?"),
                    "{shown:#}"
                );
            }
        }
    }

    #[test]
    fn ask_me_puts_a_question_on_the_row_and_move_moves_it() {
        let build = |routes: &mut Vec<(String, String)>| {
            routes.extend([
                (
                    "GET /rest/api/3/issue/PRJ-2?fields=status,issuetype,project".into(),
                    ticket_status("To Do", "new"),
                ),
                (
                    "GET /rest/api/3/issue/PRJ-2/transitions".into(),
                    transitions(&[("21", "Pend", "Pending", "indeterminate")]),
                ),
                (
                    "POST /rest/api/3/issue/PRJ-2/transitions".into(),
                    String::new(),
                ),
            ]);
        };
        for yes in [false, true] {
            let mine = [issue(
                "PRJ-2",
                "Add the thing",
                "Task",
                ("To Do", "new"),
                Some("active"),
            )];
            let mut routes = base(&mine);
            routes.extend([(SEARCH.into(), page(&mine)), (SEARCH.into(), page(&[]))]);
            build(&mut routes);
            let jira = start(&routes);
            let s = sandbox(
                &jira,
                moves(("Pending", "ask"), ("—", "auto"), ("—", "auto")),
            );
            session_planned(&s);
            pr(&s, false);
            session_opened_pr(&s);
            check(&s);
            // Ask me: a question on the row, and nothing sent until you press
            let shown = tab(&s);
            let asked = &row(&shown, "PRJ-2")["jira"];
            assert_eq!(asked["ask"]["point"], "pr", "{shown:#}");
            assert!(asked["text"]
                .as_str()
                .unwrap()
                .ends_with("Move it to Pending?"));
            assert!(jira.writes().is_empty());
            let server = Server::start(&s, &[]);
            let said = server
                .api(
                    "POST",
                    "/api/tickets/jiramove",
                    &json!({"key": "PRJ-2", "point": "pr", "yes": yes}),
                )
                .json();
            assert_eq!(said["ok"], true, "{said}");
            server.stop();
            if yes {
                assert_eq!(
                    sent(&jira),
                    [(
                        "/rest/api/3/issue/PRJ-2/transitions".to_string(),
                        "21".to_string()
                    )]
                );
            } else {
                assert!(jira.writes().is_empty(), "Not now sends nothing");
                check(&s);
                assert!(jira.writes().is_empty(), "and it is not asked again");
            }
        }
    }

    #[test]
    fn a_failed_move_is_one_line_in_errors_and_tried_again_at_the_next_check() {
        let mine = [issue(
            "PRJ-2",
            "Add the thing",
            "Task",
            ("To Do", "new"),
            Some("active"),
        )];
        let mut routes = base(&mine);
        routes.extend([
            (SEARCH.into(), page(&mine)),
            (SEARCH.into(), page(&[])),
            (
                "GET /rest/api/3/issue/PRJ-2?fields=status,issuetype,project".into(),
                ticket_status("To Do", "new"),
            ),
            (
                "GET /rest/api/3/issue/PRJ-2/transitions".into(),
                transitions(&[("21", "Pend", "Pending", "indeterminate")]),
            ),
            // no route for the POST: Jira answers 404
        ]);
        let jira = start(&routes);
        let s = sandbox(
            &jira,
            moves(("Pending", "auto"), ("—", "auto"), ("—", "auto")),
        );
        session_planned(&s);
        pr(&s, false);
        session_opened_pr(&s);
        check(&s);
        assert_eq!(jira.writes().len(), 1, "one attempt and no other write");
        let errors = move_lines(&s);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(
            errors[0].contains("PRJ-2: its move to Pending in Jira failed"),
            "{errors:?}"
        );
        check(&s);
        assert_eq!(
            jira.writes().len(),
            2,
            "tried again at the next check, never kept as done"
        );
        let again = move_lines(&s);
        assert_eq!(again.len(), 1, "still one line: {again:?}");
    }

    /// The open lines in Errors about PRJ-2's move. Another line (a slow machine can make a check report its own) is not
    /// this test's to count.
    fn move_lines(s: &Sandbox) -> Vec<String> {
        s.prw(&["errors", "--json"]).json()["errors"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|one| one["message"].as_str())
            .filter(|message| message.starts_with("PRJ-2:"))
            .map(String::from)
            .collect()
    }

    #[test]
    fn with_no_login_the_tab_asks_to_connect_jira_and_no_check_reads_jira() {
        let jira = FakeJira::start(&[]);
        let s = Sandbox::new(PRW);
        s.config(&json!({"me": "me", "jira_site": jira.url, "repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string());
        pr(&s, false);
        let done = check(&s);
        assert_eq!(done["jira"]["state"], "skipped");
        let shown = tab(&s);
        assert_eq!(shown["login"], false);
        assert_eq!(shown["note"], "Connect Jira to see your tickets.");
        assert!(jira.seen().is_empty());
    }

    /// PRJ-2, a Task in sprint 42 at `status`, with a merged PR and the story point asked; the read says `read` (a status).
    fn story_world(
        read: &[(&str, &str)],
        live: (&str, &str),
        qa: &[&str],
        with_board: bool,
    ) -> (FakeJira, Sandbox) {
        let (jira, s) = story_world_bare(read, live, qa, with_board);
        merged(&s);
        (jira, s)
    }

    /// `story_world` before PRJ-2 has any step: a ticket PR Watch's session never worked.
    fn story_world_bare(
        read: &[(&str, &str)],
        live: (&str, &str),
        qa: &[&str],
        with_board: bool,
    ) -> (FakeJira, Sandbox) {
        let mut routes = base(&[issue(
            "PRJ-2",
            "Add the thing",
            "Task",
            read[0],
            Some("active"),
        )]);
        for later in &read[1..] {
            routes.extend([
                (
                    SEARCH.into(),
                    page(&[issue(
                        "PRJ-2",
                        "Add the thing",
                        "Task",
                        *later,
                        Some("active"),
                    )]),
                ),
                (SEARCH.into(), page(&[])),
            ]);
        }
        routes.push((
            "GET /rest/api/3/issue/PRJ-2?fields=status,issuetype,project".into(),
            ticket_status(live.0, live.1),
        ));
        for says in qa {
            let body = if *says == "fail" {
                "500 {}".to_string()
            } else {
                status_comment(says)
            };
            routes.push((
                "GET /rest/api/3/issue/PRJ-2/comment?startAt=0&maxResults=100&orderBy=-created"
                    .into(),
                body,
            ));
        }
        routes.extend([
            (
                "GET /rest/api/3/issue/PRJ-2/transitions".into(),
                transitions(&[
                    ("41", "Test", "Ready to Test", "indeterminate"),
                    ("31", "Close", "Closed", "done"),
                ]),
            ),
            (
                "POST /rest/api/3/issue/PRJ-2/transitions".into(),
                String::new(),
            ),
        ]);
        if with_board {
            routes.extend(board());
        }
        let jira = start(&routes);
        let s = sandbox(
            &jira,
            moves(("—", "auto"), ("—", "auto"), ("Ready to Test", "ask")),
        );
        (jira, s)
    }

    /// The lone PRJ-2 at Pending, its story row `how` ("ask" or "auto") and QA's note saying Yes, its PR 167 open.
    fn held_world(how: &str) -> (FakeJira, Sandbox) {
        held_world_of(how, false)
    }

    /// `held_world`, the Task PRJ-2 a subtask of the story PRJ-1 (also yours) when `subtask`: the story point is then PRJ-1's.
    fn held_world_of(how: &str, subtask: bool) -> (FakeJira, Sandbox) {
        held_world_noted(how, subtask, &[status_comment("Yes")])
    }

    /// `held_world_of` with the story's status comments `notes`: each check reads the next (the last repeats).
    fn held_world_noted(how: &str, subtask: bool, notes: &[String]) -> (FakeJira, Sandbox) {
        let target = if subtask { "PRJ-1" } else { "PRJ-2" };
        let mine = || {
            let mut mine = vec![issue(
                "PRJ-2",
                "Add the thing",
                if subtask { "Sub-task" } else { "Task" },
                ("Pending", "indeterminate"),
                Some("active"),
            )];
            if subtask {
                mine[0]["fields"]["parent"] =
                    json!({"key": "PRJ-1", "fields": {"summary": "The story"}});
                mine.push(issue(
                    "PRJ-1",
                    "The story",
                    "Story",
                    ("Pending", "indeterminate"),
                    Some("active"),
                ));
            }
            mine
        };
        let mut routes = base(&mine());
        // one more read of the sprint for each later check
        for _ in 0..3 {
            routes.extend([(SEARCH.into(), page(&mine())), (SEARCH.into(), page(&[]))]);
        }
        routes.push((
            format!("GET /rest/api/3/issue/{target}?fields=status,issuetype,project"),
            ticket_status("Pending", "indeterminate"),
        ));
        for note in notes {
            routes.push((
                format!(
                    "GET /rest/api/3/issue/{target}/comment?startAt=0&maxResults=100&orderBy=-created"
                ),
                note.clone(),
            ));
        }
        routes.extend([
            (
                format!("GET /rest/api/3/issue/{target}/transitions"),
                transitions(&[("41", "Test", "Ready to Test", "indeterminate")]),
            ),
            (
                format!("POST /rest/api/3/issue/{target}/transitions"),
                String::new(),
            ),
        ]);
        routes.extend(board());
        let jira = start(&routes);
        let s = sandbox(
            &jira,
            moves(("—", "auto"), ("—", "auto"), ("Ready to Test", how)),
        );
        session_planned(&s);
        pr(&s, false);
        session_opened_pr(&s);
        (jira, s)
    }

    /// GitHub: PR 167 merged at commit m167, whose check runs on main are `runs` (conclusions; "" for one that goes).
    fn merged_with_run(s: &Sandbox, conclusion: &str) {
        merged_pr(s, conclusion);
        at_moving(s);
    }

    /// `merged_with_run` for a ticket with no step: only the GitHub side.
    fn merged_pr(s: &Sandbox, conclusion: &str) {
        let runs = if conclusion == "none" {
            json!([])
        } else {
            let (status, conclusion) = match conclusion {
                "" => ("in_progress", Value::Null),
                done => ("completed", json!(done)),
            };
            json!([{"name": "build", "status": status, "conclusion": conclusion,
                "url": "https://ci.test/run/9", "sha": "m167abc1234", "started": null,
                "completed": "2026-11-12T10:40:00Z"}])
        };
        let merged = node(
            167,
            "me",
            "PRJ-2 Add the thing",
            json!({"merged": true, "closed": true, "mergeCommit": {"oid": "m167abc1234"},
                "mergedAt": "2026-11-12T10:33:00Z"}),
        );
        open_prs_with(
            s,
            &[(167, merged)],
            vec![commit_checks("m167abc1234", runs)],
        );
    }

    #[test]
    fn a_merge_whose_main_run_still_goes_moves_and_asks_nothing() {
        for how in ["ask", "auto"] {
            let (jira, s) = held_world(how);
            check(&s);
            merged_with_run(&s, "");
            check(&s);
            let shown = tab(&s);
            let said = &row(&shown, "PRJ-2")["jira"];
            assert!(said["ask"].is_null(), "{how}: {shown:#}");
            assert_eq!(
                said["text"], "Waits for main's run of m167abc · its build job running",
                "{how}: {shown:#}"
            );
            assert_eq!(said["href"], "https://ci.test/run/9", "{how}: {shown:#}");
            assert!(jira.writes().is_empty(), "{how}: nothing sent");
        }
    }

    #[test]
    fn a_green_main_run_moves_the_story_or_asks() {
        let (jira, s) = held_world("auto");
        merged_with_run(&s, "success");
        check(&s);
        assert_eq!(
            sent(&jira),
            [(
                "/rest/api/3/issue/PRJ-2/transitions".to_string(),
                "41".to_string()
            )]
        );
        let (jira, s) = held_world("ask");
        merged_with_run(&s, "success");
        check(&s);
        let shown = tab(&s);
        let said = &row(&shown, "PRJ-2")["jira"];
        assert_eq!(said["ask"]["point"], "story", "{shown:#}");
        assert!(said["text"]
            .as_str()
            .unwrap()
            .ends_with("Move it to Ready to Test?"));
        assert!(jira.writes().is_empty());
    }

    const NO_NOTE: &str = "For QA is empty. Write the note, or does it need none?";

    /// A status comment with no For QA heading at all.
    fn comment_without_for_qa() -> String {
        json!({"total": 1, "comments": [{"id": "5", "created": "2026-10-28T09:00:00.000+0000", "author": {"displayName": "Me"},
        "body": {"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Status\nDone."}]}]}}]})
        .to_string()
    }

    fn no_comment() -> String {
        json!({"total": 0, "comments": []}).to_string()
    }

    /// The row of PRJ-2 asks for the QA note: the words, the note mark and the link, and nothing was sent.
    fn asks_for_the_note(jira: &FakeJira, s: &Sandbox, link: &str, why: &str) {
        let shown = tab(s);
        let said = &row(&shown, "PRJ-2")["jira"];
        assert_eq!(said["text"], NO_NOTE, "{why}: {shown:#}");
        assert_eq!(said["ask"]["note"], true, "{why}: {shown:#}");
        assert_eq!(said["ask"]["point"], "story", "{why}: {shown:#}");
        assert_eq!(said["href"], link, "{why}: {shown:#}");
        assert!(jira.writes().is_empty(), "{why}: nothing sent");
    }

    #[test]
    fn a_story_with_no_qa_note_asks_on_its_row_and_nothing_moves() {
        let page = format!("{}/browse/PRJ-2", "SITE");
        let cases = [
            ("no status comment", no_comment(), false),
            ("no For QA heading", comment_without_for_qa(), true),
            ("nothing under For QA", skill_status_comment(&[]), true),
            (
                "only No: not yet",
                skill_status_comment(&["No: not yet"]),
                true,
            ),
            (
                "only NO: Not Yet in capitals",
                skill_status_comment(&["NO: NOT YET"]),
                true,
            ),
        ];
        for how in ["ask", "auto"] {
            for (why, comment, has_comment) in &cases {
                let (jira, s) = held_world_noted(how, false, std::slice::from_ref(comment));
                merged_with_run(&s, "success");
                check(&s);
                let link = if *has_comment {
                    format!("{}?focusedCommentId=5", page.replace("SITE", &jira.url))
                } else {
                    page.replace("SITE", &jira.url)
                };
                asks_for_the_note(&jira, &s, &link, &format!("{how}, {why}"));
            }
        }
    }

    #[test]
    fn fully_automatic_does_not_answer_the_empty_note_question() {
        let (jira, s) = full_world_with(false, ASK, &skill_status_comment(&[]), true);
        check(&s);
        let link = format!("{}/browse/PRJ-2?focusedCommentId=5", jira.url);
        asks_for_the_note(&jira, &s, &link, "fully automatic");
    }

    #[test]
    fn a_ticket_with_a_subtask_still_open_asks_no_qa_note_question() {
        let (jira, s) = full_world_open(false, ASK, &skill_status_comment(&[]), false, Sub::Open);
        check(&s);
        let shown = tab(&s);
        let said = &row(&shown, "PRJ-2")["jira"];
        assert_ne!(said["text"], NO_NOTE, "{shown:#}");
        assert!(said["ask"].is_null(), "{shown:#}");
        assert!(jira.writes().is_empty());
    }

    #[test]
    fn a_qa_note_question_asked_before_a_subtask_appeared_goes_at_the_next_check() {
        let (jira, s) = full_world_open(false, ASK, &skill_status_comment(&[]), false, Sub::Later);
        check(&s);
        let link = format!("{}/browse/PRJ-2?focusedCommentId=5", jira.url);
        asks_for_the_note(&jira, &s, &link, "before the subtask");
        check(&s);
        let shown = tab(&s);
        let said = &row(&shown, "PRJ-2")["jira"];
        assert_ne!(said["text"], NO_NOTE, "{shown:#}");
        assert!(said["ask"].is_null(), "{shown:#}");
    }

    #[test]
    fn a_ticket_with_no_subtasks_still_asks_its_qa_note_question() {
        let (jira, s) = full_world_open(false, ASK, &skill_status_comment(&[]), false, Sub::None);
        check(&s);
        let link = format!("{}/browse/PRJ-2?focusedCommentId=5", jira.url);
        asks_for_the_note(&jira, &s, &link, "no subtask");
    }

    #[test]
    fn it_needs_none_moves_the_story_to_the_story_rows_status() {
        let (jira, s) = held_world_noted("ask", false, &[skill_status_comment(&["No: not yet"])]);
        merged_with_run(&s, "success");
        check(&s);
        let server = Server::start(&s, &[]);
        let said = server
            .api(
                "POST",
                "/api/tickets/jiramove",
                &json!({"key": "PRJ-2", "point": "story", "yes": true}),
            )
            .json();
        server.stop();
        assert_eq!(said["ok"], true, "{said}");
        assert_eq!(
            sent(&jira),
            [(
                "/rest/api/3/issue/PRJ-2/transitions".to_string(),
                "41".to_string()
            )]
        );
        let shown = tab(&s);
        assert!(
            row(&shown, "PRJ-2")["jira"].is_null(),
            "the question is answered and gone: {shown:#}"
        );
    }

    #[test]
    fn a_note_written_after_the_question_drops_it_and_moves_or_asks() {
        let written = skill_status_comment(&["1. Open the page.\n2. See it."]);
        let (jira, s) =
            held_world_noted("auto", false, &[skill_status_comment(&[]), written.clone()]);
        merged_with_run(&s, "success");
        check(&s);
        assert!(jira.writes().is_empty());
        check(&s);
        assert_eq!(
            sent(&jira),
            [(
                "/rest/api/3/issue/PRJ-2/transitions".to_string(),
                "41".to_string()
            )]
        );
        let (jira, s) = held_world_noted("ask", false, &[skill_status_comment(&[]), written]);
        merged_with_run(&s, "success");
        check(&s);
        check(&s);
        let shown = tab(&s);
        let said = &row(&shown, "PRJ-2")["jira"];
        assert_eq!(said["ask"]["note"], false, "{shown:#}");
        assert!(said["text"]
            .as_str()
            .unwrap()
            .ends_with("Move it to Ready to Test?"));
        assert!(jira.writes().is_empty());
    }

    #[test]
    fn a_qa_note_with_steps_or_another_why_never_asks_for_the_note() {
        for under in [
            &["1. Open the page.\n2. See it."][..],
            &["No: tests only"],
            &["No: not yet written"],
        ] {
            let (jira, s) = held_world_noted("ask", false, &[skill_status_comment(under)]);
            merged_with_run(&s, "success");
            check(&s);
            let shown = tab(&s);
            let said = &row(&shown, "PRJ-2")["jira"];
            assert_ne!(said["ask"]["note"], true, "{under:?}: {shown:#}");
            assert!(jira.writes().is_empty());
        }
    }

    #[test]
    fn a_merge_commit_with_no_runs_on_main_moves_as_before() {
        let (jira, s) = held_world("ask");
        merged_with_run(&s, "none");
        check(&s);
        assert_eq!(row(&tab(&s), "PRJ-2")["jira"]["ask"]["point"], "story");
        assert!(jira.writes().is_empty());
    }

    #[test]
    fn a_story_at_the_target_that_the_note_closes_still_waits_for_main() {
        let (_jira, s) = story_world(
            &[
                ("Ready to Test", "indeterminate"),
                ("Ready to Test", "indeterminate"),
            ],
            ("Ready to Test", "indeterminate"),
            &["No"],
            true,
        );
        merged_with_run(&s, "");
        check(&s);
        let shown = tab(&s);
        let said = &row(&shown, "PRJ-2")["jira"];
        assert!(said["ask"].is_null(), "{shown:#}");
        assert_eq!(
            said["text"], "Waits for main's run of m167abc · its build job running",
            "{shown:#}"
        );
        assert_eq!(said["href"], "https://ci.test/run/9", "{shown:#}");
    }

    #[test]
    fn a_wait_that_ended_does_not_stay_on_the_row_when_the_note_is_not_read() {
        let (_jira, s) = story_world(
            &[("Pending", "indeterminate"), ("Pending", "indeterminate")],
            ("Pending", "indeterminate"),
            &["fail"],
            true,
        );
        merged_with_run(&s, "");
        check(&s);
        let shown = tab(&s);
        let said = &row(&shown, "PRJ-2")["jira"];
        assert_eq!(
            said["text"],
            "Waits for main's run of m167abc · its build job running"
        );
        assert_eq!(said["href"], "https://ci.test/run/9");
        merged_with_run(&s, "success");
        check(&s);
        let shown = tab(&s);
        let text = row(&shown, "PRJ-2")["jira"]["text"].as_str().unwrap_or("");
        assert!(!text.starts_with("Waits"), "{shown:#}");
    }

    #[test]
    fn a_red_main_run_holds_the_story_and_names_the_run() {
        for how in ["ask", "auto"] {
            let (jira, s) = held_world(how);
            merged_with_run(&s, "failure");
            check(&s);
            let shown = tab(&s);
            let said = &row(&shown, "PRJ-2")["jira"];
            assert!(said["ask"].is_null(), "{how}: {shown:#}");
            assert_eq!(said["text"], "Main's run build is red on m167abc.", "{how}");
            assert_eq!(said["href"], "https://ci.test/run/9", "{how}");
            assert!(jira.writes().is_empty(), "{how}: nothing sent");
        }
    }

    /// API-5717's shape: a lone Task under an epic, merged, main's run not done. Its row stands at Moving in Jira with the
    /// wait on it, not at Done; the move comes with the green run, and the step ends with it.
    #[test]
    fn a_lone_task_waits_at_moving_in_jira_for_mains_run_then_moves_and_is_done() {
        let (jira, s) = held_world("auto");
        merged_with_run(&s, "");
        check(&s);
        assert_eq!(step_of(&s), "moving_jira");
        let shown = tab(&s);
        let said = &row(&shown, "PRJ-2")["jira"];
        assert_eq!(
            said["text"], "Waits for main's run of m167abc · its build job running",
            "{shown:#}"
        );
        assert_eq!(said["href"], "https://ci.test/run/9", "{shown:#}");
        assert!(jira.writes().is_empty(), "nothing moves while the run goes");
        merged_with_run(&s, "success");
        check(&s);
        assert_eq!(
            sent(&jira),
            [(
                "/rest/api/3/issue/PRJ-2/transitions".to_string(),
                "41".to_string()
            )],
            "one transition"
        );
        assert_eq!(step_of(&s), "done");
    }

    #[test]
    fn a_queued_and_a_running_main_job_each_show_their_words_and_link() {
        let env = [
            ("PRW_NOW", "2026-11-16T15:02:00Z"),
            ("PRW_ZONE_OFFSET_MINUTES", "0"),
        ];
        for (status, doing) in [("queued", "queued"), ("in_progress", "running")] {
            let (_jira, s) = held_world("auto");
            let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
            db.execute(
                "INSERT OR REPLACE INTO serve (name, value) VALUES (?1, ?2)",
                [
                    "note:ticket-work:PRJ-2".to_string(),
                    json!({"repo": "orders", "folder": s.state().join("orders"), "branch": "PRJ-2"})
                        .to_string(),
                ],
            )
            .unwrap();
            let runs = json!([{"name": "test", "status": status, "conclusion": null,
                "url": "https://ci.test/run/77", "sha": "cf2f95c1234",
                "started": "2026-11-16T14:47:00Z", "completed": null}]);
            let merged = node(
                167,
                "me",
                "PRJ-2 Add the thing",
                json!({"merged": true, "closed": true, "mergeCommit": {"oid": "cf2f95c1234"},
                    "mergedAt": "2026-11-16T14:46:00Z"}),
            );
            open_prs_with(
                &s,
                &[(167, merged)],
                vec![commit_checks("cf2f95c1234", runs)],
            );
            at_moving(&s);
            let run = s.prw_with(&env, "", &["check", "--once", "--json"]);
            assert_eq!(run.code, 0, "{status}: {}", run.err);

            let shown = tab(&s);
            let item = row(&shown, "PRJ-2");
            let expected =
                format!("Waits for main's run of cf2f95c · its test job {doing} since 14:47");
            assert_eq!(item["jira"]["text"], expected, "{status}: {shown:#}");
            assert_eq!(
                item["jira"]["href"], "https://ci.test/run/77",
                "{status}: {shown:#}"
            );
            assert_eq!(
                item["card"]["say"],
                format!(
                    "moving in Jira · waits for main's run of cf2f95c · its test job {doing} since 14:47"
                ),
                "{status}: {shown:#}"
            );
        }
    }

    /// The maintainer moved the ticket past the story row's status by hand: nothing is sent, and the step goes on to Done.
    #[test]
    fn a_hand_move_ahead_is_left_alone_and_the_step_goes_to_done() {
        let ahead = ("Verified on Dev", "indeterminate");
        let (jira, s) = story_world(&[ahead, ahead], ahead, &["Yes"], true);
        merged_with_run(&s, "success");
        check(&s);
        assert!(jira.writes().is_empty(), "{:?}", jira.writes());
        assert_eq!(step_of(&s), "done");
    }

    /// A failed Jira call at Moving in Jira is one line in Errors and the step stays, tried again at the next check.
    #[test]
    fn a_failed_move_keeps_the_step_at_moving_in_jira_and_records_an_error() {
        let mine = [issue(
            "PRJ-2",
            "Add the thing",
            "Task",
            ("Pending", "indeterminate"),
            Some("active"),
        )];
        let mut routes = base(&mine);
        routes.extend([
            (SEARCH.into(), page(&mine)),
            (SEARCH.into(), page(&[])),
            (
                "GET /rest/api/3/issue/PRJ-2?fields=status,issuetype,project".into(),
                ticket_status("Pending", "indeterminate"),
            ),
            (
                "GET /rest/api/3/issue/PRJ-2/comment?startAt=0&maxResults=100&orderBy=-created"
                    .into(),
                status_comment("Yes"),
            ),
            (
                "GET /rest/api/3/issue/PRJ-2/transitions".into(),
                transitions(&[("41", "Test", "Ready to Test", "indeterminate")]),
            ),
            // no route for the POST: Jira answers 404
        ]);
        routes.extend(board());
        let jira = start(&routes);
        let s = sandbox(
            &jira,
            moves(("—", "auto"), ("—", "auto"), ("Ready to Test", "auto")),
        );
        at_moving(&s);
        merged_with_run(&s, "none");
        check(&s);
        assert_eq!(jira.writes().len(), 1, "one attempt");
        assert_eq!(step_of(&s), "moving_jira");
        let errors = move_lines(&s);
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("its move to Ready to Test in Jira failed"));
        assert_eq!(row(&tab(&s), "PRJ-2")["jira"]["failed"], true);
        check(&s);
        assert_eq!(jira.writes().len(), 2, "tried again at the next check");
        assert_eq!(step_of(&s), "moving_jira");
        assert_eq!(move_lines(&s).len(), 1, "still one line");
    }

    /// The last subtask of a story of yours: its merge row moves it to Closed (Jira's done), its story row asks. The step
    /// ends only by the move or Not now, so it stands at Moving in Jira with the question when Jira says Done next check.
    #[test]
    fn a_subtasks_closed_jira_does_not_end_the_step_while_its_story_row_asks() {
        let child = |status: (&str, &str)| {
            let mut one = issue("PRJ-2", "Add the thing", "Sub-task", status, Some("active"));
            one["fields"]["parent"] = json!({"key": "PRJ-1", "fields": {"summary": "The story"}});
            one
        };
        let story = issue(
            "PRJ-1",
            "The story",
            "Story",
            ("In Progress", "indeterminate"),
            Some("active"),
        );
        let mut routes = base(&[child(("Pending", "indeterminate")), story.clone()]);
        routes.extend([
            (
                SEARCH.into(),
                page(&[child(("Closed", "done")), story.clone()]),
            ),
            (SEARCH.into(), page(&[])),
        ]);
        for (key, status) in [
            ("PRJ-2", ("Pending", "indeterminate")),
            ("PRJ-1", ("In Progress", "indeterminate")),
        ] {
            for _ in 0..3 {
                routes.push((
                    format!("GET /rest/api/3/issue/{key}?fields=status,issuetype,project"),
                    ticket_status(status.0, status.1),
                ));
                routes.push((
                    format!("GET /rest/api/3/issue/{key}/comment?startAt=0&maxResults=100&orderBy=-created"),
                    status_comment("Yes"),
                ));
            }
        }
        routes.extend([
            (
                "GET /rest/api/3/issue/PRJ-2/transitions".into(),
                transitions(&[("31", "Close", "Closed", "done")]),
            ),
            (
                "GET /rest/api/3/issue/PRJ-1/transitions".into(),
                transitions(&[("41", "Test", "Ready to Test", "indeterminate")]),
            ),
            (
                "POST /rest/api/3/issue/PRJ-2/transitions".into(),
                String::new(),
            ),
            (
                "POST /rest/api/3/issue/PRJ-1/transitions".into(),
                String::new(),
            ),
        ]);
        routes.extend(board());
        let jira = start(&routes);
        let s = sandbox(
            &jira,
            moves(("—", "auto"), ("Closed", "auto"), ("Ready to Test", "ask")),
        );
        at_moving(&s);
        merged_with_run(&s, "success");
        check(&s);
        assert_eq!(
            sent(&jira).len(),
            1,
            "the merge row moved: {:?}",
            sent(&jira)
        );
        assert_eq!(step_of(&s), "moving_jira");
        check(&s);
        assert_eq!(step_of(&s), "moving_jira", "the story row still asks");
        assert_eq!(sent(&jira).len(), 1, "the story is not moved unasked");
        let shown = tab(&s).to_string();
        assert!(shown.contains("Move it to Ready to Test?"), "{shown}");
    }

    /// A subtask under a story of yours, and the routes of a check that reads `child_status` and the story, with the QA
    /// note "Yes" and each ticket's status read again several times.
    fn subtask_routes(child_status: (&str, &str)) -> Vec<(String, String)> {
        let child = |status: (&str, &str)| {
            let mut one = issue("PRJ-2", "Add the thing", "Sub-task", status, Some("active"));
            one["fields"]["parent"] = json!({"key": "PRJ-1", "fields": {"summary": "The story"}});
            one
        };
        let story = issue(
            "PRJ-1",
            "The story",
            "Story",
            ("In Progress", "indeterminate"),
            Some("active"),
        );
        let mine = [child(child_status), story];
        // each check reads the tickets, then the sprint, so two checks read them twice
        let mut routes = base(&mine);
        routes.extend([(SEARCH.into(), page(&mine)), (SEARCH.into(), page(&[]))]);
        for (key, status) in [
            ("PRJ-2", child_status),
            ("PRJ-1", ("In Progress", "indeterminate")),
        ] {
            for _ in 0..6 {
                routes.push((
                    format!("GET /rest/api/3/issue/{key}?fields=status,issuetype,project"),
                    ticket_status(status.0, status.1),
                ));
                routes.push((
                    format!("GET /rest/api/3/issue/{key}/comment?startAt=0&maxResults=100&orderBy=-created"),
                    status_comment("Yes"),
                ));
            }
        }
        routes.extend([
            (
                "GET /rest/api/3/issue/PRJ-2/transitions".into(),
                transitions(&[("31", "Close", "Closed", "done")]),
            ),
            (
                "GET /rest/api/3/issue/PRJ-1/transitions".into(),
                transitions(&[("41", "Test", "Ready to Test", "indeterminate")]),
            ),
        ]);
        routes.extend(board());
        routes
    }

    /// Not now on the merge row of a subtask's step, when its story row is owed too, leaves the step at Moving in Jira:
    /// the story row is asked at the next check.
    #[test]
    fn not_now_on_one_of_two_moves_still_asks_the_other() {
        let jira = start(&subtask_routes(("Pending", "indeterminate")));
        let s = sandbox(
            &jira,
            moves(("—", "auto"), ("Closed", "ask"), ("Ready to Test", "ask")),
        );
        merged_with_run(&s, "success");
        check(&s);
        let shown = tab(&s);
        assert_eq!(
            row(&shown, "PRJ-1")["subtasks"][0]["jira"]["ask"]["point"],
            "merge",
            "{shown:#}"
        );
        let server = Server::start(&s, &[]);
        let said = server
            .api(
                "POST",
                "/api/tickets/jiramove",
                &json!({"key": "PRJ-2", "point": "merge", "yes": false}),
            )
            .json();
        server.stop();
        assert_eq!(said["ok"], true, "{said}");
        assert_eq!(step_of(&s), "moving_jira", "the story row is still owed");
        check(&s);
        assert_eq!(step_of(&s), "moving_jira");
        let shown = tab(&s);
        assert_eq!(
            row(&shown, "PRJ-1")["subtasks"][0]["jira"]["ask"]["point"],
            "story",
            "{shown:#}"
        );
        assert!(jira.writes().is_empty(), "nothing is moved unasked");
    }

    /// The last subtask of a story that Jira says Done at its PR (a hand close) goes to Done, and its story's move is
    /// still asked: the move is owed by the story's last subtask, whatever its step.
    #[test]
    fn a_subtask_done_by_jiras_word_still_owes_its_storys_move() {
        let jira = start(&subtask_routes(("Closed", "done")));
        let s = sandbox(
            &jira,
            moves(("—", "auto"), ("Closed", "auto"), ("Ready to Test", "ask")),
        );
        for (event, by) in [
            ("plan", "session:t"),
            ("written", "session:t"),
            ("build_it", "you"),
            ("test", "session:t"),
            ("pr_opened", "session:t"),
        ] {
            let run = s.prw(&["state", "move", "step", "PRJ-2", event, "--by", by]);
            assert_eq!(run.code, 0, "{event}: {}", run.err);
        }
        merged_pr(&s, "success");
        check(&s);
        assert_eq!(step_of(&s), "done");
        let shown = tab(&s);
        assert_eq!(
            row(&shown, "PRJ-1")["subtasks"][0]["jira"]["ask"]["point"],
            "story",
            "{shown:#}"
        );
        assert!(sent(&jira).is_empty(), "the story is not moved unasked");
    }

    /// A subtask of a story that is not yours owes no move, so its step at Moving in Jira ends at once.
    #[test]
    fn a_subtask_of_someone_elses_story_goes_through_moving_in_jira_to_done() {
        let mut child = issue(
            "PRJ-2",
            "Add the thing",
            "Sub-task",
            ("Pending", "indeterminate"),
            Some("active"),
        );
        child["fields"]["parent"] = json!({"key": "PRJ-1", "fields": {"summary": "Theirs"}});
        let mut routes = base(&[child]);
        routes.extend(board());
        let jira = start(&routes);
        let s = sandbox(
            &jira,
            moves(("—", "auto"), ("Closed", "auto"), ("Ready to Test", "auto")),
        );
        at_moving(&s);
        merged_with_run(&s, "success");
        check(&s);
        assert!(jira.writes().is_empty(), "{:?}", jira.writes());
        assert_eq!(step_of(&s), "done");
    }

    /// A PR opened by hand has no step: its merge still moves the ticket in Jira.
    #[test]
    fn a_merged_ticket_with_no_step_is_still_moved() {
        let (jira, s) = story_world_bare(
            &[("Pending", "indeterminate")],
            ("Pending", "indeterminate"),
            &["Yes"],
            true,
        );
        let moves_to_ready = (
            "/rest/api/3/issue/PRJ-2/transitions".to_string(),
            "41".to_string(),
        );
        merged_pr(&s, "success");
        assert_eq!(step_of(&s), "", "no step");
        check(&s);
        // the story row of the sandbox asks: the question stands on the row, and Move sends it
        let shown = tab(&s);
        assert!(row(&shown, "PRJ-2")["jira"]["ask"].is_object(), "{shown:#}");
        assert!(jira.writes().is_empty());
        let server = Server::start(&s, &[]);
        let said = server
            .api(
                "POST",
                "/api/tickets/jiramove",
                &json!({"key": "PRJ-2", "point": "story", "yes": true}),
            )
            .json();
        server.stop();
        assert_eq!(said["ok"], true, "{said}");
        assert_eq!(sent(&jira), [moves_to_ready]);
    }

    #[test]
    fn a_story_the_maintainer_moved_by_hand_is_declined_though_main_is_red() {
        let (jira, s) = story_world(
            &[
                ("Pending", "indeterminate"),
                ("Ready to Test", "indeterminate"),
            ],
            ("Ready to Test", "indeterminate"),
            &["Yes"],
            true,
        );
        merged_with_run(&s, "failure");
        check(&s);
        assert_eq!(
            row(&tab(&s), "PRJ-2")["jira"]["text"],
            "Main's run build is red on m167abc."
        );
        // the maintainer moved it by hand: the next read finds it there
        check(&s);
        let shown = tab(&s);
        let said = &row(&shown, "PRJ-2")["jira"];
        assert!(said["text"].is_null() || said["text"] == "", "{shown:#}");
        assert!(said["ask"].is_null(), "{shown:#}");
        assert!(jira.writes().is_empty());
    }

    #[test]
    fn a_run_not_read_leaves_errors_once_the_story_asks() {
        let (_jira, s) = held_world("ask");
        let node = node(
            167,
            "me",
            "PRJ-2 Add the thing",
            json!({"merged": true, "closed": true, "mergeCommit": {"oid": "m167abc1234"},
                "mergedAt": "2026-11-12T10:33:00Z"}),
        );
        open_prs_with(&s, &[(167, node)], vec![]);
        at_moving(&s);
        check(&s);
        assert!(!move_lines(&s).is_empty(), "the unread run is in Errors");
        merged_with_run(&s, "success");
        check(&s);
        assert_eq!(row(&tab(&s), "PRJ-2")["jira"]["ask"]["point"], "story");
        assert_eq!(move_lines(&s), Vec::<String>::new());
    }

    #[test]
    fn a_red_run_that_turns_green_moves_the_story_at_a_later_check() {
        let (_jira, s) = held_world("ask");
        merged_with_run(&s, "failure");
        check(&s);
        assert!(row(&tab(&s), "PRJ-2")["jira"]["ask"].is_null());
        merged_with_run(&s, "success");
        check(&s);
        assert_eq!(row(&tab(&s), "PRJ-2")["jira"]["ask"]["point"], "story");
    }

    #[test]
    fn a_ticket_at_or_past_its_target_is_not_asked() {
        for (at, category, board, asks) in [
            ("Verified on Dev", "indeterminate", true, false),
            ("Ready to Test", "indeterminate", true, false),
            ("Pending", "indeterminate", true, true),
            ("Blocked", "indeterminate", true, true),
            ("Verified on Dev", "indeterminate", false, true),
        ] {
            let (jira, s) = story_world(&[(at, category)], (at, category), &["Yes"], board);
            check(&s);
            let shown = tab(&s);
            let said = &row(&shown, "PRJ-2")["jira"];
            assert_eq!(
                said["ask"]["point"] == "story",
                asks,
                "{at}, board {board}: {shown:#}"
            );
            if asks {
                assert!(said["text"]
                    .as_str()
                    .unwrap()
                    .ends_with("Move it to Ready to Test?"));
            } else {
                assert!(
                    said.is_null() || said["text"].as_str().unwrap_or("").is_empty(),
                    "{at}: {said}"
                );
            }
            assert!(jira.writes().is_empty());
        }
    }

    #[test]
    fn an_open_question_goes_when_the_ticket_is_done() {
        let (jira, s) = story_world(
            &[("Pending", "indeterminate"), ("Closed", "done")],
            ("Closed", "done"),
            &["Yes"],
            true,
        );
        check(&s);
        assert_eq!(row(&tab(&s), "PRJ-2")["jira"]["ask"]["point"], "story");
        check(&s);
        let shown = tab(&s);
        let said = &row(&shown, "PRJ-2")["jira"];
        assert!(
            said.is_null()
                || (said["ask"].is_null() && said["text"].as_str().unwrap_or("").is_empty()),
            "{shown:#}"
        );
        assert!(jira.writes().is_empty());
    }

    #[test]
    fn move_on_a_ticket_past_its_target_moves_nothing() {
        let (jira, s) = story_world(
            &[("Pending", "indeterminate")],
            ("Verified on Dev", "indeterminate"),
            &["Yes"],
            true,
        );
        check(&s);
        let server = Server::start(&s, &[]);
        let said = server
            .api(
                "POST",
                "/api/tickets/jiramove",
                &json!({"key": "PRJ-2", "point": "story", "yes": true}),
            )
            .json();
        server.stop();
        assert_eq!(said["ok"], true, "{said}");
        assert!(jira.writes().is_empty(), "nothing sent");
        assert!(row(&tab(&s), "PRJ-2")["jira"]["ask"].is_null());
    }

    #[test]
    fn an_asked_move_asks_again_when_qa_cannot_test_it() {
        let at = ("Pending", "indeterminate");
        let (_jira, s) = story_world(&[at, at], at, &["Yes", "No"], true);
        check(&s);
        assert!(row(&tab(&s), "PRJ-2")["jira"]["text"]
            .as_str()
            .unwrap()
            .ends_with("Move it to Ready to Test?"));
        let second = check(&s);
        assert!(
            second.to_string().contains("asks to move to Closed"),
            "{second}"
        );
        let shown = tab(&s);
        assert!(
            row(&shown, "PRJ-2")["jira"]["text"]
                .as_str()
                .unwrap()
                .ends_with("Move it to Closed?"),
            "{shown:#}"
        );
    }

    #[test]
    fn an_asked_move_is_left_alone_when_the_qa_note_is_unchanged_or_unread() {
        let at = ("Pending", "indeterminate");
        for (qa, line) in [
            (["Yes", "Yes"], "asks to move"),
            (["Yes", "fail"], "its status comment was not read"),
        ] {
            let (_jira, s) = story_world(&[at, at], at, &qa, true);
            check(&s);
            let second = check(&s).to_string();
            assert_eq!(
                second.contains(line),
                line != "asks to move",
                "{qa:?}: {second}"
            );
            let shown = tab(&s);
            assert!(
                row(&shown, "PRJ-2")["jira"]["text"]
                    .as_str()
                    .unwrap()
                    .ends_with("Move it to Ready to Test?"),
                "{shown:#}"
            );
        }
    }

    const ASK: (&str, &str) = ("Ready to Test", "ask");

    /// A merged PR on PRJ-2, a lone Task (story row) or a subtask of PRJ-1 (merge row), whose rows say `how`; the QA note
    /// of the Task, or of its story, says `qa`; `full` is the top Fully automatic switch.
    fn full_world(subtask: bool, row: (&str, &str), qa: &str, full: bool) -> (FakeJira, Sandbox) {
        full_world_with(subtask, row, &status_comment(qa), full)
    }

    /// `full_world` with the story's status comments as `note` (a body).
    fn full_world_with(
        subtask: bool,
        row: (&str, &str),
        note: &str,
        full: bool,
    ) -> (FakeJira, Sandbox) {
        full_world_open(subtask, row, note, full, Sub::None)
    }

    /// Whether the Task PRJ-2 has a subtask PRJ-3 still open (no PR yet): never, from the first check, or from the second.
    #[derive(Clone, Copy, PartialEq)]
    enum Sub {
        None,
        Open,
        Later,
    }

    /// `full_world_with`, and `sub` says when the Task PRJ-2 gets its open subtask.
    fn full_world_open(
        subtask: bool,
        row: (&str, &str),
        note: &str,
        full: bool,
        sub: Sub,
    ) -> (FakeJira, Sandbox) {
        let mut mine = vec![issue(
            "PRJ-2",
            "Add the thing",
            if subtask { "Sub-task" } else { "Task" },
            ("Pending", "indeterminate"),
            Some("active"),
        )];
        let comments = if subtask {
            mine[0]["fields"]["parent"] =
                json!({"key": "PRJ-1", "fields": {"summary": "The story"}});
            mine.push(issue(
                "PRJ-1",
                "The story",
                "Story",
                ("In Progress", "indeterminate"),
                Some("active"),
            ));
            "GET /rest/api/3/issue/PRJ-1/comment?startAt=0&maxResults=100&orderBy=-created"
        } else {
            "GET /rest/api/3/issue/PRJ-2/comment?startAt=0&maxResults=100&orderBy=-created"
        };
        let before = mine.clone();
        if sub != Sub::None {
            let mut later = issue(
                "PRJ-3",
                "The follow-up",
                "Sub-task",
                ("In Progress", "indeterminate"),
                Some("active"),
            );
            later["fields"]["parent"] =
                json!({"key": "PRJ-2", "fields": {"summary": "Add the thing"}});
            mine.push(later);
        }
        let mut routes = base(if sub == Sub::Later { &before } else { &mine });
        routes.extend([(SEARCH.into(), page(&mine)), (SEARCH.into(), page(&[]))]);
        routes.extend([
            (
                "GET /rest/api/3/issue/PRJ-2?fields=status,issuetype,project".into(),
                ticket_status("Pending", "indeterminate"),
            ),
            (comments.into(), note.to_string()),
            // a second check reads the same again
            (
                "GET /rest/api/3/issue/PRJ-2?fields=status,issuetype,project".into(),
                ticket_status("Pending", "indeterminate"),
            ),
            (comments.into(), note.to_string()),
            (
                "GET /rest/api/3/issue/PRJ-2/transitions".into(),
                transitions(&[
                    ("41", "Test", "Ready to Test", "indeterminate"),
                    ("31", "Close", "Closed", "done"),
                ]),
            ),
            (
                "POST /rest/api/3/issue/PRJ-2/transitions".into(),
                String::new(),
            ),
        ]);
        routes.extend(board());
        let jira = start(&routes);
        let (merge, story) = if subtask {
            (row, ("—", "auto"))
        } else {
            (("—", "auto"), row)
        };
        let s = sandbox_full(&jira, moves(("—", "auto"), merge, story), full);
        merged(&s);
        (jira, s)
    }

    /// A merged PR on PRJ-2 (a subtask of PRJ-1, or a lone Task) at In Progress, its QA note `qa`, its merge and story rows
    /// at Closed and Ready to Test by itself, the hand row `hand`, and `plan_line` (when it is some) written in its plan.
    fn hand_world(
        subtask: bool,
        hand: Option<(&str, &str)>,
        plan_line: Option<&str>,
        qa: &str,
    ) -> (FakeJira, Sandbox) {
        let mut mine = vec![issue(
            "PRJ-2",
            "Add the thing",
            if subtask { "Sub-task" } else { "Task" },
            ("In Progress", "indeterminate"),
            Some("active"),
        )];
        let comments = if subtask {
            mine[0]["fields"]["parent"] =
                json!({"key": "PRJ-1", "fields": {"summary": "The story"}});
            mine.push(issue(
                "PRJ-1",
                "The story",
                "Story",
                ("In Progress", "indeterminate"),
                Some("active"),
            ));
            "GET /rest/api/3/issue/PRJ-1/comment?startAt=0&maxResults=100&orderBy=-created"
        } else {
            "GET /rest/api/3/issue/PRJ-2/comment?startAt=0&maxResults=100&orderBy=-created"
        };
        let mut routes = base(&mine);
        routes.extend([(SEARCH.into(), page(&mine)), (SEARCH.into(), page(&[]))]);
        routes.extend([
            (
                "GET /rest/api/3/issue/PRJ-2?fields=status,issuetype,project".into(),
                ticket_status("In Progress", "indeterminate"),
            ),
            (comments.into(), status_comment(qa)),
            (
                "GET /rest/api/3/issue/PRJ-2/transitions".into(),
                transitions(&[
                    ("41", "Test", "Ready to Test", "indeterminate"),
                    ("31", "Close", "Closed", "done"),
                    ("51", "Hold", "Pending", "indeterminate"),
                ]),
            ),
            (
                "POST /rest/api/3/issue/PRJ-2/transitions".into(),
                String::new(),
            ),
        ]);
        routes.extend(board());
        let jira = start(&routes);
        let mut rows = moves(
            ("—", "auto"),
            ("Closed", "auto"),
            (if subtask { "—" } else { "Ready to Test" }, "auto"),
        );
        // none: the row is not saved, so it reads its default (Pending, by itself)
        if let Some((status, how)) = hand {
            rows["hand"] = json!({"status": status, "how": how});
        }
        let s = sandbox_full(&jira, rows, false);
        if let Some(line) = plan_line {
            let work = s.state().join("tickets").join("PRJ-2");
            std::fs::create_dir_all(&work).unwrap();
            std::fs::write(work.join("plan.md"), format!("Repo: orders\n{line}\n")).unwrap();
        }
        merged(&s);
        (jira, s)
    }

    fn sent_to(jira: &FakeJira) -> Vec<String> {
        sent(jira).into_iter().map(|(_, id)| id).collect()
    }

    #[test]
    fn a_by_hand_line_moves_a_merged_ticket_to_pending_not_closed_or_ready_to_test() {
        for (subtask, qa) in [(true, "Yes"), (false, "Yes"), (true, "No"), (false, "No")] {
            let (jira, s) = hand_world(subtask, None, Some("By hand: walk the flow"), qa);
            check(&s);
            assert_eq!(sent_to(&jira), ["51"], "subtask {subtask}, QA says {qa}");
        }
    }

    #[test]
    fn no_by_hand_line_moves_as_today() {
        for (subtask, qa, moved) in [
            (true, "Yes", "31"),
            (false, "Yes", "41"),
            (false, "No", "31"),
        ] {
            let (jira, s) = hand_world(subtask, None, None, qa);
            check(&s);
            assert_eq!(sent_to(&jira), [moved], "subtask {subtask}, QA says {qa}");
        }
    }

    #[test]
    fn the_hand_row_moves_to_its_status_and_dash_moves_nothing() {
        let line = Some("By hand: walk the flow");
        let (jira, s) = hand_world(false, Some(("Ready to Test", "auto")), line, "Yes");
        check(&s);
        assert_eq!(sent_to(&jira), ["41"]);
        let (jira, s) = hand_world(false, Some(("—", "auto")), line, "Yes");
        check(&s);
        assert!(sent_to(&jira).is_empty());
    }

    fn asked_on_row(s: &Sandbox) -> bool {
        tab(s).to_string().contains("Move it to")
    }

    #[test]
    fn fully_automatic_moves_a_merged_ticket_with_no_ask_whatever_its_row_says() {
        // (subtask, QA says, the transition made)
        for (subtask, qa, moved) in [
            (false, "Yes", "41"),
            (true, "Yes", "41"),
            (false, "No", "31"),
        ] {
            let (jira, s) = full_world(subtask, ASK, qa, true);
            check(&s);
            assert_eq!(
                sent(&jira),
                [(
                    "/rest/api/3/issue/PRJ-2/transitions".to_string(),
                    moved.to_string()
                )],
                "subtask {subtask}, QA says {qa}"
            );
            assert!(!asked_on_row(&s), "subtask {subtask}, QA says {qa}");
        }
    }

    #[test]
    fn with_fully_automatic_off_the_row_still_asks() {
        let (jira, s) = full_world(false, ASK, "Yes", false);
        check(&s);
        assert!(jira.writes().is_empty(), "{:?}", jira.writes());
        assert!(asked_on_row(&s));
    }

    #[test]
    fn fully_automatic_leaves_a_row_with_no_move_alone() {
        let (jira, s) = full_world(false, ("—", "ask"), "Yes", true);
        check(&s);
        assert!(jira.writes().is_empty(), "{:?}", jira.writes());
    }

    #[test]
    fn a_move_asked_before_fully_automatic_was_turned_on_is_made_at_the_next_check() {
        let (jira, s) = full_world(false, ASK, "Yes", false);
        check(&s);
        assert!(asked_on_row(&s));
        s.config(
        &json!({"me": "me", "jira_site": jira.url, "repos": [{"repo": "acme/orders", "name": "orders"}],
            "tickets": {"auto_full": true,
                "jira_moves": moves(("—", "auto"), ("—", "auto"), ("Ready to Test", "ask"))}})
        .to_string(),
    );
        check(&s);
        assert_eq!(
            sent(&jira),
            [(
                "/rest/api/3/issue/PRJ-2/transitions".to_string(),
                "41".to_string()
            )]
        );
        assert!(!asked_on_row(&s));
    }

    #[test]
    fn a_no_way_line_goes_once_the_ticket_is_done_or_at_or_past_the_target() {
        for (at, category, board, stays) in [
            ("Closed", "done", true, false),
            ("Verified on Dev", "indeterminate", true, false),
            ("Pending", "indeterminate", true, true),
            ("Blocked", "indeterminate", true, true),
            ("Verified on Dev", "indeterminate", false, true),
        ] {
            let one = (at, category);
            let (jira, s) = story_world(&[one], one, &["Yes"], board);
            s.prw(&["errors", "--json"]);
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_secs();
            let note = json!({"column": "merged", "step": "moving_jira", "issue": "PRJ-2", "point": "story",
            "target": "Ready to Test", "state": "stuck", "said": "Jira has no way from Verified on Dev to Ready to Test.",
            "from": at, "declined": [], "at": now});
            let db = rusqlite::Connection::open(s.state().join("pr-watch.db")).unwrap();
            db.execute(
                "INSERT OR REPLACE INTO serve (name, value) VALUES ('note:jira-move:PRJ-2', ?1)",
                rusqlite::params![note.to_string()],
            )
            .unwrap();
            check(&s);
            let kept: Option<String> = db
                .query_row(
                    "SELECT value FROM serve WHERE name = 'note:jira-move:PRJ-2'",
                    [],
                    |one| one.get(0),
                )
                .ok();
            let state =
                kept.map(|text| serde_json::from_str::<Value>(&text).unwrap()["state"].clone());
            // no way stays while Jira says what it said and the ticket is before the target; else the flag goes and the step ends
            assert_eq!(state, stays.then(|| json!("stuck")), "{at}, board {board}");
            assert_eq!(
                step_of(&s),
                if stays { "moving_jira" } else { "done" },
                "{at}, board {board}"
            );
            assert!(jira.writes().is_empty());
        }
    }

    /// PRJ-2, a subtask in To Do, under PRJ-1 at `story`, whose session planned; the start row says `start`. Two checks read
    /// the same sprint.
    fn start_world(story: (&str, &str), to: &str) -> (FakeJira, Sandbox) {
        let mut mine = vec![
            issue(
                "PRJ-2",
                "Add the thing",
                "Sub-task",
                ("To Do", "new"),
                Some("active"),
            ),
            issue("PRJ-1", "The story", "Story", story, Some("active")),
        ];
        mine[0]["fields"]["parent"] = json!({"key": "PRJ-1", "fields": {"summary": "The story"}});
        let mut routes = base(&mine);
        // the next check reads both in progress: the moves were made
        let moved: Vec<Value> = mine
            .iter()
            .cloned()
            .map(|mut one| {
                one["fields"]["status"] =
                    json!({"name": "In Progress", "statusCategory": {"key": "indeterminate"}});
                one
            })
            .collect();
        routes.extend([(SEARCH.into(), page(&moved)), (SEARCH.into(), page(&[]))]);
        for key in ["PRJ-1", "PRJ-2"] {
            let (name, category) = if key == "PRJ-2" {
                ("To Do", "new")
            } else {
                story
            };
            routes.extend([
                (
                    format!("GET /rest/api/3/issue/{key}?fields=status,issuetype,project"),
                    ticket_status(name, category),
                ),
                (
                    format!("GET /rest/api/3/issue/{key}/transitions"),
                    transitions(&[("11", "Start", "In Progress", "indeterminate")]),
                ),
                (
                    format!("POST /rest/api/3/issue/{key}/transitions"),
                    String::new(),
                ),
            ]);
        }
        routes.extend(board());
        let jira = start(&routes);
        let row = json!({"start": {"status": to, "how": "auto"}, "pr": {"status": "—", "how": "auto"},
        "merge": {"status": "—", "how": "auto"}, "story": {"status": "—", "how": "auto"}});
        let s = sandbox(&jira, row);
        session_planned(&s);
        (jira, s)
    }

    fn started(jira: &FakeJira) -> Vec<String> {
        let mut paths: Vec<String> = sent(jira).into_iter().map(|(path, _)| path).collect();
        paths.sort();
        paths
    }

    #[test]
    fn a_ticket_whose_session_started_and_its_story_in_to_do_move_to_in_progress_once() {
        let (jira, s) = start_world(("To Do", "new"), "In Progress");
        check(&s);
        let both = [
            "/rest/api/3/issue/PRJ-1/transitions",
            "/rest/api/3/issue/PRJ-2/transitions",
        ];
        assert_eq!(started(&jira), both);
        check(&s);
        assert_eq!(started(&jira), both, "the second check moves nothing");
    }

    #[test]
    fn a_story_already_in_progress_is_not_moved_by_its_subtasks_start() {
        let (jira, s) = start_world(("In Progress", "indeterminate"), "In Progress");
        check(&s);
        assert_eq!(started(&jira), ["/rest/api/3/issue/PRJ-2/transitions"]);
    }

    #[test]
    fn with_the_start_row_at_a_dash_a_started_session_moves_nothing() {
        let (jira, s) = start_world(("To Do", "new"), "—");
        check(&s);
        assert!(jira.writes().is_empty(), "{:?}", jira.writes());
    }
}

mod tickets_last_list {
    //! My tickets shows the last list at once, end to end over the server: a kept read answers with its time (and
    //! "checking" while a check runs), the next read updates it in place, no kept read says so, and a failed read keeps the
    //! list and says it failed with its time. A search answered with no list of issues is a failed read too.
    use crate::common;

    use common::ghworld::open_prs;
    use common::jiraworld::{base, page, start, SEARCH};
    use common::server::Server;
    use common::ticketworld::{check, post, ticket, world};
    use common::World;
    use prw_core::clock;
    use serde_json::{json, Value};
    use testkit::FakeJira;

    const FIRST: &str = "2026-10-30T03:17:00Z";

    /// A Jira whose first check lists `first` and every later one `then`.
    fn jira_of(first: &[Value], then: &[Value]) -> FakeJira {
        let mut routes = base(first);
        for _ in 0..4 {
            routes.extend([(SEARCH.into(), page(then)), (SEARCH.into(), page(&[]))]);
        }
        start(&routes)
    }

    /// A sandbox whose first check read `first` at FIRST, its server running.
    fn kept_world(jira: &FakeJira) -> (World, Server) {
        let w = world(jira);
        open_prs(&w.s, &[]);
        *w.now.borrow_mut() = FIRST.into();
        let run = w.run(&[], "", &["check", "--once", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let server = Server::start(&w.s, &[]);
        (w, server)
    }

    /// The check's steps as the loop keeps them: started a minute ago, ended or not.
    fn check_steps(w: &World, ended: bool) {
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        let now = clock::now();
        let round = json!({"startedAt": clock::stamp(now - 60), "endedAt": ended.then(|| clock::stamp(now)),
        "prs": [], "steps": []});
        db.execute(
            "INSERT INTO serve (name, value) VALUES ('check-steps', ?1)
         ON CONFLICT (name) DO UPDATE SET value = excluded.value",
            [round.to_string()],
        )
        .unwrap();
    }

    fn tab(server: &Server) -> Value {
        server
            .get(&format!("/api/tickets?t={}", server.token))
            .json()
    }

    fn keys(tab: &Value) -> Vec<String> {
        tab["groups"]
            .as_array()
            .unwrap()
            .iter()
            .flat_map(|group| group["rows"].as_array().unwrap().iter())
            .map(|row| row["key"].as_str().unwrap().to_string())
            .collect()
    }

    /// "as of HH:MM" for `secs`, as the page shows a read's time.
    fn as_of(secs: i64) -> String {
        let minutes = clock::local_minutes(secs);
        format!("as of {:02}:{:02}", minutes / 60, minutes % 60)
    }

    #[test]
    fn a_kept_read_and_a_check_running_answer_with_the_list_and_its_time_at_once() {
        let jira = jira_of(&[ticket("PRJ-1", "One")], &[ticket("PRJ-1", "One")]);
        let (w, server) = kept_world(&jira);
        check_steps(&w, false);
        let got = tab(&server);
        assert_eq!(keys(&got), ["PRJ-1"], "{got}");
        assert_eq!(got["kept"], true, "{got}");
        assert_eq!(got["checking"], true, "{got}");
        assert_eq!(
            got["lastRead"],
            as_of(clock::parse(FIRST).unwrap()),
            "{got}"
        );
        server.stop();
    }

    #[test]
    fn when_the_check_ends_the_list_and_its_time_are_the_new_ones() {
        let jira = jira_of(
            &[ticket("PRJ-1", "One")],
            &[ticket("PRJ-1", "One"), ticket("PRJ-2", "Two")],
        );
        let (w, server) = kept_world(&jira);
        check_steps(&w, false);
        assert_eq!(keys(&tab(&server)), ["PRJ-1"]);
        check_steps(&w, true);
        let (before, got) = (clock::now(), post(&server, "/api/tickets/read", &json!({})));
        assert_eq!(keys(&got), ["PRJ-1", "PRJ-2"], "{got}");
        assert_eq!(got["checking"], false, "{got}");
        let lasted = [as_of(before), as_of(clock::now())];
        assert!(
            lasted.contains(&got["lastRead"].as_str().unwrap().to_string()),
            "{got}"
        );
        server.stop();
    }

    #[test]
    fn a_check_that_never_ended_is_not_checking_for_ever() {
        let jira = jira_of(&[ticket("PRJ-1", "One")], &[ticket("PRJ-1", "One")]);
        let (w, server) = kept_world(&jira);
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        let round = json!({"startedAt": clock::stamp(clock::now() - 3 * 3600), "endedAt": null, "prs": [], "steps": []});
        db.execute(
            "INSERT INTO serve (name, value) VALUES ('check-steps', ?1)",
            [round.to_string()],
        )
        .unwrap();
        assert_eq!(tab(&server)["checking"], false);
        server.stop();
    }

    #[test]
    fn with_no_kept_read_the_answer_says_none_was_kept() {
        let jira = jira_of(&[ticket("PRJ-1", "One")], &[ticket("PRJ-1", "One")]);
        let w = world(&jira);
        let server = Server::start(&w.s, &[]);
        let got = tab(&server);
        assert_eq!(got["login"], true, "{got}");
        assert_eq!(got["kept"], false, "{got}");
        assert_eq!(got["groups"], json!([]), "{got}");
        server.stop();
    }

    #[test]
    fn a_failed_check_keeps_the_list_and_says_it_failed_with_its_time() {
        let jira = jira_of(&[ticket("PRJ-1", "One")], &[ticket("PRJ-1", "One")]);
        let (_w, server) = kept_world(&jira);
        drop(jira);
        let (before, got) = (clock::now(), post(&server, "/api/tickets/read", &json!({})));
        assert_eq!(keys(&got), ["PRJ-1"], "{got}");
        assert_eq!(got["kept"], true, "{got}");
        assert_eq!(got["stale"], true, "{got}");
        let said = got["lastRead"].as_str().unwrap();
        let failed = |secs: i64| {
            let minutes = clock::local_minutes(secs);
            format!(
                "Jira did not answer {:02}:{:02} · {}",
                minutes / 60,
                minutes % 60,
                as_of(clock::parse(FIRST).unwrap())
            )
        };
        assert!(
            [failed(before), failed(clock::now())].contains(&said.to_string()),
            "{got}"
        );
        server.stop();
    }

    /// The kept read's time as the database holds it, set to `secs` ago when given.
    fn kept_at(w: &World, ago: Option<i64>) -> String {
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        let sql = "SELECT value FROM serve WHERE name = 'tickets-read'";
        let mut read: Value =
            serde_json::from_str(&db.query_row(sql, [], |r| r.get::<_, String>(0)).unwrap())
                .unwrap();
        if let Some(ago) = ago {
            read["at"] = json!(clock::stamp(clock::now() - ago));
            db.execute(
                "UPDATE serve SET value = ?1 WHERE name = 'tickets-read'",
                [read.to_string()],
            )
            .unwrap();
        }
        read["at"].as_str().unwrap().to_string()
    }

    #[test]
    fn the_round_arrow_reads_jira_at_once_and_the_tabs_opening_skips_a_young_read() {
        let jira = jira_of(&[ticket("PRJ-1", "One")], &[ticket("PRJ-1", "One")]);
        let (w, server) = kept_world(&jira);
        let young = kept_at(&w, Some(10));
        let before = jira.seen().len();
        post(&server, "/api/tickets/read", &json!({}));
        assert_eq!(jira.seen().len(), before, "the opening skips a young read");
        assert_eq!(kept_at(&w, None), young);
        post(&server, "/api/tickets/read", &json!({"now": true}));
        assert!(jira.seen().len() > before, "the press reads Jira");
        assert_ne!(kept_at(&w, None), young, "the kept time moves");
        server.stop();
    }

    #[test]
    fn a_round_arrow_read_that_fails_keeps_the_list_and_says_it_failed() {
        let jira = jira_of(&[ticket("PRJ-1", "One")], &[ticket("PRJ-1", "One")]);
        let (w, server) = kept_world(&jira);
        kept_at(&w, Some(10));
        drop(jira);
        let got = post(&server, "/api/tickets/read", &json!({"now": true}));
        assert_eq!(keys(&got), ["PRJ-1"], "{got}");
        assert_eq!(got["stale"], true, "{got}");
        assert!(
            got["lastRead"]
                .as_str()
                .unwrap()
                .starts_with("Jira did not answer"),
            "{got}"
        );
        server.stop();
    }

    #[test]
    fn a_search_answered_with_no_list_of_issues_is_a_failed_read_not_an_empty_one() {
        let mut routes = base(&[]);
        routes.retain(|(route, _)| route != SEARCH);
        routes.push((SEARCH.into(), String::new()));
        let jira = start(&routes);
        let w = world(&jira);
        open_prs(&w.s, &[]);
        let said = check(&w, FIRST);
        assert!(said.to_string().contains("no list of issues"), "{said}");
    }
}

mod tickets_my_session {
    //! Start in my session and who is on a ticket, end to end: `prw serve` in the sandbox with the fake Jira, gh and claude.
    //! A skill picked in Settings gives a row the ⋯ menu "Start in my session" (a story's or a ticket's own, never a
    //! subtask's nor a Done ticket's); the press opens your own session on the ticket in your folder of its repo, with the
    //! skill's first prompt and a claim, and the menu then offers Open terminal. A teammate's PR or a branch on origin that
    //! names a ticket hides its Start and the row says who is on it; a press on Start is refused.
    use crate::common;

    use common::ghworld::{answer, node, open_prs_with};
    use common::jiraworld::issue;
    use common::ticketworld::{check, kept, post, row, serve, setup, sub, ticket};
    use serde_json::{json, Value};

    fn menu(label: &str, act: &str) -> Value {
        json!([{"label": label, "act": act}])
    }

    fn skill(home: &std::path::Path, name: &str) {
        let folder = home.join(".claude/skills").join(name);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("SKILL.md"), "---\nname: x\n---\n").unwrap();
    }

    #[test]
    fn a_picked_skill_gives_a_row_start_in_my_session_and_the_press_opens_your_session_on_it() {
        let mut done = ticket("PRJ-6", "Finished orders work");
        done["fields"]["status"] = json!({"name": "Done", "statusCategory": {"key": "done"}});
        let (w, _jira) = setup(&[
            ticket("PRJ-1", "Add the void flag to orders"),
            ticket("PRJ-2", "Plan this one orders"),
            ticket("PRJ-5", "A story with subtasks orders"),
            sub("PRJ-51", ("To Do", "new"), "PRJ-5"),
            done,
        ]);
        skill(&w.s.home(), "my-style");
        std::fs::create_dir_all(w.s.home().join("Workspace/orders")).unwrap();
        let server = serve(&w, "mine");

        // no skill picked: no menu, and the press says where to pick
        assert_eq!(row(&w, "PRJ-1")["menu"], json!([]));
        let refused = post(&server, "/api/tickets/mine", &json!({"key": "PRJ-1"}));
        assert_eq!(refused["ok"], false, "{refused}");
        assert_eq!(
            refused["message"],
            "Pick your skill first: Settings › Tickets › Start in my session"
        );

        let picked = post(
            &server,
            "/api/tickets/instructions/mine",
            &json!({"skill": "my-style"}),
        );
        assert_eq!(picked["ok"], true, "{picked}");
        let start = menu("Start in my session", "mine");
        assert_eq!(row(&w, "PRJ-1")["menu"], start);
        assert_eq!(row(&w, "PRJ-5")["menu"], start, "a story");
        assert_eq!(row(&w, "PRJ-51")["menu"], json!([]), "never a subtask");
        assert_eq!(row(&w, "PRJ-6")["menu"], json!([]), "never a Done ticket");

        // a ticket PR Watch's own session is on: Stop it first
        let begun = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2"}));
        assert_eq!(begun["ok"], true, "{begun}");
        w.launches("mine", 1); // its plan session is up before the next one opens
        assert_eq!(row(&w, "PRJ-2")["menu"], json!([]));
        let refused = post(&server, "/api/tickets/mine", &json!({"key": "PRJ-2"}));
        assert_eq!(
            refused["message"],
            "PR Watch's session is on PRJ-2: Stop it on its card first"
        );

        // the press: your session opens in your folder, with the skill's prompt, and the ticket is claimed
        let opened = post(&server, "/api/tickets/mine", &json!({"key": "PRJ-1"}));
        assert_eq!(opened["ok"], true, "{opened}");
        let prompt =
            |launched: &Value| launched["args"].as_array().unwrap().last().unwrap().clone();
        let said: Vec<Value> = w.launches("mine", 2).iter().map(prompt).collect();
        assert!(
            said.contains(&json!("Use the my-style skill: let's work on PRJ-1")),
            "{said:?}"
        );
        let yours = w
            .sessions()
            .into_iter()
            .find(|one| one["kind"] == "mine")
            .expect("your session is listed");
        assert_eq!(yours["key"], "PRJ-1", "{yours}");
        assert_eq!(kept(&w, "PRJ-1"), Value::Null, "PR Watch started no step");
        assert_eq!(
            row(&w, "PRJ-1")["menu"],
            json!([{"label": "Open terminal", "act": "term",
                "session": {"id": yours["id"], "name": "PRJ-1: your session on it"}}]),
            "its session runs, and the row's menu names it"
        );
        assert_eq!(
            row(&w, "PRJ-1")["button"],
            json!({"act": "unclaim", "label": "Give back", "primary": false, "title": "PR Watch plans it again."}),
            "the claim can be given back"
        );
        // Open terminal on the row reaches that session
        let open = json!({"ticket": "PRJ-1", "mine": true, "cols": 100, "rows": 30});
        let term = server.stream("/api/terminal/open", &open);
        assert!(term.head.starts_with("HTTP/1.1 200"), "{}", term.head);
        assert_eq!(
            term.header("x-terminal-session").as_deref(),
            yours["id"].as_str()
        );
        drop(term);
        let again = post(&server, "/api/tickets/mine", &json!({"key": "PRJ-1"}));
        assert_eq!(again["ok"], false, "{again}");
        assert!(
            again["message"]
                .as_str()
                .unwrap()
                .starts_with("Your session on it runs already"),
            "{again}"
        );
        server.stop();
    }

    #[test]
    fn a_teammates_pr_or_a_branch_on_origin_hides_start_says_who_and_refuses_the_press() {
        let progressing = issue(
            "PRJ-2",
            "Working on orders PRJ-2",
            "Story",
            ("In Progress", "indeterminate"),
            Some("active"),
        );
        let (w, _jira) = setup(&[
            ticket("PRJ-1", "Add the void flag to orders"),
            progressing,
            ticket("PRJ-3", "A teammate has orders"),
        ]);
        let refs = |names: &[&str]| {
            json!({"data": {"repository": {"refs": {"nodes": names.iter().map(|name| json!({"name": name})).collect::<Vec<_>>(),
            "pageInfo": {"hasNextPage": false, "endCursor": null}}}}})
        .to_string()
        };
        let by_ana = (40, node(40, "ana", "PRJ-3 Do the thing", json!({})));
        open_prs_with(
            &w.s,
            &[by_ana],
            vec![
                answer(
                    &["api", "graphql"],
                    &["name=orders", "refPrefix"],
                    refs(&["feature/prj-2-void", "feature/prj-20-other"]),
                ),
                answer(&["api", "graphql"], &["name=ops", "refPrefix"], refs(&[])),
            ],
        );
        check(&w, "2026-11-02T09:10:00Z");

        let start = json!({"label": "Start", "act": "start", "primary": false});
        assert_eq!(row(&w, "PRJ-1")["button"], start, "nobody is on it");
        let branch = row(&w, "PRJ-2");
        assert_eq!(branch["button"], Value::Null, "{branch}");
        assert_eq!(branch["now"]["kind"], "branch", "{branch}");
        assert_eq!(branch["now"]["text"], "Branch feature/prj-2-void on origin");
        let mate = row(&w, "PRJ-3");
        assert_eq!(mate["button"], Value::Null, "{mate}");
        assert_eq!(mate["now"]["kind"], "teammate", "{mate}");
        assert_eq!(mate["now"]["text"], "PR #40 by ana");
        assert_eq!(mate["now"]["href"], "#orders/40");

        let server = serve(&w, "who");
        let refused = post(&server, "/api/tickets/start", &json!({"key": "PRJ-3"}));
        assert_eq!(refused["ok"], false, "{refused}");
        assert!(
            refused["message"]
                .as_str()
                .unwrap()
                .contains("PR #40 by ana"),
            "{refused}"
        );
        assert_eq!(kept(&w, "PRJ-3"), Value::Null, "nothing moved");
        server.stop();
    }
}

mod tickets_on_it {
    //! "Someone is already on it" (dev/specs/ticket-states.md, decision 3) at every way into Starting, end to end: a
    //! subtask whose sibling is done goes to Not yours when a PR of yours already names it (and to Planning, with a brief
    //! that says so, when none does), and Resume and an unclaim refuse with the line saying what was found.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{node, open_prs_with};
    use common::gitworld;
    use common::jiraworld::issue;
    use common::ticketworld::{
        check, check_with, github, jira_of, kept, post, prompt, row, serve, setup, sub, ticket,
        world,
    };
    use common::{tag_env, World};
    use serde_json::{json, Value};
    use testkit::FakeJira;

    const LATER: &str = "2026-11-02T09:05:00Z";

    /// How many programs the sessions of `tag` started.
    fn starts(w: &World, tag: &str) -> usize {
        std::fs::read_to_string(w.log(&format!("{tag}-args")))
            .map_or(0, |text| text.matches('\n').count())
    }

    /// How many plan sessions `tag` started (the review of the open PR is no plan).
    fn plans(w: &World, tag: &str) -> usize {
        std::fs::read_to_string(w.log(&format!("{tag}-args")))
            .map_or(0, |text| text.matches("\"--name\",\"plan-").count())
    }

    fn moves_of(w: &World, key: &str, event: &str) -> Vec<Value> {
        w.run(&[], "", &["state", "moves", "--json"]).json()["moves"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|one| one["key"] == key && one["event"] == event)
            .cloned()
            .collect()
    }

    /// PRJ-2 is done, PRJ-3 waits for it, and these PRs exist.
    fn siblings(prs: &[(u32, &str, &str)]) -> (World, FakeJira, gitworld::Remote) {
        let mine = [
            issue(
                "PRJ-1",
                "The story",
                "Story",
                ("In Progress", "indeterminate"),
                Some("active"),
            ),
            sub("PRJ-2", ("Done", "done"), "PRJ-1"),
            sub("PRJ-3", ("To Do", "new"), "PRJ-1"),
        ];
        let jira = jira_of(&mine);
        let w = world(&jira);
        let remote = gitworld::remote(&w.s);
        github(&w, prs);
        for event in ["plan", "written", "build_it", "test", "pr_opened"] {
            let by = if event == "build_it" {
                "you"
            } else {
                "session:t"
            };
            w.run(
                &[],
                "",
                &["state", "move", "step", "PRJ-2", event, "--by", by],
            );
        }
        w.run(
            &[],
            "",
            &[
                "state",
                "move",
                "step",
                "PRJ-3",
                "wait",
                "--by",
                "session:t",
            ],
        );
        (w, jira, remote)
    }

    #[test]
    fn a_sibling_done_with_an_open_pr_of_the_subtask_goes_to_not_yours_and_starts_no_session() {
        let (w, _jira, _remote) = siblings(&[(167, "PRJ-2", "merged"), (138, "PRJ-3", "open")]);
        check_with(&w, "2026-11-02T09:01:00Z", "sib");
        assert_eq!(kept(&w, "PRJ-3")["state"], "not_yours");
        let found = moves_of(&w, "PRJ-3", "on_it");
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0]["why"]
                .as_str()
                .unwrap()
                .contains("on it by hand: orders #138"),
            "{found:?}"
        );
        assert_eq!(plans(&w, "sib"), 0, "no plan session");
        check_with(&w, LATER, "sib");
        assert_eq!(kept(&w, "PRJ-3")["state"], "not_yours", "it stays");
        assert_eq!(plans(&w, "sib"), 0);
    }

    #[test]
    fn a_sibling_done_with_no_pr_goes_to_planning_and_the_brief_says_it_is_there() {
        let (w, _jira, _remote) = siblings(&[(167, "PRJ-2", "merged")]);
        let said = check_with(&w, "2026-11-02T09:01:00Z", "sib");
        assert_eq!(kept(&w, "PRJ-3")["state"], "plan", "{said:#}");
        let first = prompt(&w, "sib", 0);
        assert!(
            first.contains("already at Planning: skip `prw step PRJ-3 read`"),
            "{first}"
        );
    }

    #[test]
    fn resume_on_a_stopped_ticket_with_an_open_pr_refuses_and_starts_no_session() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve(&w, "res");
        assert_eq!(
            post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}))["ok"],
            true
        );
        w.launches("res", 1);
        let stopped = post(&server, "/api/tickets/stop", &json!({"key": "PRJ-2121"}));
        assert_eq!(stopped["ok"], true, "{stopped}");
        github(&w, &[(138, "PRJ-2121", "open")]);
        check(&w, LATER);
        let resumed = post(&server, "/api/tickets/resume", &json!({"key": "PRJ-2121"}));
        assert_eq!(resumed["ok"], false, "{resumed}");
        assert!(
            resumed["message"]
                .as_str()
                .unwrap()
                .contains("on it by hand: orders #138"),
            "{resumed}"
        );
        assert_eq!(kept(&w, "PRJ-2121")["state"], "stopped");
        assert_eq!(starts(&w, "res"), 1, "only the first start");
        server.stop();
    }

    /// The check's read at a limit stops a step no session was ever on; Resume then has no session to go on and starts
    /// a plan session of its own.
    #[test]
    fn resume_on_a_stopped_ticket_no_session_was_ever_on_starts_a_plan_session() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve(&w, "res");
        assert_eq!(
            post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}))["ok"],
            true
        );
        w.launches("res", 1);
        let stopped = post(&server, "/api/tickets/stop", &json!({"key": "PRJ-2121"}));
        assert_eq!(stopped["ok"], true, "{stopped}");
        let conn = prw_core::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        conn.execute("DELETE FROM sessions", []).unwrap();
        drop(conn);
        github(&w, &[]);
        let resumed = post(&server, "/api/tickets/resume", &json!({"key": "PRJ-2121"}));
        assert_eq!(resumed["ok"], true, "{resumed}");
        let second = w.launches("res", 2)[1].to_string();
        assert!(!second.contains("--resume"), "a fresh session: {second}");
        assert!(
            second.contains(session_id(Kind::Plan, "PRJ-2121", "orders", "")),
            "a plan session: {second}"
        );
        assert_ne!(kept(&w, "PRJ-2121")["state"], "stopped");
        server.stop();
    }

    #[test]
    fn resume_on_a_stopped_ticket_whose_session_wrote_no_conversation_starts_it_fresh_on_the_same_record(
    ) {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve(&w, "res");
        assert_eq!(
            post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}))["ok"],
            true
        );
        w.launches("res", 1);
        let claude = w
            .session(session_id(Kind::Plan, "PRJ-2121", "orders", ""))
            .unwrap()["claude"]
            .as_str()
            .unwrap()
            .to_string();
        let stopped = post(&server, "/api/tickets/stop", &json!({"key": "PRJ-2121"}));
        assert_eq!(stopped["ok"], true, "{stopped}");
        github(&w, &[]);
        let resumed = post(&server, "/api/tickets/resume", &json!({"key": "PRJ-2121"}));
        assert_eq!(resumed["ok"], true, "{resumed}");
        let second = w.launches("res", 2).remove(1);
        let args = second["args"].as_array().unwrap();
        assert!(!args.iter().any(|arg| arg == "--resume"), "{args:?}");
        assert_eq!(common::flag(args, "--session-id"), claude);
        assert!(
            args.last().unwrap().as_str().unwrap().contains("PRJ-2121"),
            "the brief: {args:?}"
        );
        let plans: Vec<_> = w
            .sessions()
            .into_iter()
            .filter(|one| one["kind"] == "plan")
            .collect();
        assert_eq!(plans.len(), 1, "{plans:?}");
        assert_eq!(
            plans[0]["id"],
            session_id(Kind::Plan, "PRJ-2121", "orders", "")
        );
        server.stop();
    }

    /// PRJ-2121 read at 09:00 with a plan session of its own that `sql` changes in its record (none: no session ever
    /// was), and the check two hours on, past every limit of a step.
    fn late_after(sql: Option<&str>) -> World {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let moved = w.run(
            &[],
            "",
            &[
                "state",
                "move",
                "step",
                "PRJ-2121",
                "plan",
                "--by",
                "session:t",
            ],
        );
        assert_eq!(moved.code, 0, "{}", moved.err);
        if let Some(sql) = sql {
            let folder = w.folder("plan").display().to_string();
            w.start(
                "late",
                "plan",
                &["--ticket", "PRJ-2121", "--folder", &folder],
            );
            let conn = prw_core::store::open(&w.s.state().join("pr-watch.db")).unwrap();
            conn.execute(sql, []).unwrap();
        }
        github(&w, &[]);
        check(&w, "2026-11-02T11:30:00Z");
        w
    }

    /// The watch sessions that look at PRJ-2121.
    fn watches(w: &World) -> Vec<Value> {
        w.sessions()
            .into_iter()
            .filter(|one| one["kind"] == "watch" && one["key"] == "PRJ-2121")
            .collect()
    }

    #[test]
    fn a_late_step_whose_session_ended_gets_one_look() {
        let w = late_after(Some("UPDATE sessions SET state = 'ended'"));
        assert_eq!(watches(&w).len(), 1, "{:?}", w.sessions());
        check(&w, "2026-11-02T11:40:00Z");
        assert_eq!(watches(&w).len(), 1, "one look a stay");
        assert_ne!(kept(&w, "PRJ-2121")["state"], "stopped");
    }

    #[test]
    fn a_step_no_session_was_ever_on_is_stopped_and_the_watch_is_not_asked() {
        let w = late_after(None);
        assert_eq!(kept(&w, "PRJ-2121")["state"], "stopped");
        assert!(watches(&w).is_empty(), "{:?}", w.sessions());
    }

    #[test]
    fn an_unclaim_with_a_teammates_pr_refuses_and_the_claim_stays() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve(&w, "unc");
        assert_eq!(
            post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}))["ok"],
            true
        );
        let (args, log) = (w.log("unc-args"), w.log("unc"));
        let [a, b, c] = tag_env(&args, &log);
        let ctl = |word: &str| {
            w.run(
                &[("PR_WATCH_BY", "the board"), a, b, c],
                "",
                &[word, "PRJ-2121"],
            )
        };
        assert_eq!(ctl("claim-ticket").code, 0);
        assert_eq!(kept(&w, "PRJ-2121")["state"], "not_yours");
        let by_ana = (40, node(40, "ana", "PRJ-2121 Do the thing", json!({})));
        open_prs_with(&w.s, &[by_ana], vec![]);
        check(&w, LATER);
        let refused = ctl("unclaim-ticket");
        assert_ne!(refused.code, 0, "{}", refused.out);
        let said = format!("{}{}", refused.out, refused.err);
        assert!(said.contains("PR #40 by ana"), "{said}");
        assert!(
            ctl("claim-ticket").out.contains("claimed already"),
            "the claim stays"
        );
        assert_eq!(kept(&w, "PRJ-2121")["state"], "not_yours");
        server.stop();
    }

    #[test]
    fn giving_back_a_ticket_with_your_own_pr_goes_to_pr_open_and_starts_no_plan() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve(&w, "giv");
        assert_eq!(
            post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}))["ok"],
            true
        );
        let (args, log) = (w.log("giv-args"), w.log("giv"));
        let [a, b, c] = tag_env(&args, &log);
        let claimed = w.run(
            &[("PR_WATCH_BY", "the board"), a, b, c],
            "",
            &["claim-ticket", "PRJ-2121"],
        );
        assert_eq!(claimed.code, 0);
        github(&w, &[(138, "PRJ-2121", "open")]);
        check(&w, LATER);
        let before = plans(&w, "giv");
        let gave = post(&server, "/api/tickets/unclaim", &json!({"key": "PRJ-2121"}));
        assert_eq!(gave["ok"], true, "{gave}");
        assert_eq!(kept(&w, "PRJ-2121")["state"], "pr");
        let moved = moves_of(&w, "PRJ-2121", "pr_opened");
        assert_eq!(moved.len(), 1, "{moved:?}");
        assert_eq!(moved.last().unwrap()["by"], "you");
        assert_eq!(plans(&w, "giv"), before, "no plan session starts");
        let again = w.run(&[], "", &["unclaim-ticket", "PRJ-2121"]);
        assert!(again.out.contains("nobody claimed it"), "{}", again.out);
        server.stop();
    }

    #[test]
    fn a_claimed_ticket_whose_only_pr_merged_gets_no_give_back_and_stays_not_yours() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve(&w, "gim");
        assert_eq!(
            post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}))["ok"],
            true
        );
        let (args, log) = (w.log("gim-args"), w.log("gim"));
        let [a, b, c] = tag_env(&args, &log);
        let ctl = |word: &str| {
            w.run(
                &[("PR_WATCH_BY", "the board"), a, b, c],
                "",
                &[word, "PRJ-2121"],
            )
        };
        assert_eq!(ctl("claim-ticket").code, 0);
        github(&w, &[(138, "PRJ-2121", "merged")]);
        check(&w, LATER);
        assert_eq!(row(&w, "PRJ-2121")["button"], Value::Null);
        let refused = ctl("unclaim-ticket");
        assert_ne!(refused.code, 0, "{}", refused.out);
        assert!(
            refused.err.contains("until Jira shows Done"),
            "{}",
            refused.err
        );
        assert_eq!(kept(&w, "PRJ-2121")["state"], "not_yours");
        assert!(moves_of(&w, "PRJ-2121", "pr_opened").is_empty());
        assert!(
            ctl("claim-ticket").out.contains("claimed already"),
            "the claim stays"
        );
        server.stop();
    }

    #[test]
    fn giving_back_a_ticket_with_no_pr_goes_to_plan() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve(&w, "gnp");
        assert_eq!(
            post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}))["ok"],
            true
        );
        let (args, log) = (w.log("gnp-args"), w.log("gnp"));
        let [a, b, c] = tag_env(&args, &log);
        let ctl = |word: &str| {
            w.run(
                &[("PR_WATCH_BY", "the board"), a, b, c],
                "",
                &[word, "PRJ-2121"],
            )
        };
        assert_eq!(ctl("claim-ticket").code, 0);
        let gave = ctl("unclaim-ticket");
        assert_eq!(gave.code, 0, "{}{}", gave.out, gave.err);
        assert_eq!(kept(&w, "PRJ-2121")["state"], "plan");
        assert_eq!(moves_of(&w, "PRJ-2121", "back_on_it").len(), 1);
        server.stop();
    }

    /// `prw state move step <key> <event> --by <by>`.
    fn step_move(w: &World, key: &str, event: &str, by: &str) -> testkit::Run {
        w.run(&[], "", &["state", "move", "step", key, event, "--by", by])
    }

    /// A started ticket gone to Not yours by a claim: the PR Watch's session on it ends there.
    fn claimed_ticket(w: &World, tag: &str) {
        let server = serve(w, tag);
        assert_eq!(
            post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}))["ok"],
            true
        );
        server.stop();
        assert_eq!(step_move(w, "PRJ-2121", "claimed", "you").code, 0);
    }

    #[test]
    fn a_ticket_with_a_pr_is_not_moved_into_plan_by_any_sender_and_the_same_ticket_with_none_is() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        claimed_ticket(&w, "door");
        // no PR names it: back on it goes to Planning, and a claim takes it out again
        assert_eq!(step_move(&w, "PRJ-2121", "back_on_it", "you").code, 0);
        assert_eq!(kept(&w, "PRJ-2121")["state"], "plan");
        assert_eq!(step_move(&w, "PRJ-2121", "claimed", "you").code, 0);
        github(&w, &[(138, "PRJ-2121", "open")]);
        check(&w, LATER);
        for (event, by) in [("back_on_it", "you"), ("back_on_it", "check")] {
            let run = step_move(&w, "PRJ-2121", event, by);
            assert_eq!(run.code, 1, "{event} by {by}: {}", run.out);
            let state = kept(&w, "PRJ-2121");
            assert_eq!(state["state"], "not_yours", "it stays");
            assert_eq!(state["parked"], true);
        }
    }

    #[test]
    fn the_door_refuses_a_plan_on_a_claimed_ticket() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve(&w, "door4");
        assert_eq!(
            post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}))["ok"],
            true
        );
        server.stop();
        let claimed = w.run(
            &[("PR_WATCH_BY", "the board")],
            "",
            &["claim-ticket", "PRJ-2121"],
        );
        assert_eq!(claimed.code, 0, "{}", claimed.err);
        assert_eq!(kept(&w, "PRJ-2121")["state"], "not_yours");
        let run = step_move(&w, "PRJ-2121", "back_on_it", "you");
        assert_eq!(run.code, 1, "{}", run.out);
        assert!(
            run.err.contains("is claimed by the board"),
            "the line names the claim: {}",
            run.err
        );
        assert_eq!(kept(&w, "PRJ-2121")["state"], "not_yours", "it stays");
        let back = w.run(&[], "", &["unclaim-ticket", "PRJ-2121"]);
        assert_eq!(back.code, 0, "{}", back.err);
        assert_eq!(
            kept(&w, "PRJ-2121")["state"],
            "plan",
            "a give-back still plans"
        );
    }

    #[test]
    fn a_move_into_the_session_steps_with_a_pr_on_the_ticket_is_parked_whoever_sends_it() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve(&w, "door2");
        assert_eq!(
            post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}))["ok"],
            true
        );
        server.stop();
        assert_eq!(kept(&w, "PRJ-2121")["state"], "read");
        github(&w, &[(138, "PRJ-2121", "open")]);
        check(&w, LATER);
        let run = step_move(&w, "PRJ-2121", "plan", "session:t");
        assert_eq!(run.code, 1, "{}", run.out);
        assert_eq!(kept(&w, "PRJ-2121")["state"], "read", "it stays");
        assert_eq!(kept(&w, "PRJ-2121")["parked"], true);
    }

    #[test]
    fn a_move_that_fails_a_rule_and_a_move_with_no_row_both_park_and_the_lines_tell_them_apart() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        claimed_ticket(&w, "door3");
        github(&w, &[(138, "PRJ-2121", "open")]);
        check(&w, LATER);
        let ruled = step_move(&w, "PRJ-2121", "back_on_it", "you");
        let said = ruled.err.clone();
        assert!(
            said.contains("Planning")
                && said.contains("no plan session while someone is on the ticket"),
            "{said}"
        );
        assert_eq!(kept(&w, "PRJ-2121")["parked"], true);
        // park by hand: lifted by any move that works
        assert_eq!(step_move(&w, "PRJ-2121", "stop", "you").code, 1);
        let norow = step_move(&w, "PRJ-2121", "build_it", "you");
        assert!(norow.err.contains("not a next step"), "{}", norow.err);
        assert!(!norow.err.contains("no plan session"), "{}", norow.err);
        assert!(!said.contains("not a next step"), "{said}");
        assert_eq!(kept(&w, "PRJ-2121")["parked"], true);
    }
}

mod tickets_on_prs {
    //! A ticket row whose session runs links to its card on My PRs (`onPrs`); a row nothing runs on has no link.
    use crate::common;

    use common::ticketworld::{check, github, post, row, serve, setup, sub, ticket};
    use serde_json::{json, Value};

    #[test]
    fn a_row_whose_session_runs_links_to_its_card_on_my_prs() {
        let (w, _jira) = setup(&[
            ticket("PRJ-3003", "Add the void flag"),
            ticket("PRJ-3004", "Fix the rounding"),
        ]);
        let server = serve(&w, "onprs");
        assert_eq!(row(&w, "PRJ-3003")["onPrs"], Value::Null);

        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-3003"}));
        assert_eq!(started["ok"], true, "{started}");
        let running = row(&w, "PRJ-3003");
        assert_eq!(running["onPrs"], "#my-prs/ticket/PRJ-3003", "{running}");
        assert_eq!(running["button"], Value::Null, "{running}");
        assert_eq!(
            row(&w, "PRJ-3004")["onPrs"],
            Value::Null,
            "nothing runs on the other"
        );
        server.stop();
    }

    /// `t` filed under `parent` in Jira, as a Task, Story or Sub-task, the parent's own row not in the list.
    fn under(mut t: Value, kind: &str, parent: &str) -> Value {
        t["fields"]["issuetype"] = json!({"name": kind, "subtask": kind == "Sub-task"});
        t["fields"]["parent"] = json!({"key": parent, "fields": {"summary": "The epic"}});
        t
    }

    /// The `onPrs` of the row of `key` once a session runs on it, and the story the groups give the same key.
    fn link_and_story(tickets: &[Value], key: &str) -> (Value, Value) {
        let (w, _jira) = setup(tickets);
        let server = serve(&w, "onprsstory");
        let started = post(&server, "/api/tickets/start", &json!({"key": key}));
        assert_eq!(started["ok"], true, "{started}");
        let link = row(&w, key)["onPrs"].clone();
        let groups = server
            .api(
                "GET",
                &format!("/api/tickets/groups?keys={key}"),
                &json!({}),
            )
            .json();
        server.stop();
        (link, groups["tickets"][key]["story"].clone())
    }

    fn agrees(tickets: &[Value], key: &str, story: &str) {
        let (link, filed) = link_and_story(tickets, key);
        assert_eq!(filed, story, "the groups file {key} under {story}");
        assert_eq!(link, format!("#my-prs/ticket/{story}"), "{key}");
    }

    #[test]
    fn a_lone_ticket_under_an_epic_that_is_no_row_links_to_its_own_key() {
        let task = under(ticket("PRJ-3010", "Fix it"), "Task", "PRJ-1688");
        agrees(&[task], "PRJ-3010", "PRJ-3010");
    }

    #[test]
    fn a_story_under_its_epic_links_to_its_own_key() {
        let story = under(ticket("PRJ-3011", "Add it"), "Story", "PRJ-1688");
        agrees(&[story], "PRJ-3011", "PRJ-3011");
    }

    #[test]
    fn a_subtask_drawn_under_its_story_links_to_the_story() {
        let story = under(ticket("PRJ-3012", "Add it"), "Story", "PRJ-1688");
        let part = sub("PRJ-3013", ("To Do", "new"), "PRJ-3012");
        agrees(&[story, part], "PRJ-3013", "PRJ-3012");
    }

    #[test]
    fn a_subtask_shown_as_a_top_row_for_want_of_its_story_links_to_its_own_key() {
        let part = sub("PRJ-2095", ("To Do", "new"), "PRJ-1719");
        agrees(&[part], "PRJ-2095", "PRJ-2095");
    }

    #[test]
    fn a_ticket_with_no_parent_links_to_its_own_key() {
        agrees(&[ticket("PRJ-3014", "Alone")], "PRJ-3014", "PRJ-3014");
    }

    #[test]
    fn the_hover_of_a_row_names_its_parent_and_a_row_with_no_parent_shows_only_its_type() {
        let task = under(ticket("PRJ-3015", "Fix it"), "Task", "PRJ-1688");
        let (w, _jira) = setup(&[task, ticket("PRJ-3016", "Alone")]);
        assert_eq!(
            row(&w, "PRJ-3015")["hover"],
            "Parent PRJ-1688: The epic · Task"
        );
        assert_eq!(row(&w, "PRJ-3016")["hover"], "Story");
    }

    #[test]
    fn a_start_refused_for_a_pr_on_the_ticket_names_the_pr_and_leaves_one_line_in_the_log() {
        let (w, _jira) = setup(&[ticket("PRJ-3003", "Add the void flag")]);
        github(&w, &[(167, "PRJ-3003", "open")]);
        check(&w, "2026-11-02T09:00:00Z");
        // The server runs on the real clock: its daily step would archive the check's log of that earlier day, and
        // under load that could land after the refusal's line. Archive it first, so the step finds nothing to move.
        assert_eq!(w.s.prw_with(&[], "", &["logs", "rotate"]).code, 0);
        let server = serve(&w, "refused");

        let refused = post(&server, "/api/tickets/start", &json!({"key": "PRJ-3003"}));
        assert_eq!(refused["ok"], false, "{refused}");
        let message = refused["message"].as_str().unwrap_or("");
        assert!(message.contains("#167"), "the PR is named: {refused}");
        server.stop();

        let log = std::fs::read_to_string(w.s.state().join("logs/actions.log")).unwrap_or_default();
        let lines: Vec<&str> = log
            .lines()
            .filter(|line| line.contains("tickets: PRJ-3003 start refused: "))
            .collect();
        assert_eq!(lines.len(), 1, "{log}");
        assert!(lines[0].ends_with(message), "{log}");
    }
}

mod tickets_others {
    //! A ticket's questions for others and its decisions, end to end over the server: a question its session left with
    //! `prw question` is listed on the tab, your answer (a text and the link to where it was decided) goes to the session,
    //! is kept with the question and becomes a decision of the story; an agreement you add yourself is a decision too.
    //! An answer with no link, or none, or a question that is not there, is refused and tells nothing. A session of yours
    //! keeps a decision with `prw decision`, with no link; `ticketside.js` then draws it with no ↗.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ticketworld::{post, row_in, say, serve, setup, ticket};
    use serde_json::json;

    const LINK: &str = "https://chat.example.test/thread/42";

    #[test]
    fn an_answer_to_a_question_for_others_goes_to_the_session_and_becomes_a_decision() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve(&w, "others");
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}));
        assert_eq!(started["ok"], true, "{started}");
        let id = (session_id(Kind::Plan, "PRJ-2121", "orders", ""), "others");
        let parts = w.s.home().join("q.json");
        std::fs::write(
            &parts,
            r#"{"title": "Nullable flag", "parts": ["Is the flag nullable?"]}"#,
        )
        .unwrap();
        let file = parts.to_str().unwrap();
        let asked = say(
            &w,
            id,
            &[
                "question", "PRJ-2121", "--for", "ann", "--blocks", "none", "--file", file,
            ],
        );
        assert_eq!(asked.code, 0, "{}", asked.err);

        // the tab lists it, newest first
        let tab = server
            .get(&format!("/api/tickets?t={}", server.token))
            .json();
        assert_eq!(tab["questions"][0]["id"], "q1", "{tab}");
        assert_eq!(tab["questions"][0]["key"], "PRJ-2121");
        assert_eq!(tab["questions"][0]["for"], "ann");
        assert_eq!(tab["questions"][0]["answer"], json!(null));

        // refused: no link, no text, no such question, and nothing is told
        for body in [
            json!({"key": "PRJ-2121", "id": "q1", "text": "No, it is not", "link": ""}),
            json!({"key": "PRJ-2121", "id": "q1", "text": "  ", "link": LINK}),
            json!({"key": "PRJ-2121", "id": "q9", "text": "No", "link": LINK}),
        ] {
            let refused = post(&server, "/api/tickets/question", &body);
            assert_eq!(refused["ok"], false, "{body}: {refused}");
        }
        let typed = || std::fs::read_to_string(w.log("others")).unwrap_or_default();
        assert!(!typed().contains("answered question"), "nothing was told");

        // the answer: the session hears it with its link, the question keeps it, the story has the decision
        let sent_ok = post(
            &server,
            "/api/tickets/question",
            &json!({"key": "PRJ-2121", "id": "q1", "text": "No, it is not nullable", "link": LINK}),
        );
        assert_eq!(sent_ok["ok"], true, "{sent_ok}");
        assert!(common::wait(|| typed().contains("prw decided PRJ-2121 q1")));
        let told = typed();
        assert!(
            told.contains("No, it is not nullable") && told.contains(LINK),
            "{told}"
        );
        assert!(told.contains("prw decided PRJ-2121 q1"), "{told}");
        let tab = sent_ok["answer"].clone();
        assert_eq!(
            tab["questions"][0]["answer"]["text"],
            "No, it is not nullable"
        );
        let decided = row_in(&tab, "PRJ-2121")["side"]["decisions"].clone();
        assert_eq!(decided[0]["link"], LINK);
        assert_eq!(decided[0]["question"], "PRJ-2121/q1");

        // an agreement of your own: text and link, newest first
        let added = post(
            &server,
            "/api/tickets/decision",
            &json!({"key": "PRJ-2121", "text": "Ship it behind the flag", "link": LINK}),
        );
        assert_eq!(added["ok"], true, "{added}");
        let decided = row_in(&added["answer"], "PRJ-2121")["side"]["decisions"].clone();
        assert_eq!(decided[0]["text"], "Ship it behind the flag");
        assert_eq!(decided.as_array().unwrap().len(), 2);
        let bad = post(
            &server,
            "/api/tickets/decision",
            &json!({"key": "PRJ-2121", "text": "x", "link": "no"}),
        );
        assert_eq!(bad["ok"], false);
        server.stop();
    }

    #[test]
    fn a_session_of_yours_keeps_a_decision_the_ticket_side_shows() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve(&w, "noted");
        let said = "no jq, the integrity test runs in LocalStack";
        let kept = w.s.prw(&["decision", "PRJ-2121", said]);
        assert_eq!(kept.code, 0, "{}", kept.err);
        let tab = server
            .get(&format!("/api/tickets?t={}", server.token))
            .json();
        let decided = row_in(&tab, "PRJ-2121")["side"]["decisions"].clone();
        assert_eq!(decided[0]["text"], said, "{decided}");
        assert_eq!(decided[0]["link"], "");
        assert_eq!(decided.as_array().unwrap().len(), 1);

        // a link that is given is kept with the decision, and a bad one is refused
        let link = "https://example.test/thread/1";
        let linked = w.s.prw(&["decision", "PRJ-2121", "second", "--link", link]);
        assert_eq!(linked.code, 0, "{}", linked.err);
        let tab = server
            .get(&format!("/api/tickets?t={}", server.token))
            .json();
        let decided = row_in(&tab, "PRJ-2121")["side"]["decisions"].clone();
        assert!(decided.to_string().contains(link), "{decided}");
        assert_ne!(
            w.s.prw(&["decision", "PRJ-2121", "x", "--link", "no"]).code,
            0
        );

        // a text must say something
        assert_ne!(w.s.prw(&["decision", "PRJ-2121", "  "]).code, 0);
        let tab = server
            .get(&format!("/api/tickets?t={}", server.token))
            .json();
        let decided = row_in(&tab, "PRJ-2121")["side"]["decisions"].clone();
        assert_eq!(decided.as_array().unwrap().len(), 2);
        server.stop();
    }
}

mod tickets_own {
    //! A plan or build session hands a ticket with nothing to code back with `prw yield <KEY> "<why>"`: the claim is marked
    //! as an own task, the step is Not yours, the session ends, Start and the check leave it, and a story is refused.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::jiraworld::issue;
    use common::ticketworld::{
        check, github, jira_with, kept, post, row, say, serve, setup, stage, sub, ticket, world_of,
        MOVES, T0,
    };
    use common::wait;
    use common::World;
    use serde_json::{json, Value};
    use testkit::FakeJira;

    const LATER: &str = "2026-11-02T09:05:00Z";

    #[test]
    fn own_hands_a_ticket_back_ends_its_session_and_keeps_it_from_plan() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve(&w, "own");
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}));
        assert_eq!(started["ok"], true, "{started}");
        let id = (session_id(Kind::Plan, "PRJ-2121", "orders", ""), "own");
        w.launches("own", 1);
        assert_eq!(say(&w, id, &["step", "PRJ-2121", "plan"]).code, 0);

        let owned = say(&w, id, &["yield", "PRJ-2121", "staging walk, by hand"]);
        assert_eq!(owned.code, 0, "{}", owned.err);
        assert_eq!(kept(&w, "PRJ-2121")["state"], "not_yours");
        assert!(wait(|| w.state_of(id.0) == "ended"));
        assert_eq!(
            stage(&w, "PRJ-2121")["text"],
            "Your own task · staging walk, by hand"
        );
        let row = row(&w, "PRJ-2121");
        assert!(
            row["card"]["say"]
                .as_str()
                .unwrap()
                .starts_with("your own task"),
            "{row}"
        );
        assert!(row["button"].is_null(), "{row}");
        let again = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}));
        assert_eq!(again["ok"], false, "{again}");
        check(&w, LATER);
        assert_eq!(kept(&w, "PRJ-2121")["state"], "not_yours");
        server.stop();
    }

    #[test]
    fn own_moves_a_ticket_with_no_code_to_pending() {
        let key = "PRJ-2121";
        let mine = [ticket(key, "Add the void flag to orders")];
        let status =
            json!({"fields": {"status": {"name": "To Do", "statusCategory": {"key": "new"}},
            "issuetype": {"name": "Story"}, "project": {"key": "PRJ"}}})
            .to_string();
        let offered = json!({"transitions": [{"id": "51", "name": "Hold",
            "to": {"name": "Pending", "statusCategory": {"key": "indeterminate"}}}]})
        .to_string();
        let jira = jira_with(
            &mine,
            &[
                (
                    "GET /rest/api/3/issue/PRJ-2121?fields=status,issuetype,project",
                    &status,
                ),
                ("GET /rest/api/3/issue/PRJ-2121/transitions", &offered),
                ("POST /rest/api/3/issue/PRJ-2121/transitions", ""),
            ],
        );
        let w = world_of(&jira, &[("acme/ops", "ops"), ("acme/orders", "orders")]);
        let _remote = common::gitworld::remote(&w.s);
        check(&w, T0);
        let moves: Value = serde_json::from_str(MOVES).unwrap();
        let moves = json!({"jira_moves": {"hand": {"status": "Pending", "how": "auto"}, "start": moves["start"],
            "pr": moves["pr"], "merge": moves["merge"], "story": moves["story"]}});
        w.s.config(
            &json!({"jira_site": jira.url, "me": "me", "check_interval": 0, "tickets": moves,
            "repos": [{"repo": "acme/ops", "name": "ops"}, {"repo": "acme/orders", "name": "orders"}]})
            .to_string(),
        );
        let server = serve(&w, "own4");
        let started = post(&server, "/api/tickets/start", &json!({"key": key}));
        assert_eq!(started["ok"], true, "{started}");
        let id = (session_id(Kind::Plan, "PRJ-2121", "orders", ""), "own4");
        assert_eq!(say(&w, id, &["step", key, "plan"]).code, 0);
        assert_eq!(
            say(&w, id, &["yield", key, "a walk by hand, no code"]).code,
            0
        );
        assert!(jira.writes().is_empty(), "nothing moves before the check");
        check(&w, LATER);
        let writes: Vec<String> = jira.writes().iter().map(|one| one.body.clone()).collect();
        assert_eq!(writes.len(), 1, "{writes:?}");
        assert!(writes[0].contains("\"51\""), "{writes:?}");
        server.stop();
    }

    #[test]
    fn own_on_a_subtask_works_and_on_a_story_is_refused() {
        let story = issue(
            "PRJ-1",
            "The story",
            "Story",
            ("In Progress", "indeterminate"),
            Some("active"),
        );
        let (w, _jira) = setup(&[story, sub("PRJ-3", ("To Do", "new"), "PRJ-1")]);
        let server = serve(&w, "own2");
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-3"}));
        assert_eq!(started["ok"], true, "{started}");
        let id = (session_id(Kind::Plan, "PRJ-3", "orders", ""), "own2");
        assert_eq!(say(&w, id, &["step", "PRJ-3", "plan"]).code, 0);

        let refused = say(&w, id, &["yield", "PRJ-1", "x"]);
        assert_eq!(refused.code, 2, "{}", refused.out);
        assert!(
            refused
                .err
                .contains("yield takes a subtask or a lone ticket"),
            "{}",
            refused.err
        );
        assert_ne!(stage(&w, "PRJ-3")["text"], "Your own task · x");
        assert_eq!(say(&w, id, &["yield", "PRJ-3", "x"]).code, 0);
        assert_eq!(stage(&w, "PRJ-3")["text"], "Your own task · x");
        server.stop();
    }

    #[test]
    fn an_own_task_still_reminds_after_four_hours() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve(&w, "own3");
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}));
        assert_eq!(started["ok"], true, "{started}");
        let id = (session_id(Kind::Plan, "PRJ-2121", "orders", ""), "own3");
        assert_eq!(say(&w, id, &["step", "PRJ-2121", "plan"]).code, 0);
        assert_eq!(say(&w, id, &["yield", "PRJ-2121", "walk"]).code, 0);
        let notes = w.s.home().join("notices.log");
        let notes = notes.to_str().unwrap().to_string();
        *w.now.borrow_mut() = "2026-11-02T14:00:00Z".into();
        let run = w.run(&[("PRW_NOTIFY_LOG", &notes)], "", &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let told = std::fs::read_to_string(&notes).unwrap_or_default();
        assert_eq!(told.lines().count(), 1, "{told}");
        assert!(told.contains("PRJ-2121"), "{told}");
        server.stop();
    }

    /// The claim note kept on `key`, as stored.
    fn claim_note(w: &World, key: &str) -> Option<String> {
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        db.query_row(
            "SELECT value FROM serve WHERE name = ?1",
            [format!("note:ticket-claim:{key}")],
            |row| row.get(0),
        )
        .ok()
    }

    /// PRJ-2121 started and at Not yours under a claim (an own task with `own`, else a plain claim), then PR 138 of
    /// yours opens on it. The fake Jira lives as long as it is held.
    fn claimed_with_a_pr(tag: &str, own: bool) -> (World, FakeJira) {
        let (w, jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve(&w, tag);
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}));
        assert_eq!(started["ok"], true, "{started}");
        let id = (session_id(Kind::Plan, "PRJ-2121", "orders", ""), tag);
        assert_eq!(say(&w, id, &["step", "PRJ-2121", "plan"]).code, 0);
        let words: &[&str] = if own {
            &["yield", "PRJ-2121", "a walk by hand, no code"]
        } else {
            &["claim-ticket", "PRJ-2121"]
        };
        let claimed = say(&w, id, words);
        assert_eq!(claimed.code, 0, "{}", claimed.err);
        server.stop();
        assert_eq!(kept(&w, "PRJ-2121")["state"], "not_yours");
        github(&w, &[(138, "PRJ-2121", "open")]);
        (w, jira)
    }

    fn pr_opened_moves(w: &World) -> Vec<Value> {
        w.run(&[], "", &["state", "moves", "--json"]).json()["moves"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|one| one["key"] == "PRJ-2121" && one["event"] == "pr_opened")
            .cloned()
            .collect()
    }

    #[test]
    fn an_own_task_ends_at_the_check_when_a_pr_of_yours_is_open_on_it() {
        let (w, _jira) = claimed_with_a_pr("ownpr", true);
        check(&w, LATER);
        assert_eq!(claim_note(&w, "PRJ-2121"), None, "the claim is gone");
        let state = kept(&w, "PRJ-2121");
        assert_eq!(state["state"], "pr", "{state}");
        assert_eq!(state["why"], "a PR of yours opened: #138", "{state}");
        let moved = pr_opened_moves(&w);
        assert_eq!(moved.len(), 1, "{moved:?}");
        assert_eq!(moved[0]["by"], "check");
        check(&w, LATER);
        assert_eq!(pr_opened_moves(&w).len(), 1, "a second check moves nothing");
        assert_eq!(kept(&w, "PRJ-2121")["state"], "pr");
    }

    #[test]
    fn a_plain_claim_with_a_pr_of_yours_open_stays() {
        let (w, _jira) = claimed_with_a_pr("plainpr", false);
        check(&w, LATER);
        check(&w, LATER);
        assert!(claim_note(&w, "PRJ-2121").is_some(), "the claim stays");
        assert_eq!(kept(&w, "PRJ-2121")["state"], "not_yours");
        assert!(pr_opened_moves(&w).is_empty());
    }
}

mod tickets_page_answers {
    //! The page's two answers keep the old app's shape, end to end: the ticket's card says where it is and whose move it is
    //! (`say`, `owner`, `tone`: `ticketsubs.js` prints "owner say"), and the groups answer is a map by key
    //! (`groupskeep.js` runs `Object.assign({}, got.tickets)` on it) whose `running` is true while a plan or build
    //! session lives.
    use crate::common;

    use common::server::Server;
    use common::ticketworld::{kept, post, row, serve, setup, ticket};
    use common::World;
    use serde_json::{json, Value};

    const YOU: &str = "You:";
    const NOT_YOU: &str = "Nothing for you now:";
    const KEY: &str = "PRJ-2121";

    fn groups(server: &Server, keys: &str) -> Value {
        server
            .api(
                "GET",
                &format!("/api/tickets/groups?keys={keys}"),
                &json!({}),
            )
            .json()
    }

    fn step(w: &World, event: &str) {
        let by = if event == "build_it" {
            "you"
        } else {
            "session:t"
        };
        let run = w.run(&[], "", &["state", "move", "step", KEY, event, "--by", by]);
        assert_eq!(run.code, 0, "{event}: {}", run.err);
    }

    /// The card's three words now: (owner, say, tone).
    fn said(w: &World) -> (String, String, String) {
        let card = row(w, KEY)["card"].clone();
        let text = |field: &str| card[field].as_str().unwrap_or("<missing>").to_string();
        (text("owner"), text("say"), text("tone"))
    }

    /// A slow start still says "its plan session is starting."; the card settles once the session is up.
    fn wait_until_started(w: &World) {
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while said(w).1.ends_with("session is starting.") && std::time::Instant::now() < deadline {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }

    fn is(w: &World, owner: &str, say: &str, tone: &str) {
        assert_eq!(said(w), (owner.into(), say.into(), tone.into()));
    }

    #[test]
    fn the_card_says_where_the_ticket_is_and_whose_move_it_is_at_each_step() {
        let (w, _jira) = setup(&[ticket(KEY, "Add the void flag to orders")]);
        let server = serve(&w, "page-says");
        assert_eq!(
            post(&server, "/api/tickets/start", &json!({"key": KEY}))["ok"],
            true
        );
        wait_until_started(&w);
        let begun = kept(&w, KEY)["state"].as_str().unwrap().to_string();
        let reads = "it reads the ticket and writes the plan.";
        is(
            &w,
            NOT_YOU,
            if begun == "plan" {
                "it writes the plan."
            } else {
                reads
            },
            "run",
        );

        step(&w, "plan");
        is(&w, NOT_YOU, "it writes the plan.", "run");

        std::fs::write(
        w.s.state().join("tickets").join(KEY).join("plan.md"),
        "Repo: orders\n- [done] A voided order is flagged\n- [planned] The flag is in the export\n",
    )
    .unwrap();
        step(&w, "written");
        is(
            &w,
            YOU,
            "its plan is ready, 2 criteria. Build it starts the build.",
            "you",
        );

        step(&w, "build_it");
        is(&w, NOT_YOU, "it builds the change, 1 of 2 criteria.", "run");

        step(&w, "test");
        is(&w, NOT_YOU, "it runs the repo's tests.", "run");

        step(&w, "pr_opened");
        is(&w, NOT_YOU, "it opens the PR.", "run");
        server.stop();
    }

    #[test]
    fn a_question_and_a_stop_are_the_users_move() {
        let (w, _jira) = setup(&[ticket(KEY, "Add the void flag to orders")]);
        let server = serve(&w, "page-yours");
        assert_eq!(
            post(&server, "/api/tickets/start", &json!({"key": KEY}))["ok"],
            true
        );
        step(&w, "plan");
        let asked = w.run(
            &[("PR_WATCH_BACKGROUND", "t")],
            "",
            &["ask", KEY, "Which", "flag?"],
        );
        assert_eq!(asked.code, 0, "{}", asked.err);
        is(
            &w,
            YOU,
            "answer its question before it plans the build.",
            "you",
        );

        let stopped = post(&server, "/api/tickets/stop", &json!({"key": KEY}));
        assert_eq!(stopped["ok"], true, "{stopped}");
        is(
            &w,
            YOU,
            "you stopped it. Resume goes on from its plan.",
            "you",
        );
        server.stop();
    }

    #[test]
    fn the_groups_answer_is_a_map_by_key_and_running_follows_the_step() {
        let (w, _jira) = setup(&[ticket(KEY, "Add the void flag to orders")]);
        let server = serve(&w, "page-groups");

        // before any session: a map, the key found, not running
        let before = groups(&server, KEY);
        assert!(before["tickets"].is_object(), "{before}");
        assert_eq!(before["tickets"][KEY]["running"], false);
        assert_eq!(before["tickets"][KEY]["card"], Value::Null);

        assert_eq!(
            post(&server, "/api/tickets/start", &json!({"key": KEY}))["ok"],
            true
        );
        // what groupsKeep.next does: Object.assign({}, got.tickets), then a PR looks its group up by key
        let got = groups(&server, &format!("{KEY},PRJ-6999"));
        let found = got["tickets"].as_object().expect("a map by key");
        let group = &found[KEY];
        assert_eq!(group["key"], KEY);
        assert_eq!(group["running"], true, "a plan session lives");
        assert_eq!(group["card"]["stop"], true);
        assert_eq!(group["card"]["owner"], NOT_YOU);
        assert_eq!(group["listed"], true);
        // a key the read does not have keeps its key and link alone
        assert_eq!(found["PRJ-6999"]["listed"], false);
        assert_eq!(found["PRJ-6999"]["running"], false);
        assert_eq!(found["PRJ-6999"]["story"], "PRJ-6999");

        let stopped = post(&server, "/api/tickets/stop", &json!({"key": KEY}));
        assert_eq!(stopped["ok"], true, "{stopped}");
        assert_eq!(groups(&server, KEY)["tickets"][KEY]["running"], false);
        server.stop();
    }

    fn start(w: &World, server: &Server) {
        assert_eq!(
            post(server, "/api/tickets/start", &json!({"key": KEY}))["ok"],
            true
        );
        wait_until_started(w);
    }

    /// KEY's step from its start to Build, with a plan on disk.
    fn to_build(w: &World) {
        step(w, "plan");
        std::fs::write(
            w.s.state().join("tickets").join(KEY).join("plan.md"),
            "Repo: orders\n- [planned] A voided order is flagged\n",
        )
        .unwrap();
        step(w, "written");
        step(w, "build_it");
    }

    #[test]
    fn a_ticket_at_moving_in_jira_keeps_its_card_until_done() {
        let (w, _jira) = setup(&[ticket(KEY, "Add the void flag to orders")]);
        let server = serve(&w, "page-moving");
        start(&w, &server);
        to_build(&w);
        for event in ["test", "pr_opened"] {
            step(&w, event);
        }
        let run = w.run(
            &[],
            "",
            &["state", "move", "step", KEY, "merged", "--by", "check"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
        step(&w, "delivered");
        assert_eq!(kept(&w, KEY)["state"], "moving_jira");

        let group = groups(&server, KEY)["tickets"][KEY].clone();
        assert_eq!(group["running"], true, "the step is on: {group}");
        assert_eq!(
            group["card"]["stop"], false,
            "a merged ticket has nothing to stop: {group}"
        );
        assert_eq!(group["card"]["merged"], 1, "{group}");
        assert!(
            group["card"]["say"]
                .as_str()
                .unwrap()
                .starts_with("moving in Jira"),
            "{group}"
        );

        let run = w.run(
            &[],
            "",
            &["state", "move", "step", KEY, "in_jira", "--by", "check"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(groups(&server, KEY)["tickets"][KEY]["running"], false);
        server.stop();
    }

    #[test]
    fn a_ticket_whose_pr_closed_unmerged_has_no_card() {
        let (w, _jira) = setup(&[ticket(KEY, "Add the void flag to orders")]);
        let server = serve(&w, "page-closed");
        start(&w, &server);
        to_build(&w);
        for event in ["test", "pr_opened"] {
            step(&w, event);
        }
        let run = w.run(
            &[],
            "",
            &["state", "move", "step", KEY, "pr_closed", "--by", "check"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(kept(&w, KEY)["state"], "over");
        let group = groups(&server, KEY)["tickets"][KEY].clone();
        assert_eq!(group["running"], false, "nothing to press at Over: {group}");
        server.stop();
    }
}

mod tickets_parts {
    //! A ticket's parts, end to end: `prw` run as a program in the sandbox with the fake Jira, the fake gh, the fake claude and a
    //! real git remote. The plan names a change in a second watched repo (`Also in:`): PR Watch's own session starts there,
    //! once, beside the ticket's session, is told Build it when the ticket builds, opens its PR with `prw pr-staged
    //! <KEY>@<repo>`, and ends once that PR is open; the plan's `Merges first:` holds the part's PR until the ticket's merges.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{answer, node, open_prs_with, world_for};
    use common::gitworld::git;
    use common::ticketworld::{
        check, check_with, post, prompt, say, serve, setup_with_remote, stage, ticket,
    };
    use common::wait;
    use serde_json::{json, Value};

    const KEY: &str = "PRJ-10";
    fn story_id() -> &'static str {
        session_id(Kind::Plan, "PRJ-10", "orders", "")
    }
    fn part_id() -> &'static str {
        session_id(Kind::Build, "PRJ-10", "ops", "")
    }
    const URL: &str = "https://github.com/acme/ops/pull/168";

    fn creates(w: &common::World) -> Vec<Vec<String>> {
        w.s.gh_calls()
            .into_iter()
            .filter(|call| call.starts_with(&["pr".to_string(), "create".to_string()]))
            .collect()
    }

    fn parts(w: &common::World) -> Vec<Value> {
        w.sheet()
            .into_iter()
            .filter(|one| one["key"] == "PRJ-10@ops")
            .collect()
    }

    #[test]
    fn a_plans_other_repo_gets_a_session_that_builds_its_part_and_its_pr_merges_after_the_first() {
        let (w, _jira, remote) = setup_with_remote(&[ticket(KEY, "Add the void flag to orders")]);
        // ops has the same remote as orders in this sandbox
        let config = w.s.home().join(".gitconfig");
        let mut text = std::fs::read_to_string(&config).unwrap();
        text.push_str(&format!(
        "[url \"{}\"]\n\tinsteadOf = https://github.com/acme/ops.git\n\tinsteadOf = git@github.com:acme/ops.git\n",
        remote.dir.display()
    ));
        std::fs::write(&config, text).unwrap();
        let server = serve(&w, "story");
        assert_eq!(
            post(&server, "/api/tickets/start", &json!({"key": KEY}))["ok"],
            true
        );
        for word in ["plan", "planned"] {
            assert_eq!(say(&w, (story_id(), "story"), &["step", KEY, word]).code, 0);
        }
        let work = w.s.state().join("tickets").join(KEY);
        std::fs::create_dir_all(&work).unwrap();
        std::fs::write(
        work.join("plan.md"),
        "Repo: orders\nAlso in: ops: the ops side of the void flag\nAlso in: nowhere: not watched\nMerges first: orders\n",
    )
    .unwrap();
        std::fs::write(work.join("notes-ops.md"), "Base: main, nothing else\n").unwrap();

        // the plan is ready: the part starts in ops, once, with its own folder and its change in the first prompt
        check_with(&w, "2026-11-02T09:05:00Z", "part");
        let mine = parts(&w);
        assert_eq!(mine.len(), 1, "{:?}", w.sheet());
        assert_eq!(mine[0]["id"], part_id());
        assert_eq!(mine[0]["kind"], "build");
        assert!(
            mine[0]["folder"].as_str().unwrap().ends_with("ops-PRJ-10"),
            "{}",
            mine[0]
        );
        let first = prompt(&w, "part", 0);
        assert!(first.contains("the ops side of the void flag"), "{first}");
        assert!(first.contains("PRJ-10@ops"), "{first}");
        assert!(
            first.contains(work.to_str().unwrap()) || first.contains("$WORK"),
            "{first}"
        );
        assert!(
            w.session(story_id()).is_some(),
            "the ticket's own session goes on"
        );
        check_with(&w, "2026-11-02T09:06:00Z", "part");
        assert_eq!(parts(&w).len(), 1, "a second check starts no second part");
        assert_eq!(w.launches("part", 1).len(), 1);

        // Build it on the ticket: the part is told at the next check, not before
        let log = |name: &str| std::fs::read_to_string(w.log(name)).unwrap_or_default();
        assert!(!log("part").contains("Build it"));
        let version = stage(&w, KEY)["version"].clone();
        let built = post(
            &server,
            "/api/tickets/build",
            &json!({"key": KEY, "version": version}),
        );
        assert_eq!(built["ok"], true, "{built}");
        check_with(&w, "2026-11-02T09:07:00Z", "part");
        assert!(wait(|| log("part").contains("Build it")), "{}", log("part"));
        // main is the part's base and its folder is on it: no base line comes with Build it
        assert!(!log("part").contains("Your folder"), "{}", log("part"));

        // the part stages its change in ops and says its word: one branch, one commit, one PR, ready for review
        let folder = w.s.state().join("checkouts/tickets/ops-PRJ-10");
        std::fs::write(folder.join("ops.txt"), "the ops side\n").unwrap();
        git(&w.s, &folder, &["add", "ops.txt"]);
        let (message, body) = (work.join("commit-ops.md"), work.join("description-ops.md"));
        std::fs::write(&message, "Add the ops side of the void flag\n").unwrap();
        std::fs::write(&body, "What: the ops side.\nWhy: PRJ-10.\n").unwrap();
        w.s.world(
            &json!({"answers": [answer(&["pr", "create"], &[], format!("{URL}\n"))]}).to_string(),
        );
        let words = [
            "pr-staged",
            "PRJ-10@ops",
            "--title",
            "Add the ops side",
            "--message-file",
            message.to_str().unwrap(),
            "--body-file",
            body.to_str().unwrap(),
        ];
        let opened = say(&w, (part_id(), "part"), &words);
        assert_eq!(opened.code, 0, "{}", opened.err);
        assert!(opened.out.contains(URL), "{}", opened.out);
        let made = creates(&w);
        assert_eq!(made.len(), 1, "{made:?}");
        let at = |flag: &str| {
            let place = made[0].iter().position(|arg| arg == flag).unwrap();
            made[0][place + 1].clone()
        };
        assert_eq!(
            (at("--repo"), at("--head"), at("--base"), at("--title")),
            (
                "acme/ops".into(),
                KEY.into(),
                "main".into(),
                "[PRJ-10] Add the ops side".into()
            )
        );
        assert!(!made[0].iter().any(|arg| arg.contains("draft")), "{made:?}");
        assert_eq!(remote.commits_over(&w.s, "main", KEY), 1);
        assert_eq!(remote.file_of(&w.s, KEY, "ops.txt"), "the ops side");

        // both PRs are known at the next check: the part's session ends, and the ops PR waits for the orders PR
        let (theirs, ours) = (
            node(167, "me", "PRJ-10 The orders side", json!({})),
            node(168, "me", "[PRJ-10] Add the ops side", json!({})),
        );
        let ops = vec![
            answer(
                &["api", "repos/acme/ops/pulls?state=open&per_page=100"],
                &[],
                "168\n".into(),
            ),
            answer(
                &["api", "graphql"],
                &["name=ops"],
                world_for(&[(168, ours)]).to_string(),
            ),
            answer(
                &["api", "graphql"],
                &["refPrefix"],
                json!({"data": {"repository": {"refs": {"nodes": []}}}}).to_string(),
            ),
        ];
        open_prs_with(&w.s, &[(167, theirs)], ops);
        check(&w, "2026-11-02T09:08:00Z");
        assert!(wait(|| w.state_of(part_id()) == "ended"), "{:?}", w.sheet());
        let again = say(&w, (part_id(), "part"), &words);
        assert_eq!(again.code, 0, "{}", again.err);
        assert!(again.out.contains("no second PR"), "{}", again.out);
        assert_eq!(creates(&w).len(), 1);
        // the merge line shows only while Merge is on
        let mut config: Value = serde_json::from_str(
            &std::fs::read_to_string(w.s.state().join("config.json")).unwrap(),
        )
        .unwrap();
        config["auto_merge"] = json!({"on": true});
        w.s.config(&config.to_string());
        let cards = w.run(&[], "", &["cards", "--json"]).json();
        let held = |key: &str| {
            cards["cards"]
                .as_array()
                .unwrap()
                .iter()
                .find(|card| card["key"] == key)
                .map(|card| card["merge"]["text"].clone())
                .unwrap_or_else(|| panic!("{key} is on My PRs: {cards}"))
        };
        assert_eq!(held("ops#168"), "held: waits for orders #167 to merge");
        assert_ne!(held("orders#167"), "held: waits for orders #167 to merge");
    }

    #[test]
    fn a_part_ends_when_its_ticket_stops_and_starts_again_when_it_resumes() {
        let (w, _jira, remote) = setup_with_remote(&[ticket(KEY, "Add the void flag to orders")]);
        let config = w.s.home().join(".gitconfig");
        let mut text = std::fs::read_to_string(&config).unwrap();
        text.push_str(&format!(
            "[url \"{}\"]\n\tinsteadOf = https://github.com/acme/ops.git\n",
            remote.dir.display()
        ));
        std::fs::write(&config, text).unwrap();
        let server = serve(&w, "story");
        assert_eq!(
            post(&server, "/api/tickets/start", &json!({"key": KEY}))["ok"],
            true
        );
        for word in ["plan", "planned"] {
            assert_eq!(say(&w, (story_id(), "story"), &["step", KEY, word]).code, 0);
        }
        let work = w.s.state().join("tickets").join(KEY);
        std::fs::create_dir_all(&work).unwrap();
        std::fs::write(
            work.join("plan.md"),
            "Repo: orders\nAlso in: ops: the ops side\n",
        )
        .unwrap();
        check_with(&w, "2026-11-02T09:05:00Z", "part");
        assert_eq!(parts(&w).len(), 1);
        assert!(
            wait(|| w.state_of(part_id()) == "working"),
            "{:?}",
            w.sheet()
        );

        // Build it, then Stop on the ticket: its part ends at the next check
        let built = post(
            &server,
            "/api/tickets/build",
            &json!({"key": KEY, "version": stage(&w, KEY)["version"]}),
        );
        assert_eq!(built["ok"], true, "{built}");
        let stopped = post(
            &server,
            "/api/tickets/stop",
            &json!({"key": KEY, "version": stage(&w, KEY)["version"]}),
        );
        assert_eq!(stopped["ok"], true, "{stopped}");
        check_with(&w, "2026-11-02T09:06:00Z", "part");
        assert!(wait(|| w.state_of(part_id()) == "ended"), "{:?}", w.sheet());

        // Resume: the story's session goes on and the part's conversation is taken up again, under its own id
        let resumed = post(
            &server,
            "/api/tickets/resume",
            &json!({"key": KEY, "version": stage(&w, KEY)["version"]}),
        );
        assert_eq!(resumed["ok"], true, "{resumed}");
        for word in ["plan", "planned"] {
            assert_eq!(say(&w, (story_id(), "story"), &["step", KEY, word]).code, 0);
        }
        check_with(&w, "2026-11-02T09:07:00Z", "part");
        assert!(
            wait(|| w.state_of(part_id()) == "working"),
            "{:?}",
            w.sheet()
        );
        assert_eq!(parts(&w).len(), 1, "one record, taken up again");
    }
}

mod tickets_plan_card {
    //! The ticket's card shows the lines of the plan its session wrote in `$WORK/plan.md`, end to end: the repo the plan
    //! names and why, what else it needs, the tests not run here, and each criterion with its status; before the plan is
    //! written the card says "No plan yet.".
    use crate::common;

    use common::ticketworld::{post, row, serve, setup, ticket};
    use serde_json::json;

    #[test]
    fn the_card_shows_the_repo_lines_the_untested_tests_and_the_criteria_of_the_plan() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve(&w, "card");
        assert_eq!(
            post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}))["ok"],
            true
        );

        // no plan yet: the repo the start picked, and the reason for the empty list
        let card = row(&w, "PRJ-2121")["card"].clone();
        assert_eq!(card["repo"]["name"], "orders");
        assert_eq!(card["criteria"], json!([]));
        assert_eq!(card["empty"], "No plan yet.");

        let work = w.s.state().join("tickets").join("PRJ-2121");
        std::fs::write(
        work.join("plan.md"),
        "Repo: orders\nWhy this repo: it owns the order flag\nAlso needs: a queue topic in ops\n\
         Tests not run here: needs Kafka\n- [planned] A voided order is flagged\n  Test: flags_voided\n\
         - [test written] A cancelled order is not flagged\n- [done] The flag is in the export\n",
    )
    .unwrap();
        let card = row(&w, "PRJ-2121")["card"].clone();
        assert_eq!(card["repo"]["why"], "it owns the order flag");
        assert_eq!(card["repo"]["needs"], "Also needs: a queue topic in ops");
        assert_eq!(card["untested"], "Tests not run here: needs Kafka");
        assert_eq!(
            card["criteria"],
            json!([
                {"text": "A voided order is flagged", "status": "",
                 "pieces": [{"kind": "text", "text": "A voided order is flagged"}]},
                {"text": "A cancelled order is not flagged", "status": "test written",
                 "pieces": [{"kind": "text", "text": "A cancelled order is not flagged"}]},
                {"text": "The flag is in the export", "status": "done",
                 "pieces": [{"kind": "text", "text": "The flag is in the export"}]}
            ])
        );
        assert_eq!(card["empty"], "");
        server.stop();
    }
}

mod tickets_round {
    //! A ticket session's round of questions, end to end: `prw ask` takes several questions, each with a recommended answer
    //! and a why; My tickets shows them one by one; the presses of Accept, Write your own and Accept all are kept on the
    //! ticket; the last answer sends the whole round to the session as one message. A refused send keeps the last answer
    //! unkept, so the next press sends again. The send is an irreversible act: its own test.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ticketworld::{post, row, say, serve, setup, ticket};
    use serde_json::{json, Value};

    fn the_id() -> (&'static str, &'static str) {
        (session_id(Kind::Plan, "PRJ-3001", "orders", ""), "round")
    }

    fn round(w: &common::World, extra: &[&str]) -> Vec<String> {
        let mut words = vec![
            "ask",
            "PRJ-3001",
            "Which flag?",
            "--recommended",
            "A nullable one",
            "--why",
            "Orders may have none",
            "Where is it stored?",
        ];
        words.extend_from_slice(extra);
        let asked = say(w, the_id(), &words);
        assert_eq!(asked.code, 0, "{}", asked.err);
        words.iter().map(|word| word.to_string()).collect()
    }

    fn card(w: &common::World) -> Value {
        row(w, "PRJ-3001")["card"]["questions"][0].clone()
    }

    fn mark(server: &common::server::Server, marks: Value) -> Value {
        post(
            server,
            "/api/tickets/mark",
            &json!({"key": "PRJ-3001", "marks": marks}),
        )
    }

    #[test]
    fn a_round_shows_as_questions_and_goes_to_the_session_as_one_message() {
        let (w, _jira) = setup(&[ticket("PRJ-3001", "Add the void flag")]);
        let server = serve(&w, "round");
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-3001"}));
        assert_eq!(started["ok"], true, "{started}");
        w.launches("round", 1);
        round(&w, &[]);

        let shown = card(&w);
        assert_eq!(
            shown["text"], "1. Which flag? 2. Where is it stored?",
            "{shown}"
        );
        assert_eq!(shown["answer"], json!(null));
        assert_eq!(shown["left"], 2);
        assert_eq!(shown["acceptAll"], true);
        assert_eq!(shown["round"][0]["recommended"], "A nullable one");
        assert_eq!(shown["round"][0]["why"], "Orders may have none");
        assert_eq!(shown["round"][0]["text"], "Which flag?");
        assert_eq!(shown["round"][1]["recommended"], "");
        assert_eq!(shown["round"][1]["said"], "");

        // refused: no such question, nothing to accept on the second, empty words; nothing is kept
        for bad in [
            json!([{"n": 5, "accept": true}]),
            json!([{"n": 1, "accept": true}]),
            json!([{"n": 1, "text": "  "}]),
        ] {
            let refused = mark(&server, bad.clone());
            assert_eq!(refused["ok"], false, "{bad}: {refused}");
        }
        assert_eq!(card(&w)["left"], 2);

        // accept one: kept, so a reload shows it; the session hears nothing yet
        let one = mark(&server, json!([{"n": 0, "accept": true}]));
        assert_eq!(one["ok"], true, "{one}");
        let shown = card(&w);
        assert_eq!(
            shown["round"][0]["said"], "Accepted: A nullable one",
            "{shown}"
        );
        assert_eq!(shown["left"], 1);
        assert_eq!(
            shown["acceptAll"], false,
            "the open one has no recommended answer"
        );
        let typed = || std::fs::read_to_string(w.log("round")).unwrap_or_default();
        assert!(!typed().contains("round of questions"), "told too early");

        // a mark can be cleared and set again
        let cleared = mark(&server, json!([{"n": 0, "clear": true}]));
        assert_eq!(cleared["ok"], true, "{cleared}");
        assert_eq!(card(&w)["round"][0]["said"], "");
        mark(&server, json!([{"n": 0, "accept": true}]));

        // write the other: the round goes as one message
        let last = mark(&server, json!([{"n": 1, "text": "In the orders table"}]));
        assert_eq!(last["ok"], true, "{last}");
        assert!(common::wait(|| typed().contains("round of questions")));
        let told = typed();
        assert_eq!(told.matches("round of questions").count(), 1, "{told}");
        assert!(told.contains("1. Which flag?"), "{told}");
        assert!(
            told.contains("Accepted your recommended answer: A nullable one"),
            "{told}"
        );
        assert!(told.contains("2. Where is it stored?"), "{told}");
        assert!(told.contains("Their answer: In the orders table"), "{told}");
        assert_eq!(
            card(&w),
            json!(null),
            "the question is answered: the card asks nothing"
        );
        server.stop();
    }

    #[test]
    fn a_round_asked_again_keeps_your_answers_and_goes_again_at_your_next_press() {
        let (w, _jira) = setup(&[ticket("PRJ-3001", "Add the void flag")]);
        let server = serve(&w, "round");
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-3001"}));
        assert_eq!(started["ok"], true, "{started}");
        w.launches("round", 1);
        round(&w, &[]);
        let typed = || std::fs::read_to_string(w.log("round")).unwrap_or_default();
        let marked = mark(
            &server,
            json!([{"n": 0, "accept": true}, {"n": 1, "text": "In the orders table"}]),
        );
        assert_eq!(marked["ok"], true, "{marked}");
        assert!(common::wait(|| typed().contains("round of questions")));
        let again = say(
            &w,
            the_id(),
            &["ask", "PRJ-3001", "--again", "Orders holds it"],
        );
        assert_eq!(again.code, 0, "{}", again.err);
        let shown = card(&w);
        assert_eq!(
            shown["round"][0]["said"], "Accepted: A nullable one",
            "{shown}"
        );
        assert_eq!(
            shown["round"][1]["said"],
            "Your answer: In the orders table"
        );
        assert_eq!(shown["left"], 0, "{shown}");
        let more = mark(&server, json!([{"n": 1, "text": "In orders"}]));
        assert_eq!(more["ok"], true, "{more}");
        assert!(common::wait(|| typed()
            .matches("round of questions")
            .count()
            == 2));
        server.stop();
    }

    #[test]
    fn accept_all_keeps_a_written_answer_and_unask_clears_the_round() {
        let (w, _jira) = setup(&[ticket("PRJ-3001", "Add the void flag")]);
        let server = serve(&w, "round");
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-3001"}));
        assert_eq!(started["ok"], true, "{started}");
        w.launches("round", 1);
        let said = say(
            &w,
            the_id(),
            &[
                "ask",
                "PRJ-3001",
                "One?",
                "--recommended",
                "r1",
                "Two?",
                "--recommended",
                "r2",
            ],
        );
        assert_eq!(said.code, 0, "{}", said.err);
        mark(&server, json!([{"n": 0, "text": "mine"}]));
        let all = mark(
            &server,
            json!([{"n": 0, "accept": true}, {"n": 1, "accept": true}]),
        );
        assert_eq!(all["ok"], true, "{all}");
        let typed = || std::fs::read_to_string(w.log("round")).unwrap_or_default();
        assert!(common::wait(|| typed().contains("round of questions")));
        let told = typed();
        assert!(
            told.contains("Their answer: mine"),
            "a written answer stays: {told}"
        );
        assert!(
            told.contains("Accepted your recommended answer: r2"),
            "{told}"
        );

        // taken back: the round is gone and a press finds nothing
        round(&w, &[]);
        let gone = say(
            &w,
            the_id(),
            &["unask", "PRJ-3001", "answered", "elsewhere"],
        );
        assert_eq!(gone.code, 0, "{}", gone.err);
        assert_eq!(card(&w), json!(null));
        let late = mark(&server, json!([{"n": 0, "accept": true}]));
        assert_eq!(late["ok"], false, "{late}");

        // one plain question has no round
        assert_eq!(say(&w, the_id(), &["ask", "PRJ-3001", "Plain?"]).code, 0);
        let plain = card(&w);
        assert_eq!(plain["text"], "Plain?");
        assert_eq!(plain["round"], json!(null), "{plain}");
        server.stop();
    }

    #[test]
    fn a_flag_with_no_question_or_no_value_is_refused_with_the_usage_line() {
        let (w, _jira) = setup(&[ticket("PRJ-3001", "Add the void flag")]);
        for words in [
            vec!["ask", "PRJ-3001", "--recommended", "An answer"],
            vec!["ask", "PRJ-3001", "A question?", "--why"],
            vec!["ask", "PRJ-3001", "A question?", "--recommended"],
        ] {
            let refused = say(&w, the_id(), &words);
            assert_eq!(refused.code, 2, "{words:?}: {}", refused.out);
            assert!(
                refused.err.contains("usage: prw ask"),
                "{words:?}: {}",
                refused.err
            );
        }
    }

    #[test]
    fn a_refused_send_keeps_the_last_answer_unkept_so_the_next_press_sends_again() {
        // no session runs on the ticket: the round cannot be told
        let (w, _jira) = setup(&[ticket("PRJ-3001", "Add the void flag")]);
        let server = serve(&w, "round");
        round(&w, &[]);
        let first = mark(&server, json!([{"n": 0, "accept": true}]));
        assert_eq!(first["ok"], true, "the first answer is kept: {first}");

        let refused = mark(&server, json!([{"n": 1, "text": "In the orders table"}]));
        assert_eq!(refused["ok"], false, "{refused}");
        assert!(
            refused["message"].as_str().unwrap().contains("no session"),
            "{refused}"
        );
        let again = mark(&server, json!([{"n": 1, "text": "In the orders table"}]));
        assert_eq!(
            again["ok"], false,
            "the last answer was not kept: it sends again: {again}"
        );
        let typed = std::fs::read_to_string(w.log("round")).unwrap_or_default();
        assert!(!typed.contains("round of questions"), "{typed}");
        server.stop();
    }

    #[test]
    fn my_tickets_loads_the_part_that_draws_a_round() {
        let (w, _jira) = setup(&[ticket("PRJ-3001", "Add the void flag")]);
        let server = serve(&w, "roundpart");
        let later = server
            .api("GET", "/api/later?name=mytickets", &json!({}))
            .json();
        for (kind, name) in [("js", "answerround.js"), ("css", "answerround.css")] {
            assert!(
                later[kind]
                    .as_str()
                    .unwrap()
                    .contains(&format!("/* ui/answerround/{name} */")),
                "{name} is not among My tickets' parts"
            );
        }
        server.stop();
    }
}

mod tickets_start_button {
    //! The row's Start and Resume, end to end: `prw` run as a program in the sandbox with the fake Jira, the fake gh and the
    //! fake claude. A To Do or In Progress ticket of yours that nothing is on shows Start; one with a PR in any state, a
    //! step or a Done status shows none; a story with subtasks shows the one Start and its subtasks none; a stopped one
    //! shows Resume. An In Progress ticket with a branch
    //! on origin that names its key is refused at the press, and nothing moves.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{answer, open_prs_with};
    use common::jiraworld::issue;
    use common::ticketworld::{github, kept, post, row, say, serve, setup, stage, sub, ticket};
    use serde_json::{json, Value};

    fn progressing(key: &str) -> Value {
        issue(
            key,
            &format!("Working on orders {key}"),
            "Story",
            ("In Progress", "indeterminate"),
            Some("active"),
        )
    }

    fn start() -> Value {
        json!({"label": "Start", "act": "start", "primary": false})
    }

    #[test]
    fn a_ticket_nothing_is_on_shows_start_and_one_with_a_pr_or_a_step_shows_none() {
        let mut done = ticket("PRJ-6", "Finished orders work");
        done["fields"]["status"] = json!({"name": "Done", "statusCategory": {"key": "done"}});
        let (w, _jira) = setup(&[
            ticket("PRJ-1", "Add the void flag to orders"),
            progressing("PRJ-2"),
            ticket("PRJ-3", "Open PR orders"),
            ticket("PRJ-4", "Merged PR orders"),
            ticket("PRJ-5", "A story with subtasks orders"),
            sub("PRJ-51", ("To Do", "new"), "PRJ-5"),
            done,
        ]);
        github(&w, &[(3, "PRJ-3", "open"), (4, "PRJ-4", "merged")]);
        common::ticketworld::check(&w, "2026-11-02T09:01:00Z");

        assert_eq!(row(&w, "PRJ-1")["button"], start(), "To Do");
        assert_eq!(row(&w, "PRJ-2")["button"], start(), "In Progress");
        assert_eq!(row(&w, "PRJ-3")["button"], Value::Null, "an open PR");
        assert_eq!(row(&w, "PRJ-4")["button"], Value::Null, "a merged PR");
        assert_eq!(
            row(&w, "PRJ-5")["button"],
            start(),
            "a story with subtasks has the one Start (2026-11-10)"
        );
        assert_eq!(
            row(&w, "PRJ-51")["button"],
            Value::Null,
            "a subtask has no Start: its story starts it"
        );
        assert_eq!(row(&w, "PRJ-6")["button"], Value::Null, "Done");

        // started: no button while it runs; stopped: Resume
        let server = serve(&w, "button");
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-1"}));
        assert_eq!(started["ok"], true, "{started}");
        assert_eq!(row(&w, "PRJ-1")["button"], Value::Null, "it runs");
        let version = stage(&w, "PRJ-1")["version"].clone();
        let stopped = post(
            &server,
            "/api/tickets/stop",
            &json!({"key": "PRJ-1", "version": version}),
        );
        assert_eq!(stopped["ok"], true, "{stopped}");
        assert_eq!(
            row(&w, "PRJ-1")["button"],
            json!({"label": "Resume", "act": "start", "primary": false})
        );
        server.stop();
    }

    #[test]
    fn start_on_an_in_progress_ticket_with_a_branch_on_origin_that_names_it_is_refused_and_moves_nothing(
    ) {
        let (w, _jira) = setup(&[progressing("PRJ-7"), progressing("PRJ-8")]);
        let nodes = |names: &[&str]| {
            json!({"data": {"repository": {"refs": {"nodes": names.iter().map(|name| json!({"name": name})).collect::<Vec<_>>()}}}})
            .to_string()
        };
        open_prs_with(
            &w.s,
            &[] as &[(u32, Value)],
            vec![
                answer(
                    &["api", "graphql"],
                    &["key=PRJ-7"],
                    nodes(&["feature/prj-7-void"]),
                ),
                answer(&["api", "graphql"], &["key=PRJ-8"], nodes(&[])),
            ],
        );
        common::ticketworld::check(&w, "2026-11-02T09:01:00Z");
        let server = serve(&w, "origin");
        let refused = post(&server, "/api/tickets/start", &json!({"key": "PRJ-7"}));
        assert_eq!(refused["ok"], false, "{refused}");
        assert!(
            refused["message"]
                .as_str()
                .unwrap()
                .contains("feature/prj-7-void"),
            "{refused}"
        );
        assert_eq!(kept(&w, "PRJ-7"), Value::Null, "nothing moved");
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-8"}));
        assert_eq!(started["ok"], true, "{started}");
        assert_eq!(kept(&w, "PRJ-8")["state"], "read");
        server.stop();
    }

    #[test]
    fn a_claimed_ticket_shows_give_back_and_an_own_task_or_a_free_row_does_not() {
        let (w, _jira) = setup(&[
            ticket("PRJ-1", "Claimed orders"),
            ticket("PRJ-2", "Own task orders"),
            ticket("PRJ-3", "Free orders"),
        ]);
        let ctl = |args: &[&str]| w.run(&[("PR_WATCH_BY", "the board")], "", args);
        assert_eq!(ctl(&["claim-ticket", "PRJ-1"]).code, 0);
        let server = serve(&w, "giveback");
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2"}));
        assert_eq!(started["ok"], true, "{started}");
        let id = (session_id(Kind::Plan, "PRJ-2", "orders", ""), "giveback");
        assert_eq!(say(&w, id, &["step", "PRJ-2", "plan"]).code, 0);
        let owned = say(&w, id, &["yield", "PRJ-2", "by hand"]);
        assert_eq!(owned.code, 0, "{}{}", owned.out, owned.err);
        server.stop();
        common::ticketworld::check(&w, "2026-11-02T09:01:00Z");

        let give = row(&w, "PRJ-1")["button"].clone();
        assert_eq!(give["label"], "Give back");
        assert_eq!(give["act"], "unclaim");
        assert!(give["title"].as_str().is_some_and(|t| !t.is_empty()));
        assert_eq!(row(&w, "PRJ-2")["button"], Value::Null, "an own task");
        assert_eq!(row(&w, "PRJ-3")["button"], start(), "a free row");

        // the page shows the hover and sends the press
        let ui = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dashboard/ui");
        let list = std::fs::read_to_string(ui.join("mytickets/mytickets.js")).unwrap();
        assert!(list.contains("r.button.title"));
        let tab = std::fs::read_to_string(ui.join("tickettab/tickettab.js")).unwrap();
        assert!(tab.contains("\"unclaim\""));
    }
}

mod tickets_story_card {
    //! A story's card says each thing once (the maintainer's My tickets, 2026-11-07): a subtask keeps its own button and the
    //! story has none; the PR line counts a PR whose kept state is merged although its picture is stale. `prw` runs as a
    //! program with the fake Jira, gh and claude.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::jiraworld::issue;
    use common::server::Server;
    use common::ticketworld::{
        check, check_with, github, jira_of, post, row, say, serve, setup_with, sub, world,
    };
    use common::{wait, World};
    use serde_json::{json, Value};

    const STORY: &str = "PRJ-1";
    const SUB: &str = "PRJ-24";
    const TAG: &str = "storycard";
    fn the_id() -> &'static str {
        session_id(Kind::Plan, "PRJ-24", "", "")
    }

    /// A story with one subtask whose plan session ended twice with no Stop of yours: the subtask's row says "Its session
    /// ended" and offers Resume (a story's subtask whose session ended twice).
    fn ended_subtask() -> (World, Server) {
        let (w, _jira) = setup_with(
            &[
                issue(
                    STORY,
                    "The story",
                    "Story",
                    ("In Progress", "indeterminate"),
                    Some("active"),
                ),
                sub(SUB, ("In Progress", "indeterminate"), STORY),
            ],
            json!({"auto_plan": true}),
            None,
        );
        github(&w, &[]);
        let server = serve(&w, TAG);
        let started = post(&server, "/api/tickets/start", &json!({"key": SUB}));
        assert_eq!(started["ok"], true, "{started}");
        w.launches(TAG, 1);
        assert_eq!(say(&w, (the_id(), TAG), &["step", SUB, "plan"]).code, 0);
        // the end word twice (the hook started it again once): left ended
        for _ in 0..2 {
            w.s.prw(&["send", the_id(), "quit"]);
            assert!(wait(|| w
                .sessions()
                .iter()
                .all(|one| one["id"] != the_id())));
            let ended = w.event(TAG, the_id(), "end", "");
            assert_eq!(ended.code, 0, "{}{}", ended.out, ended.err);
            check_with(&w, "2026-11-02T09:01:00Z", TAG);
        }
        std::thread::sleep(std::time::Duration::from_millis(300));
        assert_eq!(w.state_of(the_id()), "ended");
        (w, server)
    }

    #[test]
    fn a_subtask_whose_session_ended_keeps_its_resume_and_the_story_has_no_button() {
        let (w, server) = ended_subtask();
        assert_eq!(
            row(&w, SUB)["button"],
            json!({"label": "Resume", "act": "start", "primary": false}),
            "the subtask's own button stays in its line"
        );
        assert_eq!(
            row(&w, STORY)["button"],
            Value::Null,
            "a story draws no Resume of its own"
        );
        server.stop();
    }

    /// The PRs of PRJ-2 and PRJ-3 open; then the kept state of a PR is moved to merged as PR Watch's own merge leaves it:
    /// the picture still says open (a stored row: picture merged false, state merged by check).
    #[test]
    fn a_pr_whose_kept_state_is_merged_counts_as_merged_in_the_storys_line() {
        let family = [
            issue(
                "PRJ-1",
                "The story",
                "Story",
                ("In Progress", "indeterminate"),
                Some("active"),
            ),
            sub("PRJ-2", ("Done", "done"), "PRJ-1"),
            sub("PRJ-3", ("In Progress", "indeterminate"), "PRJ-1"),
        ];
        let jira = jira_of(&family);
        let w = world(&jira);
        github(&w, &[(167, "PRJ-2", "open"), (168, "PRJ-3", "open")]);
        check(&w, "2026-11-02T09:01:00Z");
        let merge = |pr: &str| {
            let run = w.run(
                &[],
                "",
                &["state", "move", "pr", pr, "merged", "--by", "check"],
            );
            assert_eq!(run.code, 0, "{}", run.err);
        };
        merge("orders#167");
        let line = row(&w, "PRJ-1")["stage"]["text"]
            .as_str()
            .unwrap_or("")
            .to_string();
        assert!(line.starts_with("PRs open · 1 of 2 merged"), "{line}");
        merge("orders#168");
        let line = row(&w, "PRJ-1")["stage"]["text"]
            .as_str()
            .unwrap_or("")
            .to_string();
        assert_eq!(line, "2 PRs merged");
    }
}

mod tickets_story_start {
    //! Start on the story row (`ticketsubs.js`, `ticketcard.js`), end to end with the fake Jira: one press on a story of a
    //! future sprint starts its first subtask and lines up the next, and no sprint call is made. The subtask rows show
    //! their place in the order. Stop on the story ends the chain: no later subtask starts when the first PR opens.
    use crate::common;

    use common::gitworld;
    use common::jiraworld::issue;
    use common::ticketworld::{
        check, github, jira_with, kept, post, row, serve, sub, world_of, T0,
    };
    use common::World;
    use serde_json::{json, Value};

    const AGILE: [(&str, &str); 3] = [
        (
            "GET /rest/agile/1.0/sprint/42",
            r#"{"id": 42, "originBoardId": 7}"#,
        ),
        (
            "GET /rest/agile/1.0/board/7/sprint",
            r#"{"values": [{"id": 43, "state": "active"}]}"#,
        ),
        ("POST /rest/agile/1.0/sprint/43/issue", ""),
    ];

    /// The story PRJ-11 of a future sprint with the subtasks PRJ-12 and PRJ-13, read.
    fn world() -> (World, testkit::FakeJira) {
        let story = issue(
            "PRJ-11",
            "Add the void flag to orders",
            "Story",
            ("To Do", "new"),
            Some("future"),
        );
        let jira = jira_with(
            &[
                story,
                sub("PRJ-12", ("To Do", "new"), "PRJ-11"),
                sub("PRJ-13", ("To Do", "new"), "PRJ-11"),
            ],
            &AGILE,
        );
        let w = world_of(&jira, &[("acme/ops", "ops"), ("acme/orders", "orders")]);
        let _remote = gitworld::remote(&w.s);
        check(&w, T0);
        (w, jira)
    }

    fn start_the_story(server: &common::server::Server) {
        let started = post(server, "/api/tickets/start", &json!({"key": "PRJ-11"}));
        assert_eq!(started["ok"], true, "{started}");
    }

    #[test]
    fn start_on_a_future_sprint_story_moves_no_sprint_and_starts_its_first_subtask() {
        let (w, jira) = world();
        assert_eq!(row(&w, "PRJ-12")["turn"]["place"], "1st");
        assert_eq!(row(&w, "PRJ-13")["turn"]["place"], "2nd");
        let server = serve(&w, "story");
        start_the_story(&server);
        assert!(
            jira.writes()
                .iter()
                .all(|one| !one.path.starts_with("/rest/agile/1.0/sprint/")),
            "the sprint is left as it is: {:?}",
            jira.writes()
        );
        assert_eq!(kept(&w, "PRJ-12")["state"], "read");
        assert_eq!(kept(&w, "PRJ-13")["state"], "waits");
        assert_eq!(
            kept(&w, "PRJ-11"),
            Value::Null,
            "the story has no step of its own"
        );
        assert_eq!(row(&w, "PRJ-13")["turn"]["place"], "next");
        server.stop();
    }

    #[test]
    fn a_started_story_and_its_subtask_carry_the_work_bar_and_stop() {
        let (w, _jira) = world();
        let server = serve(&w, "work-bar");
        start_the_story(&server);
        let states = |line: &Value| -> Vec<String> {
            line["work"]["parts"]
                .as_array()
                .unwrap()
                .iter()
                .map(|part| part["state"].as_str().unwrap().to_string())
                .collect()
        };
        let first = row(&w, "PRJ-12");
        assert_eq!(first["work"]["key"], "PRJ-12");
        assert_eq!(states(&first), ["run", "", "", "", ""], "it reads");
        assert_eq!(first["stop"], true);
        assert_eq!(first["stopAsk"]["title"], "Stop the session on PRJ-12?");
        let story = row(&w, "PRJ-11");
        assert_eq!(story["work"]["key"], "PRJ-12", "the subtask worked");
        assert_eq!(story["stop"], true);
        assert_eq!(
            story["stopAsk"]["title"], "Stop the work on PRJ-11?",
            "a story has no session: Stop drops its waiting subtasks too"
        );
        let waiting = row(&w, "PRJ-13");
        assert_eq!(
            states(&waiting),
            ["", "", "", "", ""],
            "it waits for PRJ-12"
        );
        assert_eq!(
            waiting["stop"],
            Value::Null,
            "a waiting subtask has no Stop"
        );
        server.stop();
    }

    #[test]
    fn stop_on_the_story_ends_the_chain() {
        let (w, _jira) = world();
        let server = serve(&w, "chain");
        start_the_story(&server);
        let stopped = post(&server, "/api/tickets/stop", &json!({"key": "PRJ-11"}));
        assert_eq!(stopped["ok"], true, "{stopped}");
        assert_eq!(kept(&w, "PRJ-12")["state"], "stopped");
        assert_eq!(kept(&w, "PRJ-13"), Value::Null);
        github(&w, &[(7, "PRJ-12", "open")]);
        check(&w, "2026-11-02T09:05:00Z");
        assert_eq!(
            kept(&w, "PRJ-13"),
            Value::Null,
            "the next subtask does not start from a stopped story"
        );
        server.stop();
    }

    #[test]
    fn a_story_under_an_epic_of_yours_keeps_its_own_start() {
        let epic = issue(
            "PRJ-20",
            "The epic",
            "Epic",
            ("In Progress", "indeterminate"),
            Some("active"),
        );
        let mut story = issue(
            "PRJ-21",
            "A story under it",
            "Story",
            ("To Do", "new"),
            Some("active"),
        );
        story["fields"]["parent"] = json!({"key": "PRJ-20", "fields": {"summary": "The epic"}});
        let jira = jira_with(&[epic, story], &[]);
        let w = world_of(&jira, &[("acme/ops", "ops"), ("acme/orders", "orders")]);
        let _remote = gitworld::remote(&w.s);
        check(&w, T0);
        assert_eq!(
            row(&w, "PRJ-21")["button"],
            json!({"label": "Start", "act": "start", "primary": false})
        );
    }

    #[test]
    fn a_stopped_first_subtask_has_its_resume_and_the_story_no_start() {
        let (w, _jira) = world();
        let server = serve(&w, "resume");
        start_the_story(&server);
        let stopped = post(&server, "/api/tickets/stop", &json!({"key": "PRJ-11"}));
        assert_eq!(stopped["ok"], true, "{stopped}");
        assert_eq!(
            row(&w, "PRJ-12")["button"]["label"],
            "Resume",
            "the stopped subtask keeps its own"
        );
        assert_eq!(row(&w, "PRJ-11")["button"], Value::Null);
        assert_eq!(row(&w, "PRJ-11")["stop"], Value::Null, "nothing runs");
        server.stop();
    }
}

mod tickets_testing {
    //! A ticket in testing stays yours, end to end with the fake Jira: with Settings › Tickets' Testing statuses named,
    //! the search also asks for tickets you had that sit in a testing status now (by its words, "test" or "QA", or Settings'
    //! names that Jira has a status of), and such a ticket a tester has is still on your tab, not grey as theirs.
    use crate::common;

    use common::ticketworld::{check, jira_with, row, ticket, world_of};
    use serde_json::{json, Value};

    const STATUSES: &str = r#"[{"name": "To Do"}, {"name": "In Testing"}, {"name": "Verify"}, {"name": "Ready for QA"},
    {"name": "Closed"}]"#;

    fn tester_has(key: &str, status: &str) -> Value {
        let mut one = ticket(key, "Add the void flag to orders");
        one["fields"]["status"] =
            json!({"name": status, "statusCategory": {"key": "indeterminate"}});
        one["fields"]["assignee"] = json!({"accountId": "tess-id", "displayName": "Tess"});
        one
    }

    fn queries(jira: &testkit::FakeJira) -> Vec<String> {
        jira.seen()
            .iter()
            .filter(|one| one.path == "/rest/api/3/search/jql")
            .map(|one| {
                serde_json::from_str::<Value>(&one.body).unwrap()["jql"]
                    .as_str()
                    .unwrap_or("")
                    .to_string()
            })
            .collect()
    }

    #[test]
    fn a_ticket_in_a_testing_status_stays_yours_with_a_tester_and_the_search_asks_for_it() {
        let jira = jira_with(
            &[
                tester_has("PRJ-1", "Verify"),
                tester_has("PRJ-2", "In Review"),
            ],
            &[("GET /rest/api/3/status", STATUSES)],
        );
        let w = world_of(&jira, &[("acme/orders", "orders")]);
        w.s.config(
            &json!({"jira_site": jira.url, "me": "me", "check_interval": 0,
            "repos": [{"repo": "acme/orders", "name": "orders"}],
            "tickets": {"testing_statuses": "Verify, Nowhere"}})
            .to_string(),
        );
        check(&w, common::ticketworld::T0);

        let asked = queries(&jira).join("\n");
        assert!(
        asked.contains(
            "assignee = currentUser() OR (assignee was currentUser() AND status in (\"In Testing\", \"Verify\", \"Ready for QA\")) ORDER BY Rank ASC"
        ),
        "words and Settings' names, a name Jira has no status of left out: {asked}"
    );
        assert_ne!(
            row(&w, "PRJ-1")["now"]["kind"],
            "theirs",
            "in testing: still yours"
        );
        assert_eq!(
            row(&w, "PRJ-2")["now"]["kind"],
            "theirs",
            "a tester has it, not in testing"
        );
    }

    #[test]
    fn without_a_testing_status_the_search_is_plain() {
        let jira = jira_with(&[ticket("PRJ-3", "Add the void flag to orders")], &[]);
        let w = world_of(&jira, &[("acme/orders", "orders")]);
        check(&w, common::ticketworld::T0);
        assert_eq!(
            queries(&jira)[0],
            "assignee = currentUser() ORDER BY Rank ASC"
        );
    }
}

mod tickets_unsent {
    //! Your answer to a ticket's question that did not reach its session stays in the card's box, and the question stays
    //! open; the next Send tells the session. The send is an irreversible act: its own test.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ticketworld::{post, row, say, serve, setup, stage, ticket};
    use serde_json::{json, Value};

    fn the_id() -> (&'static str, &'static str) {
        (session_id(Kind::Plan, "PRJ-3002", "", ""), "unsent")
    }

    fn question(w: &common::World) -> Value {
        row(w, "PRJ-3002")["card"]["questions"][0].clone()
    }

    fn answer(server: &common::server::Server, w: &common::World, text: &str) -> Value {
        post(
            server,
            "/api/tickets/answer",
            &json!({"key": "PRJ-3002", "text": text, "version": stage(w, "PRJ-3002")["version"]}),
        )
    }

    #[test]
    fn an_answer_the_session_did_not_get_stays_in_the_box_and_the_question_stays_open() {
        let (w, _jira) = setup(&[ticket("PRJ-3002", "Add the void flag")]);
        let server = serve(&w, "unsent");
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-3002"}));
        assert_eq!(started["ok"], true, "{started}");
        w.launches("unsent", 1);
        assert_eq!(
            say(&w, the_id(), &["ask", "PRJ-3002", "Which flag?"]).code,
            0
        );
        assert_eq!(question(&w)["unsent"], Value::Null);

        // its window is gone: the answer cannot be told
        let pid = w.session(the_id().0).unwrap()["pid"].as_u64().unwrap();
        let killed = std::process::Command::new("kill")
            .args(["-9", &pid.to_string()])
            .status()
            .unwrap();
        assert!(killed.success());
        let refused = answer(&server, &w, "the nullable one");
        assert_eq!(refused["ok"], false, "{refused}");
        assert!(
            refused["message"]
                .as_str()
                .unwrap()
                .contains("did not get your answer"),
            "{refused}"
        );
        let shown = question(&w);
        assert_eq!(
            shown["text"], "Which flag?",
            "the question stays open: {shown}"
        );
        assert_eq!(shown["unsent"], "the nullable one", "{shown}");
        server.stop();
    }
}

mod tickets_waiting {
    //! What a ticket's row says while it waits for PR Watch, end to end with the fake Jira, gh and claude: "Queued · 1st"
    //! and on, in the order Plan by itself takes the tickets, while its switch is on; "Builds by itself · waiting since
    //! HH:MM" on a ready plan while Build by itself is on. With the switches off the rows say neither.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ticketworld::{
        check_with, post, row, save_tickets, say, serve, setup_with, stage, ticket,
    };
    use serde_json::{json, Value};

    const IN: &str = "2026-11-02T09:01:00Z";
    const NIGHT: &str = "2026-11-02T22:30:00Z";

    fn hours() -> Option<Value> {
        Some(json!({"on": true, "from": "08:00", "to": "19:00"}))
    }

    fn blocked(key: &str, by: &str) -> Value {
        let mut one = ticket(key, "Add the export to orders");
        one["fields"]["issuelinks"] = json!([{"type": {"inward": "is blocked by", "outward": "blocks"},
        "inwardIssue": {"key": by, "fields": {"status": {"statusCategory": {"key": "indeterminate"}}}}}]);
        one
    }

    #[test]
    fn a_ticket_plan_by_itself_starts_next_says_queued_with_its_place() {
        let tickets = [
            ticket("PRJ-10", "Add the void flag to orders"),
            ticket("PRJ-11", "Add the audit line to orders"),
            blocked("PRJ-12", "PRJ-9"),
            ticket("PRJ-13", "Add the totals to orders"),
        ];
        let (w, jira) = setup_with(&tickets, json!({"auto_plan": false}), hours());

        // Plan by itself off: no row is queued
        check_with(&w, IN, "queue");
        assert_eq!(row(&w, "PRJ-11")["now"], Value::Null);

        // on, one session at a time: the first starts, the others stand in line; the blocked one is not in it
        save_tickets(&w, &jira, json!({"auto_plan": true, "at_once": 1}), hours());
        check_with(&w, IN, "queue");
        assert_eq!(row(&w, "PRJ-10")["stage"]["state"], "read", "it started");
        let said = |key: &str| row(&w, key)["now"]["text"].clone();
        assert_eq!(said("PRJ-11"), "Queued · 1st");
        assert_eq!(said("PRJ-13"), "Queued · 2nd");
        assert_eq!(
            row(&w, "PRJ-12")["now"],
            Value::Null,
            "an open link blocks it"
        );
        assert_eq!(row(&w, "PRJ-11")["now"]["kind"], "queued");
        assert!(row(&w, "PRJ-11")["now"]["title"]
            .as_str()
            .unwrap()
            .contains("Sessions at once: 1"));
    }

    #[test]
    fn a_ready_plan_says_it_builds_by_itself_since_when_and_with_the_switch_off_it_waits_for_you() {
        let (w, jira) = setup_with(
            &[ticket("PRJ-10", "Add the void flag to orders")],
            json!({"auto_build": true}),
            hours(),
        );
        let server = serve(&w, "waiting");
        assert_eq!(
            post(&server, "/api/tickets/start", &json!({"key": "PRJ-10"}))["ok"],
            true
        );
        let id = (session_id(Kind::Plan, "PRJ-10", "orders", ""), "waiting");
        for word in ["plan", "planned"] {
            assert_eq!(say(&w, id, &["step", "PRJ-10", word]).code, 0);
        }
        check_with(&w, NIGHT, "waiting"); // outside the hours: the plan waits
        let text = stage(&w, "PRJ-10")["text"].as_str().unwrap().to_string();
        let since = text
            .strip_prefix("Builds by itself · waiting since ")
            .unwrap_or_else(|| panic!("{text}"));
        assert!(
            since.len() == 5
                && since.as_bytes()[2] == b':'
                && since.replace(':', "").parse::<u32>().is_ok(),
            "HH:MM: {text}"
        );

        save_tickets(&w, &jira, json!({"auto_build": false}), hours());
        assert_eq!(stage(&w, "PRJ-10")["text"], "Plan ready · yours");
        server.stop();
    }
}

mod tickets_work {
    //! Ticket work, end to end: `prw` run as a program in the sandbox with the fake Jira, the fake claude and a real git
    //! remote. Start picks the repo and makes a checkout of its own, the plan session speaks with `prw step | ask | unask |
    //! question | decided | repo`, Build it goes on in the same conversation, Stop ends it and Resume brings it back with
    //! the same id, and a reply to "Move to <repo>?" moves only on a yes or a repo's name.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::gitworld;
    use common::jiraworld::issue;
    use common::ticketworld::{
        check, github, jira_of, kept, post, prompt, say, serve, setup, setup_with,
        setup_with_remote, stage, sub, ticket, world,
    };
    use common::{flag, tag_env, wait};
    use serde_json::{json, Value};

    fn build_id() -> &'static str {
        session_id(Kind::Build, "PRJ-2121", "orders", "")
    }

    #[test]
    fn start_picks_the_repo_the_title_names_and_the_session_goes_from_plan_to_build_and_back_from_a_stop(
    ) {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let rules = w.s.state().join("instructions");
        std::fs::create_dir_all(&rules).unwrap();
        std::fs::write(
            rules.join("list.json"),
            r#"{"items": [{"id": 1, "where": "", "kind": "text", "value": "assertj"},
            {"id": 2, "where": "ops", "kind": "text", "value": "ops-only"}]}"#,
        )
        .unwrap();
        std::fs::write(rules.join("assertj.md"), "Use AssertJ\n").unwrap();
        std::fs::write(rules.join("ops-only.md"), "Ops only\n").unwrap();
        let server = serve(&w, "work");

        // your instructions are listed as they are
        let listed = server
            .get(&format!("/api/tickets/instructions?t={}", server.token))
            .json();
        assert_eq!(listed["items"][0]["text"], "Use AssertJ\n");
        assert_eq!(listed["repos"], json!(["ops", "orders"]));

        // Start: orders, not ops; a checkout of its own; the plan session hears the ticket and your rules for that repo
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}));
        assert_eq!(started["ok"], true, "{started}");
        let id = (session_id(Kind::Plan, "PRJ-2121", "orders", ""), "work");
        assert_eq!(kept(&w, "PRJ-2121")["state"], "read");
        let session = w.session(id.0).expect("the plan session");
        let folder = session["folder"].as_str().unwrap().to_string();
        assert!(folder.contains("orders-PRJ-2121"), "{folder}");
        assert!(
            std::path::Path::new(&folder).join("a.txt").is_file(),
            "a checkout of main"
        );
        let first = prompt(&w, "work", 0);
        assert!(
            first.contains("Ticket PRJ-2121: Add the void flag to orders"),
            "{first}"
        );
        assert!(first.contains("Repo: orders"), "{first}");
        let page = w.s.state().join("tickets/PRJ-2121/instructions.md");
        assert!(
            first.contains(&page.display().to_string()),
            "the prompt names the page: {first}"
        );
        let rules = std::fs::read_to_string(&page).unwrap();
        assert!(rules.contains("Use AssertJ"), "{rules}");
        assert!(!rules.contains("Ops only"), "{rules}");
        let claude = session["claude"].clone();
        w.plant_log(claude.as_str().unwrap(), &[]);

        // a second Start is refused
        let again = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}));
        assert_eq!(again["ok"], false);
        assert!(
            again["message"].as_str().unwrap().contains("already"),
            "{again}"
        );

        // the session's words show on its row
        assert_eq!(say(&w, id, &["step", "PRJ-2121", "plan"]).code, 0);
        assert_eq!(stage(&w, "PRJ-2121")["text"], "Planning · working");
        let wrong = say(&w, id, &["step", "PRJ-2121", "build"]);
        assert_eq!(wrong.code, 2, "{}", wrong.out);
        assert_eq!(kept(&w, "PRJ-2121")["state"], "plan", "nothing moved");
        assert_eq!(say(&w, id, &["step", "PRJ-2121", "nonsense"]).code, 2);
        assert_eq!(
            say(&w, id, &["ask", "PRJ-2121", "Which flag name?"]).code,
            0
        );
        assert_eq!(stage(&w, "PRJ-2121")["asks"], "Which flag name?");
        assert_eq!(
            say(&w, id, &["ask", "PRJ-2121", "again?"]).code,
            2,
            "one question at a time"
        );
        assert_eq!(
            say(
                &w,
                id,
                &["unask", "PRJ-2121", "answered", "in", "the", "chat"]
            )
            .code,
            0
        );
        assert_eq!(stage(&w, "PRJ-2121")["asks"], Value::Null);
        assert_eq!(
            say(&w, id, &["unask", "PRJ-2121", "nothing"]).code,
            2,
            "no question is open"
        );
        let parts = w.s.home().join("q.json");
        std::fs::write(&parts, r#"{"parts": ["Is the flag nullable?"]}"#).unwrap();
        let asked = say(
            &w,
            id,
            &[
                "question",
                "PRJ-2121",
                "--for",
                "ann",
                "--blocks",
                "none",
                "--file",
                parts.to_str().unwrap(),
            ],
        );
        assert_eq!(asked.code, 0, "{}", asked.err);
        assert!(asked.out.contains("question q1 for ann"), "{}", asked.out);
        assert!(
            say(&w, id, &["decided", "PRJ-2121", "q1", "ann", "said", "no"])
                .out
                .contains("kept what you read of q1")
        );
        assert_eq!(say(&w, id, &["decided", "PRJ-2121", "q9", "x"]).code, 2);

        // Build it with an old version is refused; with the right one the same conversation builds
        assert_eq!(say(&w, id, &["step", "PRJ-2121", "planned"]).code, 0);
        let version = stage(&w, "PRJ-2121")["version"].clone();
        let old = post(
            &server,
            "/api/tickets/build",
            &json!({"key": "PRJ-2121", "version": "0"}),
        );
        assert_eq!(old["message"], "This ticket changed: reload");
        let built = post(
            &server,
            "/api/tickets/build",
            &json!({"key": "PRJ-2121", "version": version}),
        );
        assert_eq!(built["ok"], true, "{built}");
        assert_eq!(kept(&w, "PRJ-2121")["state"], "build");
        let sheet = w.sheet();
        let mine: Vec<&Value> = sheet
            .iter()
            .filter(|one| one["key"] == "PRJ-2121")
            .collect();
        assert_eq!(
            mine.len(),
            2,
            "the plan's record stays, the build has its own"
        );
        let plan = mine.iter().find(|one| one["id"] == id.0).unwrap();
        assert_eq!(plan["kind"], "plan");
        assert_eq!(plan["state"], "ended");
        let build = mine.iter().find(|one| one["id"] == build_id()).unwrap();
        assert_eq!(build["kind"], "build");
        assert_eq!(build["claude"], claude);
        assert!(wait(|| w.state_of(build_id()) == "working"));
        let second = w.launches("work", 2).remove(1);
        let args = second["args"].as_array().unwrap();
        assert_eq!(flag(args, "--resume"), claude.as_str().unwrap());
        assert_eq!(flag(args, "--name"), build_id());
        assert!(args.last().unwrap().as_str().unwrap().contains("Build it"));

        // Stop ends the session; Resume brings it back with the same id and memory
        let version = stage(&w, "PRJ-2121")["version"].clone();
        let stopped = post(
            &server,
            "/api/tickets/stop",
            &json!({"key": "PRJ-2121", "version": version}),
        );
        assert_eq!(stopped["ok"], true, "{stopped}");
        assert_eq!(kept(&w, "PRJ-2121")["state"], "stopped");
        assert!(wait(|| w.state_of(build_id()) == "ended"));
        let version = stage(&w, "PRJ-2121")["version"].clone();
        let resumed = post(
            &server,
            "/api/tickets/resume",
            &json!({"key": "PRJ-2121", "version": version}),
        );
        assert_eq!(resumed["ok"], true, "{resumed}");
        assert_eq!(kept(&w, "PRJ-2121")["state"], "read");
        assert!(wait(|| w.state_of(build_id()) == "working"));
        let third = w.launches("work", 3).remove(2);
        assert_eq!(
            flag(third["args"].as_array().unwrap(), "--resume"),
            claude.as_str().unwrap()
        );
        server.stop();
    }

    #[test]
    fn a_reply_that_is_a_question_to_move_to_orders_moves_nothing_and_a_yes_moves_it() {
        let (w, _jira) = setup(&[ticket("PRJ-7", "Fix the thing")]);
        let server = serve(&w, "move");
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-7"}));
        assert_eq!(started["ok"], true, "{started}");
        let id = (session_id(Kind::Plan, "PRJ-7", "", ""), "move");
        assert_eq!(
            stage(&w, "PRJ-7")["repo"],
            "",
            "no repo named: the session picks"
        );
        assert!(prompt(&w, "move", 0).contains("No repo is picked yet"));

        let version = || stage(&w, "PRJ-7")["version"].clone();
        assert_eq!(say(&w, id, &["ask", "PRJ-7", "Move to orders?"]).code, 0);
        let why = post(
            &server,
            "/api/tickets/answer",
            &json!({"key": "PRJ-7", "text": "why orders?", "version": version()}),
        );
        assert_eq!(why["ok"], true, "{why}");
        assert_eq!(stage(&w, "PRJ-7")["repo"], "", "a question moves nothing");
        assert_eq!(
            stage(&w, "PRJ-7")["asks"],
            Value::Null,
            "it is answered, and the session asks again"
        );
        let log = std::fs::read_to_string(w.log("move")).unwrap_or_default();
        assert!(
            wait(|| std::fs::read_to_string(w.log("move"))
                .is_ok_and(|text| text.contains("Your user asks") && text.contains("--again"))),
            "{log}"
        );

        let again = say(
            &w,
            id,
            &["ask", "PRJ-7", "--again", "Orders holds the void flag"],
        );
        assert_eq!(again.code, 0, "{}", again.err);
        assert_eq!(stage(&w, "PRJ-7")["asks"], "Move to orders?");
        let yes = post(
            &server,
            "/api/tickets/answer",
            &json!({"key": "PRJ-7", "text": "yes", "version": version()}),
        );
        assert_eq!(
            yes["message"], "Moved to orders: its session starts there.",
            "{yes}"
        );
        assert_eq!(stage(&w, "PRJ-7")["repo"], "orders");
        let moved = session_id(Kind::Plan, "PRJ-7", "orders", "");
        assert!(w.session(moved).unwrap()["folder"]
            .as_str()
            .unwrap()
            .contains("orders-PRJ-7"));
        w.launches("move", 2); // the session starts again there
        server.stop();
    }

    #[test]
    fn the_session_moves_its_own_work_with_prw_repo_only_to_a_watched_other_repo() {
        let (w, _jira) = setup(&[ticket("PRJ-8", "Fix the thing")]);
        let server = serve(&w, "repo");
        let said = post(&server, "/api/tickets/start", &json!({"key": "PRJ-8"}));
        assert_eq!(said["ok"], true, "{said}");
        w.launches("repo", 1);
        let id = (session_id(Kind::Plan, "PRJ-8", "", ""), "repo");
        let nowhere = say(&w, id, &["repo", "PRJ-8", "nowhere"]);
        assert_eq!(nowhere.code, 2);
        assert!(
            nowhere.err.contains("not one of your repos"),
            "{}",
            nowhere.err
        );
        let moved = say(&w, id, &["repo", "PRJ-8", "orders"]);
        assert_eq!(moved.code, 0, "{}", moved.err);
        assert_eq!(
            moved.out.trim(),
            "Moved to orders: its session starts there."
        );
        // a helper outlives the session: it closes the host and starts the conversation again in the new folder
        w.launches("repo", 2);
        assert_eq!(stage(&w, "PRJ-8")["repo"], "orders");
        assert!(say(&w, id, &["repo", "PRJ-8", "orders"])
            .err
            .contains("already"));
        server.stop();
    }

    #[test]
    fn a_repo_move_renames_the_session_and_everything_that_keys_on_its_name() {
        let (w, _jira) = setup(&[ticket("PRJ-8", "Fix the thing")]);
        let server = serve(&w, "rename");
        let said = post(&server, "/api/tickets/start", &json!({"key": "PRJ-8"}));
        assert_eq!(said["ok"], true, "{said}");
        w.launches("rename", 1);
        let old = (session_id(Kind::Plan, "PRJ-8", "", ""), "rename");
        let new = (session_id(Kind::Plan, "PRJ-8", "orders", ""), "rename");
        assert_eq!(say(&w, old, &["step", "PRJ-8", "plan"]).code, 0);
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        let by = |sql: &str, who: &str| -> i64 {
            db.query_row(sql, [format!("session:{who}")], |row| row.get(0))
                .unwrap()
        };
        let (held, moved) = (
            "SELECT COUNT(*) FROM states WHERE \"by\" = ?1",
            "SELECT COUNT(*) FROM moves WHERE \"by\" = ?1",
        );
        let rows: Vec<String> = db
            .prepare("SELECT tbl || ' ' || key || ' ' || \"by\" || ' ' || state FROM states")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!((by(held, old.0), by(moved, old.0)), (1, 1), "{rows:?}");

        // refused moves rename nothing
        assert_eq!(say(&w, old, &["repo", "PRJ-8", "nowhere"]).code, 2);
        assert!(w.session(old.0).is_some(), "a repo not watched");

        let run = say(&w, old, &["repo", "PRJ-8", "orders"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let again = w.launches("rename", 2).remove(1);
        assert_eq!(
            again["env"]["PR_WATCH_BACKGROUND"], new.0,
            "the restart runs under the new name"
        );
        assert!(
            w.session(new.0).is_some(),
            "the session is named for the new repo"
        );
        let host: String = db
            .query_row("SELECT host FROM sessions WHERE id = ?1", [new.0], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(host, new.0);
        assert!(w.session(old.0).is_none(), "no record keeps the old id");
        assert_eq!(
            (by(held, old.0), by(moved, old.0)),
            (0, 0),
            "nothing keeps the old name"
        );
        assert_eq!(
            (by(held, new.0), by(moved, new.0)),
            (1, 1),
            "the step counts as the new one's"
        );

        let now = say(&w, new, &["now", "PRJ-8", "Plan written"]);
        assert_eq!(now.code, 0, "{}", now.err);
        assert!(
            now.out.contains(new.0) && !now.out.contains(old.0),
            "{}",
            now.out
        );
        let step = say(&w, new, &["step", "PRJ-8", "plan"]);
        assert_eq!(step.code, 0, "{}", step.err);
        server.stop();
    }

    #[test]
    fn the_prs_of_a_ticket_pr_watch_started_get_auto_fix_and_auto_push_but_other_tickets_do_not() {
        let (w, _jira) = setup_with(
            &[
                ticket("PRJ-2121", "Add the void flag to orders"),
                ticket("PRJ-9", "Another orders thing"),
            ],
            json!({"auto_full": true}),
            None,
        );
        let server = serve(&w, "switch");
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}));
        assert_eq!(started["ok"], true, "{started}");
        github(&w, &[(167, "PRJ-2121", "open"), (168, "PRJ-9", "open")]);
        check(&w, "2026-11-02T09:01:00Z");
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        let on = |pr: &str, name: &str| -> Option<i64> {
            db.query_row(
                "SELECT value FROM switches WHERE key = ?1 AND name = ?2",
                [pr, name],
                |row| row.get(0),
            )
            .ok()
        };
        assert_eq!(on("orders#167", "auto_fix"), Some(1));
        assert_eq!(on("orders#167", "auto_push"), Some(1));
        assert_eq!(
            on("orders#168", "auto_fix"),
            None,
            "a ticket you started yourself"
        );
        server.stop();
    }

    const LATER: &str = "2026-11-02T09:05:00Z";

    #[test]
    fn a_claim_stops_the_ticket_and_its_session_is_refused_with_exit_3_until_you_let_go() {
        let (w, _jira) = setup(&[
            ticket("PRJ-2121", "Add the void flag to orders"),
            ticket("PRJ-8", "Fix orders"),
        ]);
        let server = serve(&w, "claim");
        let (args, log) = (w.log("claim-args"), w.log("claim"));
        let [a, b, c] = tag_env(&args, &log);
        let ctl = |word: &str, key: &str| {
            w.run(&[("PR_WATCH_BY", "the board"), a, b, c], "", &[word, key])
        };

        // a claim before any start: Start keeps off it; the first claim stays
        let claimed = ctl("claim-ticket", "PRJ-8");
        assert_eq!(claimed.code, 0, "{}", claimed.err);
        assert!(claimed.out.contains("PRJ-8: claimed."), "{}", claimed.out);
        assert!(ctl("claim-ticket", "PRJ-8")
            .out
            .contains("claimed already, by the board"));
        let refused = post(&server, "/api/tickets/start", &json!({"key": "PRJ-8"}));
        assert_eq!(refused["ok"], false);
        assert!(refused["message"].as_str().unwrap().contains("claimed"));
        assert!(ctl("unclaim-ticket", "PRJ-8").out.contains("let go"));
        assert!(ctl("unclaim-ticket", "PRJ-8")
            .out
            .contains("nobody claimed it"));
        assert_eq!(ctl("claim-ticket", "nonsense").code, 2, "no Jira key");

        // a claim on a ticket at work: Not yours, its session ends, its words are refused with exit 3
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}));
        assert_eq!(started["ok"], true, "{started}");
        let id = (session_id(Kind::Plan, "PRJ-2121", "orders", ""), "claim");
        let claude = w.session(id.0).unwrap()["claude"].clone();
        w.plant_log(claude.as_str().unwrap(), &[]);
        w.launches("claim", 1);
        assert_eq!(say(&w, id, &["step", "PRJ-2121", "plan"]).code, 0);
        assert_eq!(ctl("claim-ticket", "PRJ-2121").code, 0);
        assert_eq!(kept(&w, "PRJ-2121")["state"], "not_yours");
        assert!(wait(|| w.state_of(id.0) == "ended"));
        assert_eq!(stage(&w, "PRJ-2121")["text"], "Claimed by the board");
        for words in [["step", "PRJ-2121", "build"], ["ask", "PRJ-2121", "Which?"]] {
            let run = say(&w, id, &words);
            assert_eq!(run.code, 3, "{words:?}: {}", run.err);
            assert!(run.err.contains("claimed"), "{}", run.err);
        }
        check(&w, LATER);
        assert_eq!(
            kept(&w, "PRJ-2121")["state"],
            "not_yours",
            "it is yours in Jira, but you are on it"
        );

        // let go: the plan, and the same conversation goes on
        assert!(ctl("unclaim-ticket", "PRJ-2121").out.contains("let go"));
        assert_eq!(kept(&w, "PRJ-2121")["state"], "plan");
        assert!(wait(|| w.state_of(id.0) == "working"));
        let again = w.launches("claim", 2).remove(1);
        assert_eq!(
            flag(again["args"].as_array().unwrap(), "--resume"),
            claude.as_str().unwrap()
        );
        server.stop();
    }

    #[test]
    fn letting_go_of_a_ticket_whose_session_wrote_no_conversation_starts_its_plan_fresh() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve(&w, "claim");
        let (args, log) = (w.log("claim-args"), w.log("claim"));
        let [a, b, c] = tag_env(&args, &log);
        let ctl = |word: &str| {
            w.run(
                &[("PR_WATCH_BY", "the board"), a, b, c],
                "",
                &[word, "PRJ-2121"],
            )
        };
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}));
        assert_eq!(started["ok"], true, "{started}");
        let id = (session_id(Kind::Plan, "PRJ-2121", "orders", ""), "claim");
        let claude = w.session(id.0).unwrap()["claude"]
            .as_str()
            .unwrap()
            .to_string();
        w.launches("claim", 1);
        assert_eq!(say(&w, id, &["step", "PRJ-2121", "plan"]).code, 0);
        assert_eq!(ctl("claim-ticket").code, 0);
        assert!(wait(|| w.state_of(id.0) == "ended"));
        assert!(ctl("unclaim-ticket").out.contains("let go"));
        assert_eq!(kept(&w, "PRJ-2121")["state"], "plan");
        assert!(wait(|| w.state_of(id.0) == "working"));
        let again = w.launches("claim", 2).remove(1);
        let args = again["args"].as_array().unwrap();
        assert!(!args.iter().any(|arg| arg == "--resume"), "{args:?}");
        assert_eq!(flag(args, "--session-id"), claude);
        assert!(
            args.last()
                .unwrap()
                .as_str()
                .unwrap()
                .contains("is already at Planning"),
            "the brief: {args:?}"
        );
        server.stop();
    }

    #[test]
    fn a_subtask_that_goes_to_plan_when_its_sibling_ends_starts_its_plan_session_once() {
        let story = issue(
            "PRJ-1",
            "The story",
            "Story",
            ("In Progress", "indeterminate"),
            Some("active"),
        );
        let mine = [
            story,
            sub("PRJ-2", ("Done", "done"), "PRJ-1"),
            sub("PRJ-3", ("To Do", "new"), "PRJ-1"),
        ];
        let jira = jira_of(&mine);
        let w = world(&jira);
        let _remote = gitworld::remote(&w.s);
        github(&w, &[(167, "PRJ-2", "merged")]);
        let wait_for = w.run(
            &[],
            "",
            &[
                "state",
                "move",
                "step",
                "PRJ-3",
                "wait",
                "--by",
                "session:t",
            ],
        );
        assert_eq!(wait_for.code, 0, "{}", wait_for.err);

        check(&w, LATER);
        assert_eq!(kept(&w, "PRJ-3")["state"], "plan");
        assert!(wait(|| w.state_of(session_id(
            Kind::Plan,
            "PRJ-3",
            "orders",
            ""
        )) == "working"));
        let session = w
            .session(session_id(Kind::Plan, "PRJ-3", "orders", ""))
            .unwrap();
        assert!(session["folder"].as_str().unwrap().contains("orders-PRJ-3"));
        check(&w, "2026-11-02T09:06:00Z");
        let of_it = |w: &common::World| {
            w.sheet()
                .into_iter()
                .filter(|one| one["key"] == "PRJ-3")
                .count()
        };
        assert_eq!(of_it(&w), 1, "once");
    }

    /// The program of session `id` quits twice (a program that ends with no done is started again once): it is over.
    fn quit(w: &common::World, id: (&str, &str)) {
        for _ in 0..2 {
            w.s.prw(&["send", id.0, "quit"]);
            assert!(wait(|| w.sessions().iter().all(|one| one["id"] != id.0)));
            assert_eq!(w.event(id.1, id.0, "end", "").code, 0);
        }
        assert_eq!(w.state_of(id.0), "ended");
    }

    /// PRJ-2121 started in orders and walked to a PR that is open: (its session's id, its checkout), the session ended.
    fn to_pr(
        w: &common::World,
        server: &common::server::Server,
    ) -> ((&'static str, &'static str), std::path::PathBuf) {
        let started = post(server, "/api/tickets/start", &json!({"key": "PRJ-2121"}));
        assert_eq!(started["ok"], true, "{started}");
        let id = (session_id(Kind::Plan, "PRJ-2121", "orders", ""), "gone");
        let folder = std::path::PathBuf::from(w.session(id.0).unwrap()["folder"].as_str().unwrap());
        assert_eq!(say(w, id, &["step", "PRJ-2121", "plan"]).code, 0);
        assert_eq!(say(w, id, &["step", "PRJ-2121", "planned"]).code, 0);
        let build = (build_id(), "gone");
        // the ticket's version can move while the stage settles: a refused build is asked again with the new one
        assert!(wait(|| {
            let version = stage(w, "PRJ-2121")["version"].clone();
            let asked = post(
                server,
                "/api/tickets/build",
                &json!({"key": "PRJ-2121", "version": version}),
            );
            asked["ok"] == true
        }));
        assert!(wait(|| w.state_of(build.0) == "working"));
        assert_eq!(say(w, build, &["step", "PRJ-2121", "test"]).code, 0);
        // `step pr` is said once the PR is open, as the session does after `pr-staged`
        github(w, &[(167, "PRJ-2121", "open")]);
        check(w, LATER);
        assert_eq!(say(w, build, &["step", "PRJ-2121", "pr"]).code, 0);
        assert_ne!(w.state_of(build.0), "ended", "its PR is open: it runs on");
        quit(w, build);
        (build, folder)
    }

    #[test]
    fn a_tickets_checkout_goes_once_its_prs_closed_and_nothing_unsaved_is_in_it() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve(&w, "gone");
        let (_id, folder) = to_pr(&w, &server);
        assert!(folder.join(".git").exists(), "a PR is open: it stays");

        // closed: the ticket is over, but a change of yours is in the folder: it stays
        github(&w, &[(167, "PRJ-2121", "closed")]);
        std::fs::write(folder.join("mine.txt"), "not pushed\n").unwrap();
        check(&w, "2026-11-02T09:06:00Z");
        assert_eq!(kept(&w, "PRJ-2121")["state"], "over");
        check(&w, "2026-11-02T09:07:00Z");
        assert!(folder.join("mine.txt").is_file(), "a change is in it");

        // clean: it goes, and the ticket keeps its repo
        std::fs::remove_file(folder.join("mine.txt")).unwrap();
        check(&w, "2026-11-02T09:08:00Z");
        assert!(!folder.exists(), "removed");
        assert_eq!(stage(&w, "PRJ-2121")["repo"], "orders");
        server.stop();
    }

    #[test]
    fn a_tickets_checkout_stays_while_its_resumed_session_works_in_it() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve(&w, "gone");
        let (id, folder) = to_pr(&w, &server);
        github(&w, &[(167, "PRJ-2121", "merged")]);
        check(&w, "2026-11-02T09:06:00Z");
        assert_eq!(kept(&w, "PRJ-2121")["state"], "finishing");
        assert!(wait(|| w.state_of(id.0) == "working"));
        check(&w, "2026-11-02T09:07:00Z");
        assert!(folder.join(".git").exists(), "a session runs there");
        server.stop();
    }

    /// A ticket whose title names no repo and whose text uses these code names.
    fn naming(key: &str, names: &str) -> Value {
        let mut one = ticket(key, "Retry the void");
        one["fields"]["description"] = json!({"type": "doc", "version": 1, "content": [{"type": "paragraph",
        "content": [{"type": "text", "text": format!("Change {names} in the handler.")}]}]});
        one
    }

    /// GitHub's code search: `repo` holds `name`.
    fn code_in(repo: &str, name: &str) -> Value {
        json!({"args": ["search", "code"], "has": [name, repo], "stdout": r#"[{"path": "a/B.java"}]"#})
    }

    #[test]
    fn start_picks_the_repo_whose_code_holds_the_names_the_ticket_uses_and_no_repo_when_two_do() {
        let (w, _jira) = setup(&[
            naming("PRJ-31", "OrderService and void_flag"),
            naming("PRJ-32", "PaymentGateway and LedgerEntry"),
        ]);
        w.s.world(
            &json!({"answers": [
                code_in("acme/orders", "OrderService"),
                code_in("acme/orders", "void_flag"),
                code_in("acme/orders", "PaymentGateway"),
                code_in("acme/ops", "LedgerEntry"),
                {"args": ["search", "code"], "stdout": "[]"},
            ]})
            .to_string(),
        );
        let server = serve(&w, "code");

        // two names of orders, none of ops: orders
        let one = post(&server, "/api/tickets/start", &json!({"key": "PRJ-31"}));
        assert_eq!(one["ok"], true, "{one}");
        let first = prompt(&w, "code", 0);
        assert!(first.contains("Repo: orders"), "{first}");
        assert!(
            first.contains(&format!(
                "($WORK): {}",
                w.s.state().join("tickets/PRJ-31").display()
            )),
            "{first}"
        );

        // one name in each repo: a tie is no pick, the session names the repo
        let two = post(&server, "/api/tickets/start", &json!({"key": "PRJ-32"}));
        assert_eq!(two["ok"], true, "{two}");
        let second = prompt(&w, "code", 1);
        assert!(second.contains("No repo is picked yet"), "{second}");
        server.stop();
    }

    /// A session cannot fetch (the guard refuses it), so Resume fetches origin in the ticket's folder first: a session
    /// taken up days later reads today's main.
    #[test]
    fn resume_fetches_origin_in_the_tickets_folder_before_its_session_goes_on() {
        let (w, _jira, remote) =
            setup_with_remote(&[ticket("PRJ-2121", "Add the void flag to orders")]);
        let server = serve(&w, "fresh");
        let started = post(&server, "/api/tickets/start", &json!({"key": "PRJ-2121"}));
        assert_eq!(started["ok"], true, "{started}");
        let claude = w
            .session(session_id(Kind::Plan, "PRJ-2121", "orders", ""))
            .unwrap()["claude"]
            .clone();
        w.plant_log(claude.as_str().unwrap(), &[]);
        let plan = session_id(Kind::Plan, "PRJ-2121", "orders", "");
        let folder = std::path::PathBuf::from(w.session(plan).unwrap()["folder"].as_str().unwrap());
        let version = stage(&w, "PRJ-2121")["version"].clone();
        let stopped = post(
            &server,
            "/api/tickets/stop",
            &json!({"key": "PRJ-2121", "version": version}),
        );
        assert_eq!(stopped["ok"], true, "{stopped}");
        assert!(wait(|| w.state_of(plan) == "ended"));

        let moved = remote.main_moves(&w.s, "later.txt", "main moved while it was stopped\n");
        let version = stage(&w, "PRJ-2121")["version"].clone();
        let resumed = post(
            &server,
            "/api/tickets/resume",
            &json!({"key": "PRJ-2121", "version": version}),
        );
        assert_eq!(resumed["ok"], true, "{resumed}");
        assert_eq!(
            gitworld::git(&w.s, &folder, &["rev-parse", "origin/main"]),
            moved
        );
        server.stop();
    }
}

mod ticket_type {
    //! A ticket is a type: `Ticket` holds its key and the row of its step, and its actions are methods. A ticket built
    //! from a stored row gives back the same key, step and version; a click pinned to another version is refused; no file
    //! outside the tickets crate names a step or reads the step table by a free function.
    use std::fs;
    use std::path::{Path, PathBuf};

    use prw_core::store;
    use prw_core::table::Registry;
    use prw_core::table::Who;
    use prw_tickets::event::StepEvent;
    use prw_tickets::ticket::Ticket;
    use serde_json::{json, Value};
    use testkit::Sandbox;

    use crate::common::PRW;

    #[test]
    fn a_ticket_built_from_a_stored_row_gives_back_the_same_key_step_and_version() {
        let s = Sandbox::new(PRW);
        let mut conn = store::open(&s.state().join("pr-watch.db")).unwrap();
        let mut reg = Registry::default();
        prw_tickets::register(&mut reg);

        let fresh = Ticket::of(&conn, "ABC-1");
        assert_eq!(fresh.key(), "ABC-1");
        assert!(!fresh.has_step());
        assert_eq!((fresh.id(), fresh.version()), ("", 0));
        assert_eq!(fresh.step_word(), None);

        let moved = fresh.advance(
            (&mut conn, &reg),
            (StepEvent::Read, "started"),
            Who::You,
            100,
        );
        assert!(moved.is_ok(), "{moved:?}");
        let ticket = Ticket::of(&conn, "ABC-1");
        assert!(ticket.has_step());
        assert_eq!(ticket.id(), "read");
        assert_eq!(ticket.step_word().as_deref(), Some("read"));
        assert!(ticket.step().is_some());
        assert_eq!(ticket.version(), 1);
        assert_eq!(ticket.since(), Some(100));

        let rows = json!({"key": "ABC-1"});
        let other = json!({"key": "ABC-2"});
        let kept = Ticket::with_steps(&conn, &[&rows, &other]);
        assert_eq!(kept.keys().collect::<Vec<_>>(), ["ABC-1"]);

        assert!(ticket.forget(&mut conn).unwrap());
        assert!(!Ticket::of(&conn, "ABC-1").has_step());
    }

    #[test]
    fn a_click_pinned_to_another_version_is_refused_and_moves_nothing() {
        let s = Sandbox::new(PRW);
        let mut conn = store::open(&s.state().join("pr-watch.db")).unwrap();
        let mut reg = Registry::default();
        prw_tickets::register(&mut reg);
        Ticket::of(&conn, "ABC-1")
            .advance(
                (&mut conn, &reg),
                (StepEvent::Read, "started"),
                Who::You,
                100,
            )
            .unwrap();

        let ticket = Ticket::of(&conn, "ABC-1");
        assert_eq!(ticket.pinned(&Value::Null).ok(), Some(None));
        assert_eq!(ticket.pinned(&json!(1)).ok(), Some(Some(1)));
        assert_eq!(ticket.pinned(&json!("1")).ok(), Some(Some(1)));
        assert!(matches!(
            ticket.pinned(&json!(7)),
            Err(prw_tickets::Error::Stale)
        ));
        assert!(matches!(
            ticket.pinned(&json!("x")),
            Err(prw_tickets::Error::Stale)
        ));

        let pressed = ticket.press((&mut conn, &reg), StepEvent::Plan, &json!(7), 101);
        assert!(matches!(pressed, Err(prw_tickets::Error::Stale)));
        assert_eq!(Ticket::of(&conn, "ABC-1").id(), "read", "nothing moved");
    }

    fn sources(folder: &Path, found: &mut Vec<PathBuf>) {
        for entry in fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                sources(&path, found);
            } else if path.extension().is_some_and(|ext| ext == "rs") {
                found.push(path);
            }
        }
    }

    #[test]
    fn no_file_outside_the_tickets_crate_names_a_step_or_a_free_function_of_its_flow() {
        let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut files = Vec::new();
        for folder in fs::read_dir(crates.join("features")).unwrap().flatten() {
            if folder.file_name() != "tickets" {
                sources(&folder.path().join("src"), &mut files);
            }
        }
        sources(&crates.join("core/src"), &mut files);
        sources(&crates.join("prw/src"), &mut files);
        let words = [
            "Step::Read",
            "Step::Plan",
            "Step::Waits",
            "Step::PlanReady",
            "Step::Build",
            "Step::Test",
            "Step::Pr",
            "Step::Finishing",
            "Step::Done",
            "Step::Over",
            "Step::NotYours",
            "Step::Stopped",
            "prw_tickets::flow",
            "prw_tickets::step",
        ];
        let naming: Vec<String> = files
            .iter()
            .filter(|path| {
                let code = fs::read_to_string(path).unwrap();
                words.iter().any(|word| code.contains(word))
            })
            .map(|path| path.display().to_string())
            .collect();
        assert!(
        naming.is_empty(),
        "{naming:?} name a step of a ticket: ask the Ticket (`step_word`, `advance`, ...) or add a method"
    );
    }
}

mod claim_leaves_done {
    //! A claim on a story reaches only its subtasks at work: one in Build goes to Not yours, one that is Done stays as it
    //! is, with no refused move and no park.
    use crate::common;

    use common::jiraworld::issue;
    use common::ticketworld::{check, jira_of, kept, sub, world, T0};

    #[test]
    fn a_claim_on_a_story_moves_its_build_subtask_and_leaves_its_done_subtask_as_it_is() {
        let family = [
            issue(
                "PRJ-1",
                "The story",
                "Story",
                ("In Progress", "indeterminate"),
                Some("active"),
            ),
            sub("PRJ-2", ("Done", "done"), "PRJ-1"),
            sub("PRJ-3", ("In Progress", "indeterminate"), "PRJ-1"),
        ];
        let jira = jira_of(&family);
        let w = world(&jira);
        check(&w, T0);
        let to_build = ["plan", "written", "build_it"];
        let to_done = [
            &to_build[..],
            &["test", "pr_opened", "merged", "delivered", "in_jira"],
        ]
        .concat();
        for (key, events) in [("PRJ-2", &to_done[..]), ("PRJ-3", &to_build[..])] {
            for event in events {
                let by = match *event {
                    "build_it" => "you",
                    "in_jira" => "check",
                    _ => "session:t",
                };
                let run = w.run(&[], "", &["state", "move", "step", key, event, "--by", by]);
                assert_eq!(run.code, 0, "{key} {event}: {}", run.err);
            }
        }
        let done = kept(&w, "PRJ-2");
        assert_eq!(done["state"], "done");
        assert_eq!(kept(&w, "PRJ-3")["state"], "build");

        let claim = w.run(&[], "", &["claim-ticket", "PRJ-1"]);
        assert_eq!(claim.code, 0, "{}", claim.err);

        assert_eq!(kept(&w, "PRJ-3")["state"], "not_yours");
        let after = kept(&w, "PRJ-2");
        assert_eq!(after, done, "the Done subtask's row is unchanged");
        assert_eq!(after["parked"], false);
        let moves = w.run(&[], "", &["state", "moves", "--json"]).json();
        let refused: Vec<_> = moves["moves"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|one| one["refused"] == true)
            .collect();
        assert!(refused.is_empty(), "no move was refused: {refused:?}");
    }
}

pub(crate) mod claimed_ticket {
    //! A PR of a claimed ticket gets no Auto-rebase, conflict, fix or check session: your own session is on it. So does a
    //! PR whose ticket a session you opened yourself is on (named for it, or on the PR's branch), while it runs. A PR
    //! whose ticket is not claimed, or whose claim was let go, or whose session ended, gets them as before.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{mine, open_prs};
    use common::gitworld::{kept, remote, BRANCH};
    use common::server::Server;
    use common::World;
    use serde_json::json;
    use std::path::{Path, PathBuf};
    use testkit::Sandbox;

    use crate::fix::pr_fix::{fix_id, github, prw, T0, T10, T20};
    use crate::merge::pr_merge::{red, CONFIG as MERGE};
    use crate::rebase::pr_rebase::{conflict_session, conflicting, OFF, ON};

    fn check(w: &World) {
        let run = w.s.prw(&["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn ctl(s: &Sandbox, word: &str) {
        let run = s.prw(&[word, "ORD-5"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    pub(crate) fn actions(s: &Sandbox) -> String {
        std::fs::read_to_string(s.state().join("logs").join("actions.log")).unwrap_or_default()
    }

    #[test]
    fn a_claimed_ticket_gets_no_rebase_until_it_is_let_go() {
        let w = World::new(ON);
        let remote = remote(&w.s);
        remote.main_moves(&w.s, "c.txt", "from main\n");
        open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
        ctl(&w.s, "claim-ticket");
        check(&w);
        check(&w);
        assert_eq!(remote.branch_head(&w.s), remote.head, "nothing was pushed");
        assert_eq!(kept(&w.s, "orders#167")["state"], "behind_main");
        let log = actions(&w.s);
        assert!(
            log.contains("orders#167: left alone: ORD-5 is claimed"),
            "{log}"
        );
        ctl(&w.s, "unclaim-ticket");
        check(&w);
        assert_ne!(remote.branch_head(&w.s), remote.head, "rebased and pushed");
    }

    #[test]
    fn a_claimed_ticket_gets_no_conflict_session_until_it_is_let_go() {
        let w = World::new(ON);
        conflicting(&w);
        ctl(&w.s, "claim-ticket");
        check(&w);
        check(&w);
        assert_eq!(kept(&w.s, "orders#167")["state"], "conflicts_with_main");
        assert!(w.sessions().is_empty(), "{:?}", w.sessions());
        assert!(actions(&w.s).contains("left alone: ORD-5 is claimed"));
        ctl(&w.s, "unclaim-ticket");
        check(&w);
        assert!(w.session(conflict_session()).is_some(), "it starts again");
    }

    #[test]
    fn a_claimed_ticket_gets_no_check_session_until_it_is_let_go() {
        let w = World::new(MERGE);
        let remote = remote(&w.s);
        let main = common::ghworld::main_checks("success");
        ctl(&w.s, "claim-ticket");
        red(&w, &remote, vec![main.clone()]);
        check(&w); // the red check runs again
        check(&w);
        assert_eq!(kept(&w.s, "orders#167")["state"], "check_failing");
        assert!(w.sessions().is_empty(), "{:?}", w.sessions());
        assert!(actions(&w.s).contains("left alone: ORD-5 is claimed"));
        ctl(&w.s, "unclaim-ticket");
        check(&w);
        assert!(w
            .session(session_id(Kind::Check, "ORD-5", "orders", "167"))
            .is_some());
    }

    #[test]
    fn a_claimed_ticket_gets_no_fix_session_until_it_is_let_go() {
        let w = World::new(crate::fix::pr_fix::CONFIG);
        common::auto_on(&w.s, "orders#167");
        let remote = remote(&w.s);
        github(&w, &remote, json!({}));
        let run = prw(&w, T0, &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let job = kept(&w.s, "orders#167")["job"]
            .as_str()
            .unwrap()
            .to_string();
        let item = [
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
        ];
        assert_eq!(prw(&w, T0, &item).code, 0);
        ctl(&w.s, "claim-ticket");
        prw(&w, T10, &["check", "--once"]);
        assert!(w.sessions().is_empty(), "{:?}", w.sessions());
        assert_eq!(kept(&w.s, "orders#167")["state"], "your_call");
        assert_eq!(prw(&w, T10, &["unclaim-ticket", "ORD-5"]).code, 0);
        assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
        prw(&w, T20, &["check", "--once"]);
        assert!(w.session(fix_id()).is_some(), "it starts again");
    }

    /// A session of yours that runs (this test's own process) in `folder`, as Claude Code lists it. Removing the file is the
    /// session ending.
    pub(crate) fn yours(w: &World, name: &str, folder: &Path) -> PathBuf {
        let listed = w.s.home().join(".claude/sessions");
        std::fs::create_dir_all(&listed).unwrap();
        let file = listed.join(format!("{}.json", std::process::id()));
        let one = json!({"pid": std::process::id(), "sessionId": "mine-1", "name": name, "cwd": folder, "status": "idle",
        "startedAt": 1_793_000_000_000u64, "updatedAt": 1_793_000_100_000u64});
        std::fs::write(&file, one.to_string()).unwrap();
        file
    }

    /// A clone of the watched repo on `branch`, as a folder of yours is.
    pub(crate) fn clone_on(w: &World, branch: &str) -> PathBuf {
        let folder = w.folder("mine-orders");
        let git = |args: &[&str]| {
            let run = std::process::Command::new("git")
                .arg("-C")
                .arg(&folder)
                .args(args)
                .output()
                .unwrap();
            assert!(
                run.status.success(),
                "{}",
                String::from_utf8_lossy(&run.stderr)
            );
        };
        git(&["init", "-q", "-b", branch]);
        // no ".git": the world turns that address into its own remote, and the folder would name another repo
        git(&["remote", "add", "origin", "https://github.com/acme/orders"]);
        folder
    }

    #[test]
    fn a_session_of_yours_named_for_the_ticket_holds_the_rebase_until_it_ends() {
        let w = World::new(ON);
        let remote = remote(&w.s);
        remote.main_moves(&w.s, "c.txt", "from main\n");
        open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
        let session = yours(&w, "ORD-5 void flag", &w.folder("elsewhere"));
        check(&w);
        check(&w);
        assert_eq!(remote.branch_head(&w.s), remote.head, "nothing was pushed");
        assert_eq!(kept(&w.s, "orders#167")["state"], "behind_main");
        let log = actions(&w.s);
        assert!(
            log.contains("orders#167: left alone: ORD-5 is held by your session ORD-5 void flag"),
            "{log}"
        );
        std::fs::remove_file(session).unwrap();
        check(&w);
        assert_ne!(remote.branch_head(&w.s), remote.head, "rebased and pushed");
    }

    #[test]
    fn a_claim_from_your_own_session_names_it() {
        let w = World::new(ON);
        let session = yours(&w, "ORD-034-orders", &w.folder("elsewhere"));
        ctl(&w.s, "claim-ticket");
        let claims = w.s.prw(&["claims"]);
        assert_eq!(claims.code, 0, "{}", claims.err);
        assert!(
            claims.out.contains("ORD-5  ORD-034-orders  since"),
            "{}",
            claims.out
        );
        assert!(claims.out.trim_end().ends_with("live"), "{}", claims.out);
        assert!(!claims.out.contains("a terminal"), "{}", claims.out);
        std::fs::remove_file(session).unwrap();
        let ended = w.s.prw(&["claims"]);
        assert!(
            ended.out.contains("no session"),
            "its name stays, not running: {}",
            ended.out
        );
    }

    const T30: &str = "2026-11-02T10:30:00Z";

    /// The PR's card as the page reads it at `now`.
    fn card(w: &World, now: &str) -> serde_json::Value {
        let server = Server::start(&w.s, &[("PRW_NOW", now)]);
        let said = server.api("GET", "/api/status", &json!({}));
        server.stop();
        said.json()["myPrs"]
            .as_array()
            .and_then(|cards| cards.iter().find(|one| one["number"] == 167).cloned())
            .unwrap()
    }

    /// A PR Behind main that PR Watch has seen, with Auto-rebase off so that nothing rebases it before it is claimed:
    /// a claim needs the PR known. Turn Auto-rebase on afterwards with `w.s.config(ON)`.
    fn seen_behind() -> (World, common::gitworld::Remote) {
        let w = World::new(OFF);
        let remote = remote(&w.s);
        remote.main_moves(&w.s, "c.txt", "from main\n");
        open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
        prw(&w, T0, &["check", "--once"]);
        (w, remote)
    }

    #[test]
    fn a_pr_claim_holds_the_pr_behind_main_until_it_is_unclaimed() {
        let (w, remote) = seen_behind();
        assert_eq!(prw(&w, T0, &["claim", "orders", "167"]).code, 0);
        w.s.config(ON);
        prw(&w, T0, &["check", "--once"]);
        prw(&w, T10, &["check", "--once"]);
        assert_eq!(remote.branch_head(&w.s), remote.head, "nothing was pushed");
        assert_eq!(kept(&w.s, "orders#167")["state"], "behind_main");
        let log = actions(&w.s);
        assert!(
            log.contains("orders#167: left alone: orders#167 is claimed by a terminal"),
            "{log}"
        );
        assert_eq!(prw(&w, T20, &["unclaim", "orders", "167"]).code, 0);
        prw(&w, T20, &["check", "--once"]);
        assert_ne!(remote.branch_head(&w.s), remote.head, "rebased and pushed");
    }

    #[test]
    fn a_claim_by_your_session_names_it_and_goes_when_that_session_ends() {
        let (w, remote) = seen_behind();
        let session = yours(&w, "ORD-5 void flag", &w.folder("elsewhere"));
        let said = prw(&w, T0, &["claim", "orders", "167"]);
        assert!(
            said.out.contains("claimed by ORD-5 void flag"),
            "{}",
            said.out
        );
        w.s.config(ON);
        prw(&w, T0, &["check", "--once"]);
        assert_eq!(card(&w, T0)["stateName"], "Behind main · ORD-5 void flag");
        std::fs::remove_file(session).unwrap();
        prw(&w, T10, &["check", "--once"]);
        assert_ne!(remote.branch_head(&w.s), remote.head, "rebased and pushed");
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        let rows: i64 = db
            .query_row(
                "SELECT count(*) FROM serve WHERE name = 'note:claim:orders#167'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(rows, 0, "the claim went with the session");
    }

    #[test]
    fn a_claim_by_your_session_stays_when_that_session_is_renamed() {
        let (w, remote) = seen_behind();
        let folder = w.folder("elsewhere");
        yours(&w, "ORD-5 void flag", &folder);
        prw(&w, T0, &["claim", "orders", "167"]);
        w.s.config(ON);
        yours(&w, "void flag", &folder);
        prw(&w, T0, &["check", "--once"]);
        prw(&w, T10, &["check", "--once"]);
        assert_eq!(remote.branch_head(&w.s), remote.head, "nothing was pushed");
        assert_eq!(card(&w, T10)["stateName"], "Behind main · void flag");
    }

    #[test]
    fn a_claim_by_a_session_pr_watch_started_keeps_the_fix_session_off_the_pr() {
        let w = World::new(crate::fix::pr_fix::CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote, json!({}));
        assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
        let job = kept(&w.s, "orders#167")["job"]
            .as_str()
            .unwrap()
            .to_string();
        let item = [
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
        ];
        assert_eq!(prw(&w, T0, &item).code, 0);
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        db.execute(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, began)
             VALUES ('s1', 'mine', 'ORD-5', '', '', '', '', 1, 'starting', 9999999999)",
            [],
        )
        .unwrap();
        let claimed = w.run(
            &[("PR_WATCH_BACKGROUND", "s1")],
            "",
            &["claim", "orders", "167"],
        );
        assert_eq!(claimed.code, 0, "{}", claimed.err);
        common::auto_on(&w.s, "orders#167");
        prw(&w, T10, &["check", "--once"]);
        assert!(w.sessions().is_empty(), "{}", actions(&w.s));
    }

    #[test]
    fn a_claim_by_an_unnamed_session_of_yours_stays_while_it_runs() {
        let (w, remote) = seen_behind();
        yours(&w, "", &clone_on(&w, BRANCH));
        let said = prw(&w, T0, &["claim", "orders", "167"]);
        assert!(
            said.out.contains("claimed by an unnamed session"),
            "{}",
            said.out
        );
        w.s.config(ON);
        prw(&w, T0, &["check", "--once"]);
        prw(&w, T10, &["check", "--once"]);
        assert_eq!(remote.branch_head(&w.s), remote.head, "nothing was pushed");
        let log = actions(&w.s);
        assert!(
            log.contains("orders#167: left alone: orders#167 is claimed by an unnamed session"),
            "{log}"
        );
    }

    #[test]
    fn a_pr_claim_in_fixing_with_no_session_names_the_holder_and_is_not_parked() {
        const T81: &str = "2026-11-02T11:21:00Z";
        let w = World::new(crate::fix::pr_fix::CONFIG);
        let remote = remote(&w.s);
        github(&w, &remote, json!({}));
        assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
        let job = kept(&w.s, "orders#167")["job"]
            .as_str()
            .unwrap()
            .to_string();
        let item = [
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
        ];
        assert_eq!(prw(&w, T0, &item).code, 0);
        assert_eq!(prw(&w, T0, &["claim", "orders", "167"]).code, 0);
        common::auto_on(&w.s, "orders#167");
        prw(&w, T10, &["check", "--once"]);
        assert_eq!(card(&w, T10)["stateName"], "Fixing · a terminal");
        prw(&w, T81, &["check", "--once"]);
        assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
        assert!(w.sessions().is_empty(), "{}", actions(&w.s));
    }

    #[test]
    fn a_held_pr_behind_main_past_its_limit_is_not_read_again() {
        let (w, _) = seen_behind();
        yours(&w, "ORD-5 void flag", &w.folder("elsewhere"));
        w.s.config(ON);
        prw(&w, T0, &["check", "--once"]);
        prw(&w, T30, &["check", "--once"]);
        assert_eq!(kept(&w.s, "orders#167")["state"], "behind_main");
        let log = actions(&w.s);
        assert!(
            !log.contains("orders#167: read again at its limit"),
            "{log}"
        );
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        let rows: i64 = db
            .query_row(
                "SELECT count(*) FROM serve WHERE name = 'note:reread:pr orders#167'",
                [],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(rows, 0, "the PR was not read again");
    }

    #[test]
    fn a_pr_rebased_by_hand_leaves_behind_main_while_your_session_holds_it() {
        let w = World::new(ON);
        let remote = remote(&w.s);
        remote.main_moves(&w.s, "c.txt", "from main\n");
        open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
        yours(&w, "ORD-5 void flag", &w.folder("elsewhere"));
        check(&w);
        check(&w);
        assert_eq!(kept(&w.s, "orders#167")["state"], "behind_main");
        // your session rebased it: the branch has main under it; the job never ran and never ends
        let level = remote.updated_by_hand(&w.s);
        open_prs(&w.s, &[mine(167, (&level, BRANCH, "main"), "clean")]);
        check(&w);
        assert_ne!(kept(&w.s, "orders#167")["state"], "behind_main");
        assert_eq!(remote.branch_head(&w.s), level, "prw pushed nothing");
    }

    #[test]
    fn a_pr_solved_by_hand_leaves_conflicts_with_main_while_your_session_holds_it() {
        let w = World::new(ON);
        let remote = conflicting(&w);
        yours(&w, "ORD-5 void flag", &w.folder("elsewhere"));
        check(&w);
        check(&w);
        assert_eq!(kept(&w.s, "orders#167")["state"], "conflicts_with_main");
        let level = remote.updated_by_hand(&w.s);
        open_prs(&w.s, &[mine(167, (&level, BRANCH, "main"), "clean")]);
        check(&w);
        assert_ne!(kept(&w.s, "orders#167")["state"], "conflicts_with_main");
        assert!(
            w.session(conflict_session()).is_none(),
            "no conflict session starts"
        );
    }

    #[test]
    fn a_session_of_yours_on_the_prs_branch_holds_the_rebase() {
        let w = World::new(ON);
        let remote = remote(&w.s);
        remote.main_moves(&w.s, "c.txt", "from main\n");
        open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
        yours(&w, "", &clone_on(&w, BRANCH));
        check(&w);
        check(&w);
        let log = actions(&w.s);
        assert!(
            log.contains(
                "orders#167: left alone: ORD-5 is held by your session an unnamed session"
            ),
            "{log}"
        );
        assert_eq!(remote.branch_head(&w.s), remote.head, "nothing was pushed");
    }

    /// The kept read of your tickets: ORD-5 is a subtask of a story titled "UPL-018: ...", as the ticket board reads it.
    pub(crate) fn story_read(w: &World) {
        w.s.prw(&["state", "list", "pr", "--json"]); // opens the db, with its tables
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        let read = json!({"rows": [{"key": "ORD-5", "parent": {"key": "ORD-1", "title": "UPL-018: Upload"}}], "family": []});
        db.execute(
            "INSERT OR REPLACE INTO serve (name, value) VALUES ('tickets-read', ?1)",
            [read.to_string()],
        )
        .unwrap();
    }

    #[test]
    fn a_session_the_ticket_board_named_for_the_story_holds_the_rebase_until_it_ends() {
        let w = World::new(ON);
        let remote = remote(&w.s);
        remote.main_moves(&w.s, "c.txt", "from main\n");
        open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
        story_read(&w);
        let session = yours(&w, "UPL-018-orders", &w.folder("elsewhere"));
        check(&w);
        check(&w);
        assert_eq!(remote.branch_head(&w.s), remote.head, "nothing was pushed");
        let log = actions(&w.s);
        assert!(
            log.contains("orders#167: left alone: ORD-5 is held by your session UPL-018-orders"),
            "{log}"
        );
        std::fs::remove_file(session).unwrap();
        check(&w);
        assert_ne!(remote.branch_head(&w.s), remote.head, "rebased and pushed");
    }

    #[test]
    fn a_session_of_yours_on_another_branch_holds_nothing() {
        let w = World::new(ON);
        let remote = remote(&w.s);
        remote.main_moves(&w.s, "c.txt", "from main\n");
        open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
        yours(&w, "a scratch session", &clone_on(&w, "someone/else"));
        check(&w);
        check(&w);
        assert_ne!(remote.branch_head(&w.s), remote.head, "rebased and pushed");
    }

    #[test]
    fn a_session_of_yours_named_for_another_ticket_holds_nothing() {
        let w = World::new(ON);
        let remote = remote(&w.s);
        remote.main_moves(&w.s, "c.txt", "from main\n");
        open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
        yours(&w, "ORD-50 another ticket", &w.folder("elsewhere"));
        check(&w);
        check(&w);
        assert_ne!(remote.branch_head(&w.s), remote.head, "ORD-50 is not ORD-5");
    }

    #[test]
    fn a_session_of_yours_on_the_ticket_holds_the_conflict_session_until_it_ends() {
        let w = World::new(ON);
        conflicting(&w);
        let session = yours(&w, "ORD-5 void flag", &w.folder("elsewhere"));
        check(&w);
        check(&w);
        assert_eq!(kept(&w.s, "orders#167")["state"], "conflicts_with_main");
        assert!(w.sessions().is_empty(), "{:?}", w.sessions());
        assert!(actions(&w.s).contains("left alone: ORD-5 is held by your session"));
        std::fs::remove_file(session).unwrap();
        check(&w);
        assert!(w.session(conflict_session()).is_some(), "it starts again");
    }

    /// A session file that a message can reach (it has a socket), with the status `status`.
    fn reachable(file: &Path, status: &str) {
        let mut one: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        one["messagingSocketPath"] = json!("/run/claude/mine-1.sock");
        one["status"] = json!(status);
        std::fs::write(file, one.to_string()).unwrap();
    }

    /// `check --once` at `now` where the messenger's run answers SENT; every text it was asked to send so far, oldest first.
    fn check_sending(w: &World, now: &str) -> Vec<String> {
        *w.now.borrow_mut() = now.into();
        let answer = w.log("messenger-answer");
        std::fs::write(&answer, "SENT\n").unwrap();
        let (args, log) = (w.log("fix-args"), w.log("fix"));
        let mut env = common::tag_env(&args, &log).to_vec();
        env.push(("FAKE_CLAUDE_ANSWER", answer.to_str().unwrap()));
        let run = w.run(&env, "", &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        std::fs::read_to_string(&args)
            .unwrap_or_default()
            .lines()
            .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
            .filter(|run| run["args"][0] == "-p")
            .map(|run| run["args"][1].as_str().unwrap_or_default().to_string())
            .collect()
    }

    #[test]
    fn a_conflict_on_a_pr_your_session_holds_is_told_to_it_once_and_starts_nothing() {
        let w = World::new(ON);
        conflicting(&w);
        let file = yours(&w, "ORD-5 void flag", &w.folder("elsewhere"));
        reachable(&file, "idle");
        check_sending(&w, T0);
        let sent = check_sending(&w, T10);
        assert_eq!(sent.len(), 1, "told once, not twice: {sent:?}");
        for want in ["orders#167", "main", "prw fixes-staged orders 167"] {
            assert!(sent[0].contains(want), "{want}: {}", sent[0]);
        }
        assert!(w.sessions().is_empty(), "{:?}", w.sessions());
        assert_eq!(kept(&w.s, "orders#167")["state"], "conflicts_with_main");
        assert!(!actions(&w.s).contains("left alone"), "{}", actions(&w.s));
    }

    #[test]
    fn a_held_pr_behind_main_is_told_to_its_session_once_in_a_stay() {
        let w = World::new(ON);
        let remote = remote(&w.s);
        remote.main_moves(&w.s, "c.txt", "from main\n");
        open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
        let file = yours(&w, "ORD-5 void flag", &w.folder("elsewhere"));
        reachable(&file, "idle");
        check_sending(&w, T0);
        let sent = check_sending(&w, T10);
        assert_eq!(sent.len(), 1, "told once, not twice: {sent:?}");
        for want in ["orders#167", "Behind main", "origin/main"] {
            assert!(sent[0].contains(want), "{want}: {}", sent[0]);
        }
        assert_eq!(kept(&w.s, "orders#167")["state"], "behind_main");
        assert_eq!(remote.branch_head(&w.s), remote.head, "nothing was pushed");
        let sent = check_sending(&w, T20);
        assert_eq!(sent.len(), 1, "the same stay is never told twice: {sent:?}");
    }

    #[test]
    fn a_held_pr_that_falls_behind_main_again_is_told_again() {
        let w = World::new(ON);
        let remote = remote(&w.s);
        remote.main_moves(&w.s, "c.txt", "from main\n");
        open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
        let file = yours(&w, "ORD-5 void flag", &w.folder("elsewhere"));
        reachable(&file, "idle");
        check_sending(&w, T0);
        assert_eq!(check_sending(&w, T0).len(), 1, "told in the first stay");
        // a new stay: the PR was Behind main again 10 minutes later (a rebase and a fall in between are not worth the harness)
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        let moved = db
            .execute(
                "UPDATE states SET since = since + 600 WHERE tbl = 'pr' AND key = 'orders#167'",
                [],
            )
            .unwrap();
        assert_eq!(moved, 1, "the PR's row");
        drop(db);
        let sent = check_sending(&w, T20);
        assert_eq!(sent.len(), 2, "told again in the second stay: {sent:?}");
        let sent = check_sending(&w, T30);
        assert_eq!(sent.len(), 2, "and only once: {sent:?}");
    }

    #[test]
    fn a_held_pr_behind_main_is_not_told_while_its_session_waits_at_a_prompt() {
        let w = World::new(ON);
        let remote = remote(&w.s);
        remote.main_moves(&w.s, "c.txt", "from main\n");
        open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
        let file = yours(&w, "ORD-5 void flag", &w.folder("elsewhere"));
        reachable(&file, "waiting");
        let sent = check_sending(&w, T0);
        assert!(sent.is_empty(), "{sent:?}");
        assert_eq!(remote.branch_head(&w.s), remote.head, "nothing was pushed");
        reachable(&file, "idle");
        let sent = check_sending(&w, T10);
        assert_eq!(sent.len(), 1, "{sent:?}");
    }

    #[test]
    fn a_session_that_holds_a_conflicted_pr_stages_its_fix_and_pushes_it() {
        let w = World::new(ON);
        let remote = conflicting(&w);
        ctl(&w.s, "claim-ticket");
        check(&w);
        check(&w);
        assert_eq!(kept(&w.s, "orders#167")["state"], "conflicts_with_main");
        common::gitworld::stage(&w.s, "fix.txt", "the fix\n");

        let run = w.s.prw(&["fixes-staged", "orders", "167", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        assert_eq!(run.json()["outcome"], "pushed");
        assert_ne!(remote.branch_head(&w.s), remote.head);
    }

    #[test]
    fn a_session_of_yours_on_the_ticket_holds_the_check_session_until_it_ends() {
        let w = World::new(MERGE);
        let remote = remote(&w.s);
        let main = common::ghworld::main_checks("success");
        let session = yours(&w, "ORD-5 void flag", &w.folder("elsewhere"));
        red(&w, &remote, vec![main.clone()]);
        check(&w); // the red check runs again
        check(&w);
        assert_eq!(
            kept(&w.s, "orders#167")["state"],
            "check_failing",
            "{}",
            actions(&w.s)
        );
        assert!(w.sessions().is_empty(), "{:?}", w.sessions());
        assert!(actions(&w.s).contains("left alone: ORD-5 is held by your session"));
        std::fs::remove_file(session).unwrap();
        check(&w);
        assert!(w
            .session(session_id(Kind::Check, "ORD-5", "orders", "167"))
            .is_some());
    }

    #[test]
    fn a_session_of_yours_on_the_ticket_holds_the_fix_session_until_it_ends() {
        let w = World::new(crate::fix::pr_fix::CONFIG);
        common::auto_on(&w.s, "orders#167");
        let remote = remote(&w.s);
        github(&w, &remote, json!({}));
        let session = yours(&w, "ORD-5 void flag", &w.folder("elsewhere"));
        let run = prw(&w, T0, &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let job = kept(&w.s, "orders#167")["job"]
            .as_str()
            .unwrap()
            .to_string();
        let item = [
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
        ];
        assert_eq!(prw(&w, T0, &item).code, 0);
        prw(&w, T0, &["check", "--once"]);
        assert!(w.sessions().is_empty(), "{:?}", w.sessions());
        assert!(actions(&w.s).contains("left alone: ORD-5 is held by your session"));
        std::fs::remove_file(session).unwrap();
        prw(&w, T0, &["check", "--once"]);
        assert!(w.session(fix_id()).is_some(), "it starts again");
    }

    #[test]
    fn a_claim_moves_a_card_out_of_fixing_when_its_fix_session_is_gone() {
        let w = World::new(crate::fix::pr_fix::CONFIG);
        common::auto_on(&w.s, "orders#167");
        let remote = remote(&w.s);
        github(&w, &remote, json!({}));
        assert_eq!(prw(&w, T0, &["check", "--once"]).code, 0);
        let job = kept(&w.s, "orders#167")["job"]
            .as_str()
            .unwrap()
            .to_string();
        let item = [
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
        ];
        assert_eq!(prw(&w, T0, &item).code, 0);
        assert_eq!(kept(&w.s, "orders#167")["state"], "fixing");
        ctl(&w.s, "claim-ticket");
        let card = kept(&w.s, "orders#167");
        assert_eq!(card["state"], "your_call", "{card}");
        assert!(
            card["why"].as_str().unwrap().contains("you claimed ORD-5"),
            "{card}"
        );
    }
}

mod leftovers_story {
    //! The old `storystatus` and `storyfooter` (dev/specs/rust-parity.md): a ticket's own session shows its PRs' state in
    //! a status line at the bottom of its window and hears it under every message, written by code, no Claude turn. Each
    //! check writes `<ticket folder>/prs-status.txt`, one line per PR of the ticket; the session's launch settings name a
    //! status line and a prompt hook that print it (`prw event <id> status|prompt`). `prw` runs as a program with the
    //! fake gh and Jira. The old files' tests: tests/test_storystatus.py, tests/test_storyfooter.py.
    use crate::common::ghworld::{answer, node, open_prs_with};
    use crate::common::server::Server;
    use crate::common::session_id;
    use crate::common::ticketworld::{check_with, post, say, serve, setup, ticket};
    use crate::common::{wait, World};
    use prw_core::session::Kind;
    use serde_json::{json, Value};

    const KEY: &str = "PRJ-3004";
    fn the_id() -> (&'static str, &'static str) {
        (session_id(Kind::Plan, "PRJ-3004", "", ""), "story")
    }
    const HEAD: &str = "Your story's PRs now:";

    fn at(minute: u32) -> String {
        format!("2026-11-02T09:{minute:02}:00Z")
    }

    /// GitHub's world: these PRs of yours are named for the ticket; `(number, branch, base, open threads, merged)`.
    fn github(w: &World, prs: &[(u32, &str, &str, usize, bool)]) {
        let nodes: Vec<(u32, Value)> = prs
        .iter()
        .map(|(number, branch, base, threads, merged)| {
            let thread = json!({"id": "t", "isResolved": false, "isOutdated": false, "path": "a.rs", "line": 1,
                "comments": {"nodes": [{"author": {"login": "me"}, "body": "Rename it."}]}});
            let extra = json!({"headRefName": branch, "baseRefName": base, "merged": merged, "closed": *merged,
                "reviewThreads": {"nodes": vec![thread; *threads]}});
            (*number, node(*number, "me", &format!("{KEY} Do the thing"), extra))
        })
        .collect();
        let none = answer(
            &["api", "graphql"],
            &["refPrefix"],
            json!({"data": {"repository": {"refs": {"nodes": []}}}}).to_string(),
        );
        open_prs_with(&w.s, &nodes, vec![none]);
    }

    fn started() -> (World, Server) {
        let (w, _jira) = setup(&[ticket(KEY, "Add the void flag")]);
        let server = serve(&w, "story");
        assert_eq!(
            post(&server, "/api/tickets/start", &json!({"key": KEY}))["ok"],
            true
        );
        w.launches("story", 1);
        assert_eq!(say(&w, the_id(), &["step", KEY, "plan"]).code, 0);
        (w, server)
    }

    fn file(w: &World) -> String {
        std::fs::read_to_string(w.s.state().join("tickets").join(KEY).join("prs-status.txt"))
            .unwrap_or_default()
    }

    #[test]
    fn each_check_writes_the_state_of_the_tickets_prs_and_a_merged_one_reads_merged() {
        let (w, server) = started();
        github(
            &w,
            &[
                (167, "feature/a", "main", 2, false),
                (168, "feature/b", "feature/a", 0, false),
                (169, "feature/c", "main", 0, false),
            ],
        );
        check_with(&w, &at(1), "story");
        assert_eq!(
            file(&w),
            "#167 2 findings\n#168 waits on #167\n#169 nothing open\n"
        );

        // #169 merged, #167 has one thread left
        github(
            &w,
            &[
                (167, "feature/a", "main", 1, false),
                (168, "feature/b", "feature/a", 0, false),
                (169, "feature/c", "main", 0, true),
            ],
        );
        check_with(&w, &at(2), "story");
        assert_eq!(
            file(&w),
            "#167 1 finding\n#168 waits on #167\n#169 merged\n"
        );
        server.stop();
    }

    #[test]
    fn an_open_private_finding_without_a_thread_is_counted_in_the_line() {
        let (w, server) = started();
        github(&w, &[(167, "feature/a", "main", 0, false)]);
        check_with(&w, &at(1), "story");
        assert_eq!(file(&w), "#167 nothing open\n");

        // the private review keeps f3 open and posts no thread: self-end counts it, so the line does
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        db.execute(
            "INSERT INTO items (pr, item, kind) VALUES ('orders#167', 'f3', 'finding')",
            [],
        )
        .unwrap();
        db.execute(
            "INSERT INTO states (tbl, key, state, version, since, \"by\", why)
             VALUES ('item', 'orders#167/f3', 'open', 1, 0, 'app', '')",
            [],
        )
        .unwrap();
        check_with(&w, &at(3), "story");
        assert_eq!(file(&w), "#167 1 finding\n");
        server.stop();
    }

    #[test]
    fn a_pr_closed_without_a_merge_reads_closed_and_one_gone_reads_unknown() {
        let (w, server) = started();
        github(
            &w,
            &[
                (167, "feature/a", "main", 0, false),
                (168, "feature/b", "main", 0, false),
                (169, "feature/c", "main", 0, false),
            ],
        );
        check_with(&w, &at(1), "story");
        // #167 closed with no merge, #168 merged, #999 listed before and unknown to PR Watch
        let path = w.s.state().join("tickets").join(KEY).join("prs-status.txt");
        let before = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, before + "#999 nothing open\n").unwrap();
        let none = answer(
            &["api", "graphql"],
            &["refPrefix"],
            json!({"data": {"repository": {"refs": {"nodes": []}}}}).to_string(),
        );
        let closed = node(
            167,
            "me",
            &format!("{KEY} Do the thing"),
            json!({"headRefName": "feature/a", "closed": true}),
        );
        let merged = node(
            168,
            "me",
            &format!("{KEY} Do the thing"),
            json!({"headRefName": "feature/b", "merged": true, "closed": true}),
        );
        open_prs_with(&w.s, &[(167, closed), (168, merged)], vec![none]);
        check_with(&w, &at(2), "story");
        assert_eq!(
            file(&w),
            "#169 nothing open\n#167 closed\n#168 merged\n#999 unknown\n"
        );
        server.stop();
    }

    #[test]
    fn the_status_line_and_the_prompt_hook_print_the_file_and_a_story_with_none_prints_nothing() {
        let (w, server) = started();
        let settings = w.launched("story")["args"]
            .as_array()
            .unwrap()
            .iter()
            .position(|arg| arg == "--settings")
            .map(|at| {
                w.launched("story")["args"][at + 1]
                    .as_str()
                    .unwrap()
                    .to_string()
            })
            .expect("--settings");
        let settings: Value = serde_json::from_str(&settings).unwrap();
        assert!(
            settings["statusLine"]["command"]
                .as_str()
                .unwrap()
                .ends_with(&format!("event {} status", the_id().0)),
            "{settings}"
        );
        assert!(
            settings["hooks"]["UserPromptSubmit"]
                .to_string()
                .contains(&format!("event {} prompt", the_id().0)),
            "{settings}"
        );

        // no check yet: no file, nothing added
        assert_eq!(w.event("story", the_id().0, "prompt", "").out, "");
        assert_eq!(w.event("story", the_id().0, "status", "").out, "");

        github(&w, &[(167, "feature/a", "main", 1, false)]);
        check_with(&w, &at(1), "story");
        assert_eq!(
            w.event("story", the_id().0, "status", "").out.trim(),
            "#167 1 finding"
        );
        assert_eq!(
            w.event("story", the_id().0, "prompt", "").out.trim(),
            format!("{HEAD}\n#167 1 finding")
        );
        server.stop();
    }

    #[test]
    fn a_message_pr_watch_sends_the_session_carries_the_lines_under_it() {
        let (w, server) = started();
        github(&w, &[(167, "feature/a", "main", 1, false)]);
        check_with(&w, &at(0), "story");
        // the watch's message (`prw watch tell`, the judge's word, goes the same way)
        let told = w.run(
            &[],
            "",
            &[
                "watch",
                "tell",
                the_id().0,
                "Your task still has open items: the plan. Continue with them.",
            ],
        );
        assert_eq!(told.code, 0, "{}{}", told.out, told.err);
        let log = w.log("story");
        let heard = || std::fs::read_to_string(&log).unwrap_or_default();
        assert!(
            wait(|| heard().contains("still has open items")),
            "{}",
            heard()
        );
        assert!(
            heard().contains(&format!("{HEAD}\n#167 1 finding")),
            "{}",
            heard()
        );
        server.stop();
    }
}

mod mytickets_status_folds {
    //! My tickets' status folds (`dashboard/ui/mytickets/mytickets.js`): a fold opens by the server's `open` flag, and a
    //! press flips it until the page reloads; the status lists in Settings keep their "no move" choice only when asked.
    use std::path::Path;

    fn source(path: &str) -> String {
        std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join(path),
        )
        .unwrap()
    }

    #[test]
    fn a_fold_opens_by_the_servers_flag_and_a_press_flips_it() {
        let js = source("dashboard/ui/mytickets/mytickets.js");
        assert!(
            js.contains("const open = !!g.open !== flipped.has(g.id);"),
            "mytickets.js: a group is open when the server says so, flipped by your press"
        );
        assert!(
            js.contains("flipped.has(id) ? flipped.delete(id) : flipped.add(id)"),
            "mytickets.js: a press toggles the fold's id in the flipped set"
        );
        assert!(
            !js.contains("unfolded"),
            "mytickets.js: the closed-at-first set of opened folds is gone"
        );
    }

    #[test]
    fn the_sample_has_a_status_fold_open_and_one_closed() {
        let js = source("dashboard/ui/mytickets/mytickets.js");
        assert!(
            js.contains(r#"id: "status:42:pending", title: "Pending""#)
                && js.contains("fold: true, open: true")
        );
        assert!(js.contains(r#"id: "status:42:closed", title: "Closed""#));
    }
}

mod act_triage_assign {
    //! The act of assigning a story's subtasks to you (a Jira write), end to end with the fake Jira and the fake claude:
    //! the check asks one `claude -p` turn which unassigned subtasks of an untouched story are yours, and assigns "you" with
    //! one PUT after a look that Jira still has nobody on it. A subtask with an assignee gets no turn and no write; a
    //! story with a PR gets none; the answer is asked once; a failed write is in Errors and tried again.
    use crate::common;

    use common::jiraworld::{base, issue, page, start, SEARCH};
    use common::ticketworld::{github, row, sub, world_of, CHECKS, T0};
    use common::World;
    use serde_json::{json, Value};
    use testkit::FakeJira;

    const ASSIGN: &str = "PUT /rest/api/3/issue/PRJ-11/assignee";

    fn unassigned(key: &str) -> Value {
        let mut one = sub(key, ("To Do", "new"), "PRJ-1");
        one["fields"]["assignee"] = Value::Null;
        one
    }

    fn ana(key: &str) -> Value {
        let mut one = sub(key, ("To Do", "new"), "PRJ-1");
        one["fields"]["assignee"] = json!({"accountId": "ana-id", "displayName": "Ana"});
        one
    }

    fn story() -> Value {
        issue(
            "PRJ-1",
            "Add the void flag to orders",
            "Story",
            ("To Do", "new"),
            Some("active"),
        )
    }

    /// A Jira whose story has these subtasks (Jira's family page) and these routes more.
    fn jira(family: &[Value], more: &[(&str, &str)]) -> FakeJira {
        let mine = [story()];
        let mut routes = base(&[])[..3].to_vec();
        routes.extend(more.iter().map(|(a, b)| (a.to_string(), b.to_string())));
        for _ in 0..CHECKS {
            routes.extend([(SEARCH.into(), page(&mine)), (SEARCH.into(), page(family))]);
        }
        start(&routes)
    }

    fn routes() -> [(&'static str, &'static str); 3] {
        [
            (
                "GET /rest/api/3/issue/PRJ-11",
                r#"{"fields": {"assignee": null}}"#,
            ),
            (ASSIGN, ""),
            (
                "GET /rest/api/3/issue/PRJ-12",
                r#"{"fields": {"assignee": null}}"#,
            ),
        ]
    }

    fn world(jira: &FakeJira) -> World {
        let w = world_of(jira, &[("acme/orders", "orders")]);
        *w.now.borrow_mut() = T0.into();
        w
    }

    /// A check where the fake claude answers a one-off turn with `said`; the check's own answer.
    fn check(w: &World, said: &str) -> Value {
        let (answer, args) = (w.log("answer"), w.log("turns"));
        std::fs::write(&answer, said).unwrap();
        let run = w.run(
            &[
                ("FAKE_TTY_ARGS", args.to_str().unwrap()),
                ("FAKE_CLAUDE_ANSWER", answer.to_str().unwrap()),
            ],
            "",
            &["check", "--once", "--json"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
        run.json()
    }

    /// What Errors holds.
    fn errors(w: &World) -> String {
        w.s.prw(&["errors", "--json"]).json()["errors"].to_string()
    }

    /// What a check saw, for a failed assertion: its Jira step, Jira's requests and Errors.
    fn saw(w: &World, jira: &FakeJira, check: &Value) -> String {
        let asked: Vec<String> = jira
            .seen()
            .iter()
            .map(|one| format!("{} {}", one.method, one.path))
            .collect();
        format!(
            "jira: {} · requests: {} · errors: {}",
            check["jira"],
            asked.join(", "),
            errors(w)
        )
    }

    /// The prompts of the one-off turns so far.
    fn turns(w: &World) -> Vec<String> {
        let text = std::fs::read_to_string(w.log("turns")).unwrap_or_default();
        text.lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .filter(|one| one["args"][0] == "-p")
            .filter_map(|one| one["args"][1].as_str().map(String::from))
            .collect()
    }

    fn puts(jira: &FakeJira) -> Vec<(String, Value)> {
        jira.writes()
            .iter()
            .map(|one| (one.path.clone(), serde_json::from_str(&one.body).unwrap()))
            .collect()
    }

    const SAID: &str = r#"Sorted: {"PRJ-11": {"for": "you", "who": "", "after": []},
    "PRJ-12": {"for": "other", "who": "devops", "after": ["PRJ-11", "PRJ-99"]}}"#;

    #[test]
    fn an_untouched_storys_unassigned_subtasks_are_sorted_once_and_yours_is_assigned_with_one_put()
    {
        let jira = jira(
            &[unassigned("PRJ-11"), unassigned("PRJ-12"), ana("PRJ-13")],
            &routes(),
        );
        let w = world(&jira);
        let rules = w.s.state().join("instructions");
        std::fs::create_dir_all(&rules).unwrap();
        std::fs::write(
            rules.join("list.json"),
            r#"{"items": [{"id": 1, "where": "", "kind": "text", "value": "team"}]}"#,
        )
        .unwrap();
        std::fs::write(rules.join("team.md"), "Pipeline subtasks are devops'\n").unwrap();
        check(&w, SAID);
        assert_eq!(
            puts(&jira),
            [(
                "/rest/api/3/issue/PRJ-11/assignee".to_string(),
                json!({"accountId": "me-id"})
            )],
            "one PUT, for the one subtask that is yours"
        );
        let asked = turns(&w);
        assert_eq!(asked.len(), 1);
        assert!(
            asked[0].contains("Pipeline subtasks are devops'"),
            "{}",
            asked[0]
        );
        assert_eq!(
            asked[0].matches("- PRJ-13:").count(),
            1,
            "Ana's subtask is only in the list of all subtasks: {}",
            asked[0]
        );
        assert_eq!(
            row(&w, "PRJ-12")["now"]["text"],
            "For devops",
            "the other one says whose it is"
        );
        check(&w, SAID);
        assert_eq!(turns(&w).len(), 1, "answered once, asked once");
        assert_eq!(puts(&jira).len(), 1, "assigned once");
    }

    #[test]
    fn a_subtask_jira_says_someone_has_by_now_is_not_assigned_and_a_story_with_a_pr_is_not_sorted()
    {
        let taken = r#"{"fields": {"assignee": {"accountId": "ana-id"}}}"#;
        let jira = jira(
            &[unassigned("PRJ-11")],
            &[("GET /rest/api/3/issue/PRJ-11", taken), (ASSIGN, "")],
        );
        let w = world(&jira);
        let said = check(&w, r#"{"PRJ-11": {"for": "you"}}"#);
        assert_eq!(turns(&w).len(), 1, "{}", saw(&w, &jira, &said));
        assert!(puts(&jira).is_empty(), "Jira has someone on it: no write");

        let jira = self::jira(&[unassigned("PRJ-11")], &routes());
        let w = world(&jira);
        github(&w, &[(40, "PRJ-1", "open")]);
        check(&w, r#"{"PRJ-11": {"for": "you"}}"#);
        assert!(turns(&w).is_empty(), "a PR names the story: no turn");
        assert!(puts(&jira).is_empty());
    }

    #[test]
    fn an_answer_that_does_not_read_is_unsure_and_a_failed_write_is_in_errors_and_tried_again() {
        let jira = jira(
            &[unassigned("PRJ-11"), unassigned("PRJ-12")],
            &[(
                "GET /rest/api/3/issue/PRJ-11",
                r#"{"fields": {"assignee": null}}"#,
            )],
        );
        let w = world(&jira);
        check(
            &w,
            r#"{"PRJ-11": {"for": "you"}, "PRJ-12": {"for": "maybe"}}"#,
        );
        assert_eq!(
            row(&w, "PRJ-12")["now"]["text"],
            "Unsure if yours: assign it in Jira if it is"
        );
        let errors = errors(&w);
        assert!(
            errors.contains("My tickets' sorting of a story's subtasks failed"),
            "{errors}"
        );
        check(&w, "");
        assert_eq!(
            puts(&jira).len(),
            2,
            "the failed PUT is tried again at the next read, and the answer is not asked again"
        );
        assert_eq!(turns(&w).len(), 1);
    }

    #[test]
    fn the_sorting_turn_starts_claude_with_telemetry_off() {
        let jira = jira(&[unassigned("PRJ-11")], &routes());
        let w = world(&jira);
        check(&w, SAID);
        assert!(!turns(&w).is_empty(), "a turn was asked");
        assert!(common::quiet_starts(&w.s) >= 1);
    }
}

mod tickets_error_words {
    #[test]
    fn the_tickets_errors_keep_their_words() {
        use prw_tickets::{AsksError, Error, FirstPrError, InstructionsError, WorkError};
        let said = |error: Error| error.to_string();
        assert_eq!(
            said(Error::from(rusqlite::Error::InvalidQuery)),
            format!("pr-watch.db: {}", rusqlite::Error::InvalidQuery)
        );
        assert_eq!(
            said(Error::Io {
                step: "the prw program is not found",
                why: std::io::Error::other("gone")
            }),
            "the prw program is not found: gone"
        );
        let broken_json = serde_json::from_str::<serde_json::Value>("{").unwrap_err();
        assert_eq!(
            said(Error::Json {
                step: "the list is not read",
                why: broken_json
            }),
            format!(
                "the list is not read: {}",
                serde_json::from_str::<serde_json::Value>("{").unwrap_err()
            )
        );
        assert_eq!(
            said(Error::from(prw_core::GithubError::NoGh)),
            "gh is not installed: PR Watch reads GitHub through it"
        );
        assert_eq!(said(Error::from(prw_core::wire::refused("kept"))), "kept");
        assert_eq!(
            said(Error::from(FirstPrError::from(
                prw_core::git::Failed::Said("git said".into())
            ))),
            "git said"
        );
        assert_eq!(
            said(Error::from(FirstPrError::Git("clone said".into()))),
            "clone said"
        );
        assert_eq!(
            said(Error::from(FirstPrError::TryAgain(
                prw_core::GithubError::NoGh
            ))),
            "gh is not installed: PR Watch reads GitHub through it: say the word again"
        );
        assert_eq!(
            said(Error::from(
                "nope".parse::<prw_core::prkey::PrKey>().unwrap_err()
            )),
            "nope is not a PR (repo#number)"
        );
        assert_eq!(
            said(Error::Github(prw_core::GithubError::Gh(
                "the core said".into()
            ))),
            "the core said"
        );
        assert_eq!(said(Error::Stale), prw_tickets::STALE);
        assert_eq!(said(Error::NoJiraKey("x".into())), "x is no Jira key");
        assert_eq!(
            said(Error::from(InstructionsError::NotYourRepo("r".into()))),
            "r is not one of your repos"
        );
        assert_eq!(
            said(Error::from(InstructionsError::NoSkill("s".into()))),
            "No installed skill named s"
        );
        assert_eq!(
            said(Error::from(InstructionsError::NotWritten {
                path: "/some/file".into(),
                why: std::io::Error::other("no room"),
            })),
            "/some/file cannot be written: no room"
        );
        assert_eq!(
            said(Error::from(WorkError::NotMade {
                folder: "/some/folder".into(),
                why: std::io::Error::other("no room"),
            })),
            "/some/folder cannot be made: no room"
        );
        assert_eq!(
            said(Error::NotAmongYours("ABC-1".into())),
            "ABC-1 is not among your tickets: the check reads Jira"
        );
        assert_eq!(
            said(Error::NoSessionWorks("ABC-1".into())),
            "no session of PR Watch works on ABC-1"
        );
        assert_eq!(
            said(Error::NoQuestion {
                key: "ABC-1".into(),
                id: "q1".into()
            }),
            "ABC-1 has no question q1"
        );
        assert_eq!(
            said(Error::AnswerLength),
            "An answer is 1 to 20000 characters"
        );
        assert_eq!(AsksError::NoAsk("a1".into()).to_string(), "no ask a1 waits");
        assert_eq!(said(Error::Usage("usage: prw ask")), "usage: prw ask");
        assert_eq!(said(Error::Refused("a sentence".into())), "a sentence");
        assert_eq!(String::from(Error::Stale), prw_tickets::STALE);
    }
}

mod tickets_reopen {
    //! A ticket Jira reopened after its PR merged, end to end: the check moves a done ticket whose Jira status left the
    //! delivered categories back to Plan, where its row shows Start and no session starts by itself. Its fix PR opens on
    //! the `-fix` branch. In its own Ticket chat, on your ask,
    //! `prw ticket-reopen` moves a done ticket to Reopened in Jira and `prw ticket-start` starts its fix session.
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::chatworld::{open_started, serve_at};
    use common::ghworld::answer;
    use common::gitworld::git;
    use common::jiraworld::{base, issue, page, start, SEARCH};
    use common::ticketworld::{check, github, kept, post, row, say, serve, world_of, CHECKS, T0};
    use common::{gitworld, wait, World};
    use serde_json::{json, Value};
    use testkit::FakeJira;

    const KEY: &str = "PRJ-2";
    const CLOSED: (&str, &str) = ("Closed", "done");
    const REOPENED: (&str, &str) = ("Reopened", "new");
    const MORE: &str = "2026-11-02T09:02:00Z";
    /// The fake GitHub gives PR #167, the one that merged, the head branch `feature/x-167`.
    const FIX_BRANCH: &str = "feature/x-167-fix";

    fn story(status: (&str, &str)) -> Value {
        issue(KEY, "Add the thing", "Story", status, Some("active"))
    }

    fn plan_id() -> &'static str {
        session_id(Kind::Plan, KEY, "orders", "")
    }

    /// A Jira that shows PRJ-2 as `first` at the first check and as `then` at every check after it; it answers the ticket's
    /// status and offers Closed to Reopened.
    fn jira_going(first: (&str, &str), then: (&str, &str)) -> FakeJira {
        jira_steps(&[first], then)
    }

    /// A Jira that shows PRJ-2 as each of `firsts` at the checks in turn, then as `then` at every check after them.
    fn jira_steps(firsts: &[(&str, &str)], then: (&str, &str)) -> FakeJira {
        let (first, after) = (firsts[0], story(then));
        let mut routes = base(&[]);
        routes.retain(|(route, _)| route != SEARCH);
        for one in firsts {
            routes.push((SEARCH.into(), page(&[story(*one)])));
        }
        for _ in 0..CHECKS {
            routes.push((SEARCH.into(), page(std::slice::from_ref(&after))));
        }
        routes.extend([
            (
                format!("GET /rest/api/3/issue/{KEY}?fields=status,issuetype,project"),
                json!({"fields": {"status": {"name": first.0, "statusCategory": {"key": first.1}},
                    "issuetype": {"name": "Story"}, "project": {"key": "PRJ"}}})
                .to_string(),
            ),
            (
                format!("GET /rest/api/3/issue/{KEY}?fields=status"),
                json!({"fields": {"status": {"name": first.0}}}).to_string(),
            ),
            (
                format!("GET /rest/api/3/issue/{KEY}/transitions"),
                json!({"transitions": [{"id": "31", "name": "Reopen",
                    "to": {"name": "Reopened", "statusCategory": {"key": "new"}}}]})
                .to_string(),
            ),
            (
                format!("POST /rest/api/3/issue/{KEY}/transitions"),
                String::new(),
            ),
        ]);
        start(&routes)
    }

    /// PRJ-2 with a merged PR #167 at the step PR.
    fn merged(jira: &FakeJira) -> (World, gitworld::Remote) {
        let w = world_of(jira, &[("acme/orders", "orders")]);
        let remote = gitworld::remote(&w.s);
        github(&w, &[(167, KEY, "merged")]);
        for event in ["plan", "written", "build_it", "test", "pr_opened"] {
            let by = if event == "build_it" {
                "you"
            } else {
                "session:t"
            };
            let run = w.run(&[], "", &["state", "move", "step", KEY, event, "--by", by]);
            assert_eq!(run.code, 0, "{event}: {}", run.err);
        }
        (w, remote)
    }

    fn work_branch(w: &World) -> String {
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        let text: String = db
            .query_row(
                "SELECT value FROM serve WHERE name = ?1",
                [format!("note:ticket-work:{KEY}")],
                |one| one.get(0),
            )
            .unwrap();
        serde_json::from_str::<Value>(&text).unwrap()["branch"]
            .as_str()
            .unwrap_or("")
            .to_string()
    }

    fn plan_sessions(w: &World) -> usize {
        w.sessions()
            .iter()
            .filter(|one| one["kind"] == "plan")
            .count()
    }

    #[test]
    fn a_done_ticket_reopened_in_jira_goes_back_to_plan_with_start() {
        let jira = jira_going(CLOSED, REOPENED);
        let (w, _remote) = merged(&jira);
        check(&w, T0);
        assert_eq!(kept(&w, KEY)["state"], "done");
        check(&w, MORE);
        let plan = kept(&w, KEY);
        assert_eq!(plan["state"], "plan");
        assert!(
            plan["why"]
                .as_str()
                .unwrap_or("")
                .contains("Jira says Reopened: back to Plan"),
            "{plan}"
        );
        assert_eq!(row(&w, KEY)["button"]["label"], "Start");
        assert_eq!(plan_sessions(&w), 0, "no session starts by itself");
        assert_eq!(work_branch(&w), FIX_BRANCH);
    }

    #[test]
    fn a_claimed_done_ticket_that_jira_reopens_still_goes_back_to_plan() {
        let jira = jira_going(CLOSED, REOPENED);
        let (w, _remote) = merged(&jira);
        check(&w, T0);
        let claimed = w.run(&[("PR_WATCH_BY", "the board")], "", &["claim-ticket", KEY]);
        assert_eq!(claimed.code, 0, "{}", claimed.err);
        assert_eq!(kept(&w, KEY)["state"], "done", "a claim leaves it done");
        check(&w, MORE);
        assert_eq!(kept(&w, KEY)["state"], "plan");
        assert_eq!(plan_sessions(&w), 0, "no plan starts on a claimed ticket");
    }

    #[test]
    fn a_reopened_ticket_that_jira_closes_again_before_start_goes_back_to_done() {
        let jira = jira_steps(&[CLOSED, REOPENED], CLOSED);
        let (w, _remote) = merged(&jira);
        check(&w, T0);
        check(&w, MORE);
        assert_eq!(kept(&w, KEY)["state"], "plan");
        check(&w, "2026-11-02T09:03:00Z");
        assert_eq!(kept(&w, KEY)["state"], "done");
    }

    #[test]
    fn a_done_ticket_still_closed_in_jira_stays_done() {
        let jira = jira_going(CLOSED, CLOSED);
        let (w, _remote) = merged(&jira);
        check(&w, T0);
        check(&w, MORE);
        assert_eq!(kept(&w, KEY)["state"], "done");
        assert_eq!(row(&w, KEY)["button"], Value::Null);
    }

    #[test]
    fn start_on_a_reopened_ticket_opens_its_pr_on_the_fix_branch() {
        let jira = jira_going(CLOSED, REOPENED);
        let (w, remote) = merged(&jira);
        check(&w, T0);
        check(&w, MORE);
        let server = serve(&w, "fix");
        let started = post(&server, "/api/tickets/start", &json!({"key": KEY}));
        assert_eq!(started["ok"], true, "{started}");
        assert!(wait(|| w.session(plan_id()).is_some()), "its plan session");
        server.stop();
        let me = (plan_id(), "fix");
        assert_eq!(say(&w, me, &["step", KEY, "planned"]).code, 0);
        let built = w.run(
            &[],
            "",
            &["state", "move", "step", KEY, "build_it", "--by", "you"],
        );
        assert_eq!(built.code, 0, "{}", built.err);
        assert_eq!(say(&w, me, &["step", KEY, "test"]).code, 0);

        let work = w.s.state().join("tickets").join(KEY);
        std::fs::create_dir_all(&work).unwrap();
        std::fs::write(
            work.join("plan.md"),
            "# PRJ-2\n\nRepo: orders\nBase: main, nothing\n",
        )
        .unwrap();
        let folder = w.s.state().join("checkouts/tickets/orders-PRJ-2");
        std::fs::write(folder.join("fix.txt"), "the fix\n").unwrap();
        git(&w.s, &folder, &["add", "fix.txt"]);
        let (message, body) = (work.join("commit.md"), work.join("description.md"));
        std::fs::write(&message, "Fix the thing\n\nWhy: reopened.\n").unwrap();
        std::fs::write(&body, "What: the fix.\nWhy: PRJ-2.\n").unwrap();
        let url = "https://github.com/acme/orders/pull/168";
        w.s.world(
            &json!({"answers": [answer(&["pr", "create"], &[], format!("{url}\n"))]}).to_string(),
        );
        let opened = say(
            &w,
            me,
            &[
                "pr-staged",
                KEY,
                "--title",
                "Fix the thing",
                "--message-file",
                message.to_str().unwrap(),
                "--body-file",
                body.to_str().unwrap(),
            ],
        );
        assert_eq!(opened.code, 0, "{}", opened.err);
        assert_eq!(remote.commits_over(&w.s, "main", FIX_BRANCH), 1);
        let made: Vec<Vec<String>> =
            w.s.gh_calls()
                .into_iter()
                .filter(|call| call.starts_with(&["pr".to_string(), "create".to_string()]))
                .collect();
        let head = made[0].iter().position(|arg| arg == "--head").unwrap();
        assert_eq!(made[0][head + 1], FIX_BRANCH);
    }

    #[test]
    fn a_fix_plan_takes_changes_and_a_stopped_fix_resumes() {
        let jira = jira_going(CLOSED, REOPENED);
        let (w, _remote) = merged(&jira);
        check(&w, T0);
        check(&w, MORE);
        let server = serve(&w, "fix");
        let started = post(&server, "/api/tickets/start", &json!({"key": KEY}));
        assert_eq!(started["ok"], true, "{started}");
        assert!(wait(|| w.session(plan_id()).is_some()), "its plan session");
        server.stop();
        let step = |event: &str, by: &str| {
            w.run(&[], "", &["state", "move", "step", KEY, event, "--by", by])
        };
        assert_eq!(step("written", "session:t").code, 0);
        // the merged PR is no one on the ticket: the plan takes changes, a stopped fix resumes
        let changes = step("changes", "session:t");
        assert_eq!(changes.code, 0, "{}", changes.err);
        assert_eq!(step("stop", "you").code, 0);
        let resumed = step("resume", "you");
        assert_eq!(resumed.code, 0, "{}", resumed.err);
    }

    #[test]
    fn ticket_reopen_moves_a_closed_ticket_to_reopened() {
        let jira = jira_going(CLOSED, CLOSED);
        let (w, _remote) = merged(&jira);
        check(&w, T0);
        let server = serve_at(&w, "chat", MORE);
        let id = open_started(&server, "Ticket", json!({"key": KEY}));
        let other = open_started(&server, "Ticket", json!({"key": "PRJ-9"}));
        let (mine, theirs) = (
            session_id(Kind::Chat, &id, "", ""),
            session_id(Kind::Chat, &other, "", ""),
        );
        assert!(wait(
            || w.session(mine).is_some() && w.session(theirs).is_some()
        ));
        server.stop();

        let refused = say(&w, (theirs, "chat"), &["ticket-reopen", KEY]);
        assert_ne!(refused.code, 0, "{}", refused.out);
        assert!(refused.err.contains("Ticket chat"), "{}", refused.err);
        assert!(jira.writes().is_empty());

        let said = say(&w, (mine, "chat"), &["ticket-reopen", KEY]);
        assert_eq!(said.code, 0, "{}", said.err);
        assert!(said.out.contains("Moved to Reopened"), "{}", said.out);
        let writes = jira.writes();
        assert_eq!(writes.len(), 1, "{writes:?}");
        assert!(
            writes[0].path.ends_with("/PRJ-2/transitions"),
            "{:?}",
            writes[0].path
        );
        assert!(writes[0].body.contains("31"), "{}", writes[0].body);
    }

    #[test]
    fn a_ticket_chat_moves_its_own_ticket_on_ask_and_writes_nothing_unasked() {
        let jira = jira_going(CLOSED, CLOSED);
        let (w, _remote) = merged(&jira);
        check(&w, T0);
        let server = serve_at(&w, "chat", MORE);
        let id = open_started(&server, "Ticket", json!({"key": KEY}));
        let other = open_started(&server, "Ticket", json!({"key": "PRJ-9"}));
        let (mine, theirs) = (
            session_id(Kind::Chat, &id, "", ""),
            session_id(Kind::Chat, &other, "", ""),
        );
        assert!(wait(
            || w.session(mine).is_some() && w.session(theirs).is_some()
        ));
        let said = say(&w, (mine, "chat"), &["chat", &id, "say", "Done"]);
        assert_eq!(said.code, 0, "{}", said.err);
        server.stop();

        let keys = |session: &str| {
            std::fs::read_to_string(w.s.state().join("sessions").join(format!("{session}.keys")))
        };
        assert_eq!(keys(mine).as_deref().ok(), Some("PRJ-2\n"));
        assert_eq!(keys(theirs).as_deref().ok(), Some("PRJ-9\n"));
        let reads_keys = w.launches("chat", 2).iter().any(|launch| {
            let args = launch["args"].as_array().unwrap();
            let at = args.iter().position(|arg| arg == "--settings").unwrap();
            args[at + 1]
                .as_str()
                .unwrap()
                .contains(&format!("{mine}.keys"))
        });
        assert!(reads_keys, "the guard reads the chat's keys file");

        assert!(
            jira.writes().is_empty(),
            "a chat that was not asked writes nothing"
        );

        let moves = say(&w, (mine, "chat"), &["jira", "transition", KEY]);
        assert_eq!(moves.code, 0, "{}", moves.err);
        assert!(moves.out.contains("31"), "{}", moves.out);
        assert!(jira.writes().is_empty(), "the moves are read, not made");

        let moved = say(&w, (mine, "chat"), &["jira", "transition", KEY, "31"]);
        assert_eq!(moved.code, 0, "{}", moved.err);
        let writes = jira.writes();
        assert_eq!(writes.len(), 1, "{writes:?}");
        assert!(
            writes[0].path.ends_with("/PRJ-2/transitions"),
            "{:?}",
            writes[0].path
        );
        assert!(writes[0].body.contains("31"), "{}", writes[0].body);
    }

    #[test]
    fn ticket_start_starts_the_fix_on_a_done_ticket() {
        let jira = jira_going(CLOSED, CLOSED);
        let (w, _remote) = merged(&jira);
        check(&w, T0);
        assert_eq!(kept(&w, KEY)["state"], "done");
        let server = serve_at(&w, "chat", MORE);
        let id = open_started(&server, "Ticket", json!({"key": KEY}));
        let mine = session_id(Kind::Chat, &id, "", "");
        assert!(wait(|| w.session(mine).is_some()));
        server.stop();

        // an open PR of yours is on it: refused, and the ticket stays done
        github(&w, &[(167, KEY, "merged"), (168, KEY, "open")]);
        check(&w, "2026-11-02T09:03:00Z");
        let refused = say(&w, (mine, "chat"), &["ticket-start", KEY]);
        assert_ne!(refused.code, 0, "{}", refused.out);
        assert_eq!(kept(&w, KEY)["state"], "done");

        github(&w, &[(167, KEY, "merged"), (168, KEY, "closed")]);
        check(&w, "2026-11-02T09:04:00Z");
        let said = say(&w, (mine, "chat"), &["ticket-start", KEY]);
        assert_eq!(said.code, 0, "{}", said.err);
        assert_eq!(kept(&w, KEY)["state"], "plan");
        assert!(wait(|| w.session(plan_id()).is_some()), "its plan session");
        assert_eq!(work_branch(&w), FIX_BRANCH);
        // Jira still says Closed: the next check leaves the fix at Plan
        check(&w, "2026-11-02T09:05:00Z");
        assert_eq!(kept(&w, KEY)["state"], "plan");
    }

    /// PRJ-2 in Plan with no PR of yours at all, as a ticket Jira closed (Won't Do) leaves it.
    fn bare(jira: &FakeJira) -> (World, gitworld::Remote) {
        let w = world_of(jira, &[("acme/orders", "orders")]);
        let remote = gitworld::remote(&w.s);
        github(&w, &[]);
        let run = w.run(
            &[],
            "",
            &["state", "move", "step", KEY, "plan", "--by", "session:t"],
        );
        assert_eq!(run.code, 0, "{}", run.err);
        (w, remote)
    }

    #[test]
    fn a_done_ticket_with_no_pr_reopened_in_jira_waits_for_start() {
        let jira = jira_going(CLOSED, REOPENED);
        let (w, _remote) = bare(&jira);
        check(&w, T0);
        assert_eq!(kept(&w, KEY)["state"], "done");
        check(&w, MORE);
        assert_eq!(kept(&w, KEY)["state"], "plan");
        assert_eq!(row(&w, KEY)["button"]["label"], "Start");
        assert_eq!(work_branch(&w), "PRJ-2-fix");
        let server = serve(&w, "start");
        let started = post(&server, "/api/tickets/start", &json!({"key": KEY}));
        assert_eq!(started["ok"], true, "{started}");
        assert!(wait(|| w.session(plan_id()).is_some()), "its plan session");
        server.stop();
    }

    #[test]
    fn a_closed_unmerged_pr_still_holds_a_plan_session() {
        let jira = jira_going(CLOSED, CLOSED);
        let w = world_of(&jira, &[("acme/orders", "orders")]);
        github(&w, &[(170, KEY, "closed")]);
        check(&w, T0);
        let run = w.run(
            &[],
            "",
            &["state", "move", "step", KEY, "plan", "--by", "session:t"],
        );
        assert_ne!(run.code, 0, "{}", run.out);
        assert!(run.err.contains("on it by hand"), "{}", run.err);
    }
}

mod tickets_new_comment {
    //! A new Jira comment by someone else on a ticket of yours, end to end: the row turns amber with the comment's link
    //! (open and done tickets alike) until you answer, press the link or open the ticket's Chat; a ticket's comments are
    //! read only when its `updated` moved; the row reminds once after the hours; no check starts a session for it.
    use crate::common;
    use common::chatworld::{open, serve_at, thread};
    use common::jiraworld::{base, issue, page, start, SEARCH};
    use common::ticketworld::{check, github, post, row, world_of, CHECKS, T0};
    use common::World;
    use serde_json::{json, Value};
    use testkit::FakeJira;

    const KEY: &str = "PRJ-2";
    const DONE: &str = "PRJ-3";
    const T1: &str = "2026-11-02T09:10:00Z";
    const T2: &str = "2026-11-02T10:00:00Z";
    const T3: &str = "2026-11-02T10:30:00Z";
    const AT_0905: &str = "2026-11-02T09:05:00.000+0000";
    const AT_0930: &str = "2026-11-02T09:30:00.000+0000";
    const AT_1015: &str = "2026-11-02T10:15:00.000+0000";

    /// `key` of yours, open (or Closed), whose Jira `updated` is `updated`.
    fn ticket(key: &str, closed: bool, updated: &str) -> Value {
        let status = if closed {
            ("Closed", "done")
        } else {
            ("In Progress", "indeterminate")
        };
        let mut one = issue(key, "Add the thing", "Story", status, Some("active"));
        one["fields"]["updated"] = json!(updated);
        one
    }

    fn doc(text: &str) -> Value {
        json!({"type": "doc", "version": 1, "content": [{"type": "paragraph",
            "content": [{"type": "text", "text": text}]}]})
    }

    fn comment(id: &str, (account, name): (&str, &str), at: &str, body: Value) -> Value {
        json!({"id": id, "created": at, "author": {"accountId": account, "displayName": name}, "body": body})
    }

    fn ana(id: &str, at: &str) -> Value {
        comment(
            id,
            ("ana-id", "Ana Lopes"),
            at,
            doc("Please look at the null case"),
        )
    }

    fn mine(id: &str, at: &str) -> Value {
        comment(id, ("me-id", "Me"), at, doc("Fixed, thanks"))
    }

    /// A Jira that shows `pages` at the checks in turn (the last one at every check after), and answers each key's
    /// comments with the lists in turn.
    fn jira(pages: &[Vec<Value>], comments: &[(&str, Vec<Value>)]) -> FakeJira {
        let mut routes = base(&[]);
        routes.retain(|(route, _)| route != SEARCH);
        let last = pages.last().expect("a page");
        for one in pages.iter().chain(std::iter::repeat_n(last, CHECKS)) {
            routes.extend([(SEARCH.into(), page(one)), (SEARCH.into(), page(&[]))]);
        }
        for (key, found) in comments {
            routes.push((
                format!("GET /rest/api/3/issue/{key}/comment"),
                json!({"comments": found, "total": found.len()}).to_string(),
            ));
        }
        start(&routes)
    }

    fn world(jira: &FakeJira) -> World {
        let w = world_of(jira, &[("acme/orders", "orders")]);
        github(&w, &[]);
        w
    }

    /// The Jira world of one open ticket whose `updated` moves with each of `updates` and whose comments are `lists`.
    fn one_ticket(updates: &[&str], lists: Vec<Vec<Value>>) -> FakeJira {
        let pages: Vec<Vec<Value>> = updates
            .iter()
            .map(|at| vec![ticket(KEY, false, at)])
            .collect();
        let routes: Vec<(&str, Vec<Value>)> = lists.into_iter().map(|list| (KEY, list)).collect();
        jira(&pages, &routes)
    }

    fn comment_reads(jira: &FakeJira) -> usize {
        jira.seen()
            .iter()
            .filter(|one| one.method == "GET" && one.path.contains("/comment"))
            .count()
    }

    /// The row's comment line, apart from its `now` line.
    fn now_of(w: &World, key: &str) -> Value {
        row(w, key)["comment"].clone()
    }

    fn amber(w: &World, key: &str) -> bool {
        now_of(w, key)["kind"] == "comment"
    }

    fn put_note(w: &World, name: &str, key: &str) {
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        db.execute(
            "INSERT OR REPLACE INTO serve (name, value) VALUES (?1, '1')",
            [format!("note:{name}:{key}")],
        )
        .unwrap();
    }

    #[test]
    fn someone_elses_comment_turns_the_row_amber_done_ones_too() {
        let pages = [
            vec![ticket(KEY, false, "u1"), ticket(DONE, true, "u1")],
            vec![ticket(KEY, false, "u2"), ticket(DONE, true, "u2")],
        ];
        let jira = jira(
            &pages,
            &[
                (KEY, vec![ana("11", AT_0905)]),
                (DONE, vec![ana("21", AT_0905)]),
            ],
        );
        let w = world(&jira);
        check(&w, T0);
        assert!(
            !amber(&w, KEY) && !amber(&w, DONE),
            "the first sight keeps a print only"
        );
        assert_eq!(
            comment_reads(&jira),
            0,
            "nothing was read at the first sight"
        );
        check(&w, T1);
        for (key, id) in [(KEY, "11"), (DONE, "21")] {
            let now = now_of(&w, key);
            assert_eq!(now["kind"], "comment", "{key}: {now}");
            assert_eq!(now["text"], "Ana Lopes commented");
            let href = now["href"].as_str().unwrap_or("");
            assert!(
                href.ends_with(&format!("/browse/{key}?focusedCommentId={id}")),
                "{href}"
            );
        }
        let reads = comment_reads(&jira);
        check(&w, T2);
        assert!(amber(&w, KEY));
        assert_eq!(
            comment_reads(&jira),
            reads,
            "the same `updated` reads nothing"
        );
    }

    #[test]
    fn a_mention_says_asks_you() {
        let ask = comment(
            "12",
            ("ana-id", "Ana Lopes"),
            AT_0905,
            json!({"type": "doc", "version": 1, "content": [{"type": "paragraph", "content": [
                {"type": "mention", "attrs": {"id": "me-id", "text": "@Me"}},
                {"type": "text", "text": " can you take this?"}]}]}),
        );
        let jira = one_ticket(&["u1", "u2"], vec![vec![ask]]);
        let w = world(&jira);
        check(&w, T0);
        check(&w, T1);
        assert_eq!(now_of(&w, KEY)["text"], "Ana Lopes asks you");
    }

    #[test]
    fn your_own_and_pr_watchs_comments_never_count() {
        let status = comment(
            "31",
            ("me-id", "Me"),
            AT_0905,
            json!({"type": "doc", "version": 1, "content": [{"type": "heading", "attrs": {"level": 4},
                "content": [{"type": "text", "text": "Status"}]}]}),
        );
        let recorded = ana("33", AT_0905);
        let jira = one_ticket(
            &["u1", "u2"],
            vec![vec![mine("32", AT_0905), status, recorded]],
        );
        let w = world(&jira);
        check(&w, T0);
        put_note(&w, "jira-own", &format!("{KEY} 33"));
        check(&w, T1);
        assert!(comment_reads(&jira) > 0, "the comments were read");
        assert!(!amber(&w, KEY), "{}", now_of(&w, KEY));
    }

    #[test]
    fn a_comment_before_first_sight_never_counts() {
        let jira = one_ticket(
            &["u1", "u2"],
            vec![vec![ana("11", "2026-11-02T08:00:00.000+0000")]],
        );
        let w = world(&jira);
        check(&w, T0);
        check(&w, T1);
        assert!(comment_reads(&jira) > 0);
        assert!(!amber(&w, KEY));
    }

    #[test]
    fn your_newer_comment_clears_it_and_a_status_move_does_not() {
        let theirs = vec![ana("11", AT_0905)];
        let answered = vec![ana("11", AT_0905), mine("12", AT_0930)];
        let jira = one_ticket(
            &["u1", "u2", "u3", "u4"],
            vec![theirs.clone(), theirs, answered],
        );
        let w = world(&jira);
        check(&w, T0);
        check(&w, T1);
        assert!(amber(&w, KEY));
        check(&w, T2);
        assert!(
            amber(&w, KEY),
            "a move of the ticket with no new comment keeps it"
        );
        check(&w, T3);
        assert!(!amber(&w, KEY), "your newer comment answers it");
        let states = w
            .run(&[], "", &["state", "list", "comment", "--json"])
            .json();
        assert_eq!(states["states"][0]["state"], "seen", "{states}");
    }

    #[test]
    fn only_a_changed_updated_reads_comments() {
        let all = |moved: Option<usize>| -> Vec<Value> {
            (0..20)
                .map(|n| {
                    let at = if Some(n) == moved { "moved" } else { "same" };
                    ticket(&format!("PRJ-{}", 100 + n), false, at)
                })
                .collect()
        };
        let pages = [all(None), all(Some(7)), all(Some(7))];
        let jira = jira(&pages, &[("PRJ-107", vec![ana("11", AT_0905)])]);
        let w = world(&jira);
        check(&w, T0);
        assert_eq!(comment_reads(&jira), 0, "no ticket changed");
        check(&w, T1);
        assert_eq!(comment_reads(&jira), 1, "one ticket's `updated` moved");
        check(&w, T2);
        assert_eq!(comment_reads(&jira), 1, "none moved since");
    }

    #[test]
    fn the_link_press_clears_it_and_a_newer_comment_brings_it_back() {
        let first = vec![ana("11", AT_0905)];
        let newer = vec![ana("11", AT_0905), ana("13", AT_1015)];
        let jira = one_ticket(&["u1", "u2", "u3", "u4"], vec![first.clone(), first, newer]);
        let w = world(&jira);
        check(&w, T0);
        check(&w, T1);
        assert!(amber(&w, KEY));
        let server = serve_at(&w, "seen", T1);
        let pressed = post(&server, "/api/tickets/comment-seen", &json!({"key": KEY}));
        assert_eq!(pressed["ok"], true, "{pressed}");
        server.stop();
        assert!(!amber(&w, KEY), "the press clears it");
        check(&w, T2);
        assert!(!amber(&w, KEY), "the same comment does not come back");
        check(&w, T3);
        assert!(amber(&w, KEY), "a newer comment does");
    }

    #[test]
    fn a_new_comment_leaves_the_rows_own_line_as_it_is() {
        let jira = one_ticket(&["u1", "u2"], vec![vec![ana("11", AT_0905)]]);
        let w = world(&jira);
        github(&w, &[(167, KEY, "open")]);
        check(&w, T0);
        let before = row(&w, KEY)["now"].clone();
        assert_eq!(before["kind"], "pr", "{before}");
        check(&w, T1);
        assert!(amber(&w, KEY));
        let after = row(&w, KEY)["now"].clone();
        assert_eq!(after["kind"], "pr", "the PR line stays: {after}");
        assert_eq!(after["href"], before["href"]);
    }

    #[test]
    fn a_new_comment_of_a_ticket_that_left_your_read_is_cleared() {
        let pages = [
            vec![ticket(KEY, false, "u1")],
            vec![ticket(KEY, false, "u2")],
            vec![ticket("PRJ-9", false, "u1")],
        ];
        let jira = jira(&pages, &[(KEY, vec![ana("11", AT_0905)])]);
        let w = world(&jira);
        check(&w, T0);
        check(&w, T1);
        assert!(amber(&w, KEY));
        check(&w, T2);
        let states = w
            .run(&[], "", &["state", "list", "comment", "--json"])
            .json();
        assert_eq!(states["states"][0]["state"], "seen", "{states}");
    }

    /// A check at `now` whose notices go to `notes`.
    fn check_noting(w: &World, now: &str, notes: &str) {
        *w.now.borrow_mut() = now.into();
        let run = w.run(&[("PRW_NOTIFY_LOG", notes)], "", &["check", "--once"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn told(notes: &str) -> usize {
        std::fs::read_to_string(notes)
            .unwrap_or_default()
            .lines()
            .count()
    }

    #[test]
    fn it_reminds_once_after_the_hours() {
        let jira = one_ticket(&["u1", "u2"], vec![vec![ana("11", AT_0905)]]);
        let w = world(&jira);
        let notes = w.s.home().join("notices.log");
        let notes = notes.to_str().unwrap();
        check_noting(&w, T0, notes);
        check_noting(&w, T1, notes);
        check_noting(&w, "2026-11-02T12:30:00Z", notes);
        assert_eq!(told(notes), 0, "waited 3 h 20 min of 4 h");
        check_noting(&w, "2026-11-02T13:30:00Z", notes);
        assert_eq!(told(notes), 1);
        assert!(std::fs::read_to_string(notes).unwrap().contains(KEY));
        check_noting(&w, "2026-11-02T14:30:00Z", notes);
        assert_eq!(told(notes), 1, "once");
        assert!(now_of(&w, KEY)["reminded"]
            .as_str()
            .is_some_and(|at| at.starts_with("reminded ")));
    }

    #[test]
    fn a_comment_cleared_sooner_never_reminds() {
        let first = vec![ana("11", AT_0905)];
        let answered = vec![ana("11", AT_0905), mine("12", AT_0930)];
        let jira = one_ticket(&["u1", "u2", "u3"], vec![first, answered]);
        let w = world(&jira);
        let notes = w.s.home().join("notices.log");
        let notes = notes.to_str().unwrap();
        check_noting(&w, T0, notes);
        check_noting(&w, T1, notes);
        check_noting(&w, T2, notes);
        assert!(!amber(&w, KEY), "answered");
        check_noting(&w, "2026-11-02T14:30:00Z", notes);
        assert_eq!(told(notes), 0);
    }

    #[test]
    fn the_ticket_chat_names_the_comment_and_sees_it() {
        let jira = one_ticket(&["u1", "u2"], vec![vec![ana("11", AT_0905)]]);
        let w = world(&jira);
        check(&w, T0);
        check(&w, T1);
        assert!(amber(&w, KEY));
        let server = serve_at(&w, "chat", T1);
        let id = open(&server, "Ticket", json!({"key": KEY}));
        let told: Vec<Value> = thread(&server, &id)
            .into_iter()
            .filter(|one| one["fields"]["from"] == "Jira")
            .collect();
        assert_eq!(told.len(), 1, "{told:?}");
        let text = told[0]["text"].as_str().unwrap_or("");
        assert!(
            text.contains(&format!("Ana Lopes commented on {KEY} at ")),
            "{text}"
        );
        assert!(text.contains("Please look at the null case"), "{text}");
        assert!(
            text.contains(&format!("{KEY}?focusedCommentId=11")),
            "{text}"
        );
        assert_eq!(told[0]["fields"]["comment"], "11");
        assert_eq!(open(&server, "Ticket", json!({"key": KEY})), id);
        let again = thread(&server, &id)
            .iter()
            .filter(|one| one["fields"]["from"] == "Jira")
            .count();
        assert_eq!(again, 1, "seen once");
        server.stop();
        assert!(!amber(&w, KEY), "opening the chat clears it");
    }

    #[test]
    fn no_check_starts_a_session_for_a_comment() {
        let jira = one_ticket(&["u1", "u2"], vec![vec![ana("11", AT_0905)]]);
        let w = world(&jira);
        check(&w, T0);
        check(&w, T1);
        assert!(amber(&w, KEY));
        assert!(w.sessions().is_empty(), "no session");
        let db = rusqlite::Connection::open(w.s.state().join("pr-watch.db")).unwrap();
        let chats: i64 = db
            .query_row("SELECT COUNT(*) FROM chats", [], |one| one.get(0))
            .unwrap();
        assert_eq!(chats, 0, "no chat");
    }
}

mod tickets_merged_lines {
    //! A subtask's last PR merging takes the lines that name it off its story's Waiting on and Not changed, in one edit
    //! PR Watch makes itself, once; the table, Status and every other line stay.
    use crate::common;

    use common::ghworld::{node, open_prs};
    use common::jiraworld::{base, check, issue, page, start, SEARCH};
    use common::PRW;
    use serde_json::{json, Value};
    use testkit::{FakeJira, Sandbox};

    const COMMENTS: &str =
        "GET /rest/api/3/issue/PRJ-1/comment?startAt=0&maxResults=100&orderBy=-created";
    const PUT: &str = "PUT /rest/api/3/issue/PRJ-1/comment/5";

    fn block(kind: &str, text: &str) -> Value {
        json!({"type": kind, "content": [{"type": "text", "text": text}]})
    }

    fn list(items: &[&str]) -> Value {
        let item = |text: &&str| json!({"type": "listItem", "content": [block("paragraph", text)]});
        json!({"type": "bulletList", "content": items.iter().map(item).collect::<Vec<_>>()})
    }

    /// The story's status comment: Waiting on and Not changed hold `waiting` and `kept`.
    fn content(waiting: &[&str], kept: &[&str]) -> Vec<Value> {
        let table = json!({"type": "table", "content": [{"type": "tableRow", "content": [
            {"type": "tableCell", "content": [block("paragraph", "PRJ-2 orders #167")]}]}]});
        let mut nodes = vec![
            block("heading", "Status"),
            block("heading", "Pull requests"),
            table,
            block("heading", "Waiting on"),
        ];
        nodes.push(if waiting.is_empty() {
            block("paragraph", "Nothing.")
        } else {
            list(waiting)
        });
        nodes.push(block("heading", "Not changed"));
        nodes.push(if kept.is_empty() {
            block("paragraph", "Nothing.")
        } else {
            list(kept)
        });
        nodes
    }

    fn comments(nodes: Vec<Value>) -> String {
        json!({"total": 1, "comments": [{"id": "5", "created": "2026-10-28T09:00:00.000+0000",
            "author": {"displayName": "Me"}, "body": {"type": "doc", "version": 1, "content": nodes}}]})
        .to_string()
    }

    fn mine() -> Vec<Value> {
        let mut found = vec![issue(
            "PRJ-1",
            "The story",
            "Story",
            ("In Progress", "indeterminate"),
            Some("active"),
        )];
        for key in ["PRJ-2", "PRJ-3"] {
            let mut one = issue(
                key,
                "A part",
                "Sub-task",
                ("In Progress", "indeterminate"),
                Some("active"),
            );
            one["fields"]["parent"] = json!({"key": "PRJ-1", "fields": {"summary": "The story"}});
            found.push(one);
        }
        found
    }

    /// The world: the status comment answers `notes` in turn (the last repeats), the write answers `puts`.
    fn world(notes: &[String], puts: &[&str], finish: bool) -> (FakeJira, Sandbox) {
        world_with(notes, puts, finish, &[])
    }

    /// `family`: the subtasks of someone else that the family search finds.
    fn world_with(
        notes: &[String],
        puts: &[&str],
        finish: bool,
        family: &[Value],
    ) -> (FakeJira, Sandbox) {
        let mut routes = base(&mine());
        for _ in 0..6 {
            routes.extend([
                (SEARCH.into(), page(&mine())),
                (SEARCH.into(), page(family)),
            ]);
        }
        routes.extend(
            notes
                .iter()
                .map(|note| (COMMENTS.to_string(), note.clone())),
        );
        routes.extend(puts.iter().map(|put| (PUT.to_string(), (*put).to_string())));
        let jira = start(&routes);
        let moves = json!({"start": {"status": "—", "how": "auto"}, "pr": {"status": "—", "how": "auto"},
            "merge": {"status": "—", "how": "auto"}, "story": {"status": "—", "how": "auto"}});
        let s = Sandbox::new(PRW);
        s.config(
            &json!({"me": "me", "jira_site": jira.url, "repos": [{"repo": "acme/orders", "name": "orders"}],
                "tickets": {"jira_moves": moves, "auto_full": false, "finish_in_jira": finish}})
            .to_string(),
        );
        s.jira_login();
        (jira, s)
    }

    /// GitHub: PRJ-2's PR 167, PRJ-3's PR 168 and PRJ-2's second PR 169, each open or merged.
    fn prs(s: &Sandbox, states: &[(u32, &str, bool)]) {
        let nodes: Vec<(u32, Value)> = states
            .iter()
            .map(|(number, key, merged)| {
                let extra = if *merged {
                    json!({"merged": true, "closed": true, "mergeCommit": {"oid": format!("m{number}")},
                        "mergedAt": "2026-11-12T10:33:00Z"})
                } else {
                    json!({})
                };
                (*number, node(*number, "me", &format!("{key} A part"), extra))
            })
            .collect();
        open_prs(s, &nodes);
    }

    /// Two checks, as the app sees a merge: PRJ-2's PR open (and PRJ-3's), then PRJ-2's merged.
    fn merge_of_prj_2(s: &Sandbox, others: &[(u32, &str, bool)]) {
        let mut open = vec![(167, "PRJ-2", false)];
        open.extend_from_slice(others);
        prs(s, &open);
        check(s);
        let mut merged = vec![(167, "PRJ-2", true)];
        merged.extend_from_slice(others);
        prs(s, &merged);
        check(s);
    }

    fn written(jira: &FakeJira) -> Vec<Value> {
        jira.writes()
            .iter()
            .filter(|one| one.path.contains("/comment/"))
            .map(|one| serde_json::from_str::<Value>(&one.body).unwrap()["body"]["content"].clone())
            .collect()
    }

    fn errors(s: &Sandbox) -> usize {
        s.prw(&["errors", "--json"]).json()["errors"]
            .as_array()
            .map_or(0, Vec::len)
    }

    fn original() -> String {
        comments(content(
            &["PRJ-2 adds the route, in progress"],
            &["PRJ-3 adds it", "PRJ-2 leaves the old path"],
        ))
    }

    #[test]
    fn a_subtasks_merge_takes_its_lines_and_leaves_the_others() {
        let after_first = comments(content(&[], &["PRJ-3 adds it"]));
        let (jira, s) = world(&[original(), after_first], &[r#"{"id": "5"}"#], true);
        prs(&s, &[(167, "PRJ-2", false), (168, "PRJ-3", false)]);
        check(&s);
        assert!(written(&jira).is_empty(), "nothing merged");
        prs(&s, &[(167, "PRJ-2", true), (168, "PRJ-3", false)]);
        check(&s);
        assert_eq!(
            written(&jira),
            [json!(content(&[], &["PRJ-3 adds it"]))],
            "one edit"
        );
        prs(&s, &[(167, "PRJ-2", true), (168, "PRJ-3", true)]);
        check(&s);
        assert_eq!(written(&jira).len(), 2);
        assert_eq!(written(&jira)[1], json!(content(&[], &[])));
        check(&s);
        assert_eq!(written(&jira).len(), 2, "a third check sends nothing");
    }

    #[test]
    fn a_subtask_with_a_second_pr_open_changes_nothing() {
        let (jira, s) = world(&[original()], &[r#"{"id": "5"}"#], true);
        merge_of_prj_2(&s, &[(169, "PRJ-2", false), (168, "PRJ-3", false)]);
        assert!(written(&jira).is_empty());
    }

    #[test]
    fn a_line_naming_two_subtasks_goes_at_the_second_merge() {
        let both = comments(content(&["PRJ-2 and PRJ-3 need the route"], &[]));
        let (jira, s) = world(&[both], &[r#"{"id": "5"}"#], true);
        merge_of_prj_2(&s, &[(168, "PRJ-3", false)]);
        assert!(
            written(&jira).is_empty(),
            "PRJ-3 has not merged: the line stays"
        );
        prs(&s, &[(167, "PRJ-2", true), (168, "PRJ-3", true)]);
        check(&s);
        assert_eq!(written(&jira), [json!(content(&[], &[]))]);
    }

    #[test]
    fn a_story_with_no_status_comment_gets_no_write_and_no_error() {
        let (jira, s) = world(
            &[r#"{"total":0,"comments":[]}"#.to_string()],
            &[r#"{"id": "5"}"#],
            true,
        );
        merge_of_prj_2(&s, &[(168, "PRJ-3", false)]);
        assert!(written(&jira).is_empty());
        assert_eq!(errors(&s), 0);
    }

    #[test]
    fn a_failed_write_is_one_error_and_tried_again() {
        let (jira, s) = world(&[original()], &["500 {}", r#"{"id": "5"}"#], true);
        merge_of_prj_2(&s, &[(168, "PRJ-3", false)]);
        assert_eq!(errors(&s), 1);
        check(&s);
        assert_eq!(written(&jira).len(), 2, "tried again at the next check");
        assert_eq!(errors(&s), 0);
    }

    #[test]
    fn a_failed_write_that_is_no_longer_tried_leaves_errors() {
        let (_jira, s) = world(&[original()], &["500 {}"], true);
        merge_of_prj_2(&s, &[(168, "PRJ-3", false)]);
        assert_eq!(errors(&s), 1);
        prs(&s, &[(167, "PRJ-2", false), (168, "PRJ-3", false)]);
        check(&s);
        assert_eq!(errors(&s), 0, "PRJ-2 is open again: nothing is tried");
    }

    #[test]
    fn finish_in_jira_off_still_takes_the_lines() {
        let (jira, s) = world(&[original()], &[r#"{"id": "5"}"#], false);
        merge_of_prj_2(&s, &[(168, "PRJ-3", false)]);
        assert_eq!(written(&jira).len(), 1);
    }

    #[test]
    fn a_line_naming_a_subtask_of_someone_else_still_open_stays() {
        let mut theirs = issue(
            "PRJ-4",
            "A part",
            "Sub-task",
            ("In Progress", "indeterminate"),
            Some("active"),
        );
        theirs["fields"]["parent"] = json!({"key": "PRJ-1", "fields": {"summary": "The story"}});
        theirs["fields"]["assignee"] = json!({"accountId": "other-id", "displayName": "Other"});
        let note = comments(content(&["PRJ-2 waits for PRJ-4"], &[]));
        let (jira, s) = world_with(&[note], &[r#"{"id": "5"}"#], true, &[theirs]);
        merge_of_prj_2(&s, &[(168, "PRJ-3", false)]);
        assert!(written(&jira).is_empty(), "PRJ-4 has not merged");
    }
}
