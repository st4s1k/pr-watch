mod chat {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::chatworld::serve_at;
    use common::jiraworld::issue;
    use common::server::Server;
    use common::ticketworld::{check, jira_of, row, say, setup, stage, sub, ticket, world_of, T0};
    use common::{gitworld, wait, World};
    use serde_json::json;
    use testkit::FakeJira;

    fn session_name() -> &'static str {
        session_id(Kind::Plan, "PRJ-2121", "orders", "")
    }

    fn screen(w: &World, id: &str) -> String {
        w.s.prw(&["screen", id]).out
    }

    fn asking() -> (World, Server, FakeJira) {
        let (w, jira) = setup(&[ticket("PRJ-2121", "Add the gift flag to orders")]);
        let server = serve_at(&w, "t", T0);
        let started = server
            .ticket_press(
                prw_action::action::TicketWord::Start,
                &json!({"key": "PRJ-2121"}),
            )
            .json();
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
        let sent = server
            .ticket_press(
                prw_action::action::TicketWord::Answer,
                &json!({"key": "PRJ-2121", "text": long, "version": version}),
            )
            .json();
        assert_eq!(sent["ok"], true, "{sent}");
        let file = w.s.state().join("tickets/PRJ-2121/answer.md");
        assert!(
            file.is_file(),
            "{} is not kept: a 2800-character answer goes into the message itself",
            file.display()
        );
        assert_eq!(std::fs::read_to_string(&file).unwrap(), long.trim());
        assert!(
            wait(|| screen(&w, session_name()).contains("answer.md")),
            "the session is not told where it is: {}",
            screen(&w, session_name())
        );
        server.stop();
    }

    fn answer_card(w: &World, server: &Server, text: &str) {
        let version = stage(w, "PRJ-2121")["version"].clone();
        let sent = server
            .ticket_press(
                prw_action::action::TicketWord::Answer,
                &json!({"key": "PRJ-2121", "text": text, "version": version}),
            )
            .json();
        assert_eq!(sent["ok"], true, "{sent}");
    }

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

    #[test]
    fn an_answer_through_the_cards_address_closes_its_question() {
        let (_w, server, _jira) = asking();
        let version =
            groups(&server)["tickets"]["PRJ-2121"]["card"]["questions"][0]["version"].clone();
        let sent = server
            .ticket_press(
                prw_action::action::TicketWord::Answer,
                &json!({"key": "PRJ-2121", "text": "Both", "version": version}),
            )
            .json();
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
        assert!(line.get("onPrs").is_none(), "{line}");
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
        answer_card(&w, &server, "Does PRJ-7108 add it?");
        let reply = "Yes, PRJ-7108 adds it; this one reads it";
        let run = again(&w, reply);
        assert_eq!(run.code, 0, "{}", run.err);
        let card = row(&w, "PRJ-2121")["card"].clone();
        assert_eq!(card["questions"][0]["text"], "Which flag name?", "{card}");
        assert_eq!(card["questions"][0]["reply"], reply, "{card}");
        assert!(
            card["owner"].as_str().unwrap_or("").starts_with("You"),
            "the row waits for you again: {card}"
        );
        let id = common::chatworld::open(&server, "Chat", &json!({"key": "PRJ-2121"}));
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

    fn card_state(w: &World) -> serde_json::Value {
        let mut card = row(w, "PRJ-2121")["card"].clone();
        if let Some(map) = card.as_object_mut() {
            map.remove("sessions");
            map.remove("term");
        }
        card
    }

    #[test]
    fn ask_again_is_refused_unless_it_comes_right_after_your_answer() {
        let (w, server, _jira) = asking();
        let before = card_state(&w);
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
        assert_eq!(card_state(&w), before);
        answer_card(&w, &server, "Does PRJ-7108 add it?");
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
        answer_card(&w, &server, "Does PRJ-7108 add it?");
        assert_ne!(again(&w, " ").code, 0);
        let long = again(&w, &"a".repeat(2001));
        assert_ne!(long.code, 0);
        assert!(long.err.contains("1 to 2000"), "{}", long.err);
        let fits = again(&w, &"a".repeat(2000));
        assert_eq!(fits.code, 0, "{}", fits.err);
        server.stop();
    }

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
        let started = server
            .ticket_press(
                prw_action::action::TicketWord::Start,
                &json!({"key": "PRJ-1"}),
            )
            .json();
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
        let sent = server
            .ticket_press(
                prw_action::action::TicketWord::Answer,
                &json!({"key": "PRJ-2", "text": "Call it voidFlag"}),
            )
            .json();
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
    use crate::common;

    use common::jiraworld::{base, issue, page, start, SEARCH};
    use common::ticketworld::{
        check, github, prompt, say, serve, setup, setup_with, ticket, world_of, CHECKS, T0,
    };
    use common::{gitworld, World};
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

    fn page_of(launched: &Value) -> (String, String) {
        let args: Vec<&str> = launched["args"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(Value::as_str)
            .collect();
        let at = args
            .iter()
            .position(|one| *one == "--append-system-prompt-file")
            .unwrap_or_else(|| panic!("the launch gives no page: {args:?}"));
        let path = args[at + 1].to_string();
        (std::fs::read_to_string(&path).unwrap(), path)
    }

    fn first_prompt(settings: Value) -> String {
        let (w, _jira) = setup_with(
            &[ticket("PRJ-2121", "Add the gift flag to orders")],
            settings,
            None,
        );
        let server = serve(&w, "t");
        let started = server
            .ticket_press(
                prw_action::action::TicketWord::Start,
                &json!({"key": "PRJ-2121"}),
            )
            .json();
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
    fn a_start_writes_the_steps_page_with_your_pieces_and_the_launch_loads_it() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the gift flag to orders")]);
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
        let started = server
            .ticket_press(
                prw_action::action::TicketWord::Start,
                &json!({"key": "PRJ-2121"}),
            )
            .json();
        assert_eq!(started["ok"], true, "{started}");
        let (page, path) = page_of(&w.launched("t"));
        assert!(path.contains("/instructions/pages/build-plan-"), "{path}");
        let at: Vec<usize> = [
            "## Skill: prw-pr-implement",
            "## Append 1, Every repo: their text\n\nUse AssertJ",
            "## Skill: my-style",
            "Be my-style.",
            "## Append 3, Every repo: their text\n\nAsk the story first",
        ]
        .iter()
        .map(|mark| {
            page.find(mark)
                .unwrap_or_else(|| panic!("{mark} in {page}"))
        })
        .collect();
        assert!(at.windows(2).all(|pair| pair[0] < pair[1]), "{page}");
        let work = w.s.state().join("tickets/PRJ-2121");
        assert!(!work.join("skills.md").exists() && !work.join("instructions.md").exists());
        server.stop();
    }

    #[test]
    fn an_instruction_whose_file_is_gone_stops_the_start_and_the_row_says_which() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the gift flag to orders")]);
        let rules = w.s.state().join("instructions");
        std::fs::create_dir_all(&rules).unwrap();
        std::fs::write(
            rules.join("list.json"),
            r#"{"items": [{"id": 1, "where": "", "kind": "file", "value": "/no/such/rules.md"}]}"#,
        )
        .unwrap();
        let server = serve(&w, "t");
        let started = server
            .ticket_press(
                prw_action::action::TicketWord::Start,
                &json!({"key": "PRJ-2121"}),
            )
            .json();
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

    fn jira_with_issue(fields: &Value) -> FakeJira {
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
        let jira = jira_with_issue(&json!({"assignee": {"accountId": "me-id"},
        "status": {"name": "In Progress", "statusCategory": {"key": "indeterminate"}},
        "customfield_10020": [{"id": 42, "name": "Sprint 42", "state": "closed"}]}));
        let w = world_of(&jira, &[("acme/orders", "orders")]);
        let _remote = gitworld::remote(&w.s);
        github(&w, &[]);
        check(&w, T0);
        let server = serve(&w, "t");
        let started = server
            .ticket_press(
                prw_action::action::TicketWord::Start,
                &json!({"key": "PRJ-2"}),
            )
            .json();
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
}
mod stories {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::chatworld::{get, jira_with_create, serve_at, story};
    use common::ticketworld::{check, say, world_of, T0};
    use common::{wait, World};
    use serde_json::json;
    use testkit::FakeJira;

    fn needed_world() -> (World, FakeJira) {
        let mine = [story("PRJ-2121", "Add the gift flag to orders")];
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
        let started = server
            .ticket_press(
                prw_action::action::TicketWord::Start,
                &json!({"key": "PRJ-2121"}),
            )
            .json();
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
        let opened = server
            .needed_open(&id, prw_answers::newticket::NeededHow::Open)
            .json();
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
        let made = server
            .draft_press(
                &chat,
                version.as_i64(),
                &prw_answers::newticket::DraftPress::Create { anyway: false },
            )
            .json();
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
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::chatworld::serve_at;
    use common::ghworld::{answer, node, open_list, open_prs_with};
    use common::jiraworld::issue;
    use common::server::Server;
    use common::ticketworld::{
        check, check_with, github, jira_of, kept, row, say, setup, setup_with, sub, ticket, world,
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

    fn blocked_in(mut one: Value, by: &str, (name, category): (&str, &str)) -> Value {
        one["fields"]["issuelinks"] = json!([{"type": {"inward": "is blocked by", "outward": "blocks"},
        "inwardIssue": {"key": by, "fields": {"status": {"name": name, "statusCategory": {"key": category}}}}}]);
        one
    }

    fn blocked_by(one: Value, by: &str) -> Value {
        blocked_in(one, by, ("In Progress", "indeterminate"))
    }

    fn state_of(w: &World, key: &str) -> String {
        kept(w, key)["state"].as_str().unwrap_or("").to_string()
    }

    fn nobodys(key: &str) -> Value {
        let mut one = sub(key, ("To Do", "new"), "PRJ-1");
        one["fields"]["assignee"] = Value::Null;
        one
    }

    #[test]
    fn one_check_once_sorts_a_new_storys_subtasks_and_assigns_yours() {
        use common::jiraworld::{base, page, start, SEARCH};

        let story = ticket("PRJ-1", "The story");
        let family = [nobodys("PRJ-11"), nobodys("PRJ-12")];
        let mut routes = base(&[]);
        routes.extend([
            (
                format!("{SEARCH} ~assignee = currentUser()"),
                page(std::slice::from_ref(&story)),
            ),
            (format!("{SEARCH} ~parent in ("), page(&family)),
            (
                "GET /rest/api/3/issue/PRJ-11?fields=assignee".into(),
                json!({"key": "PRJ-11", "fields": {"assignee": null}}).to_string(),
            ),
            (
                "PUT /rest/api/3/issue/PRJ-11/assignee".into(),
                String::new(),
            ),
        ]);
        let jira = start(&routes);
        let w = world(&jira);
        let answer = w.log("sorting-answer");
        std::fs::write(
            &answer,
            r#"{"PRJ-11": {"for": "you", "after": []},
                "PRJ-12": {"for": "other", "who": "devops", "after": ["PRJ-11"]}}"#,
        )
        .unwrap();
        let (args, log) = (w.log("sort-args"), w.log("sort"));
        let mut env = common::tag_env(&args, &log).to_vec();
        env.push(("FAKE_CLAUDE_ANSWER", answer.to_str().unwrap()));
        let began = std::time::Instant::now();
        let run = w.run(&env, "", &["check", "--once", "--json"]);
        let waited = began.elapsed().as_secs_f64();
        assert_eq!(run.code, 0, "{}", run.err);
        eprintln!("the one-shot check took {waited:.2} s");
        let turns = std::fs::read_to_string(&args)
            .unwrap_or_default()
            .lines()
            .filter_map(|line| serde_json::from_str::<Value>(line).ok())
            .filter(|one| one["args"][0] == "-p")
            .count();
        assert_eq!(turns, 1, "one sorting turn");
        assert!(
            row(&w, "PRJ-12").to_string().contains("For devops"),
            "{}",
            row(&w, "PRJ-12")
        );
        let assigned: Vec<String> = jira
            .writes()
            .into_iter()
            .map(|one| format!("{} {}", one.method, one.path))
            .filter(|one| one.ends_with("/assignee"))
            .collect();
        assert_eq!(assigned, ["PUT /rest/api/3/issue/PRJ-11/assignee"]);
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

    fn depends_in(mut one: Value, on: &str, (name, category): (&str, &str)) -> Value {
        one["fields"]["issuelinks"] = json!([{"type": {"inward": "is depended on by", "outward": "depends on"},
        "outwardIssue": {"key": on, "fields": {"status": {"name": name, "statusCategory": {"key": category}}}}}]);
        one
    }

    fn depends_on(one: Value, on: &str) -> Value {
        depends_in(one, on, ("In Progress", "indeterminate"))
    }

    #[test]
    fn a_row_names_the_ticket_that_blocks_it_in_jira() {
        let (w, _jira) = setup(&[
            blocked_in(
                ticket("PRJ-12", "Add the export"),
                "PRJ-9",
                ("Blocked", "indeterminate"),
            ),
            blocked_in(
                ticket("PRJ-13", "Add the import"),
                "PRJ-8",
                ("Done", "done"),
            ),
            depends_in(
                ticket("PRJ-14", "Add the audit"),
                "PRJ-7",
                ("In Progress", "indeterminate"),
            ),
        ]);
        let blocked = |key: &str| row(&w, key)["blocked"].clone();
        let story = blocked("PRJ-12");
        assert_eq!(story["text"], "Jira: blocked by PRJ-9 · Blocked");
        assert!(
            story["url"]
                .as_str()
                .is_some_and(|url| url.ends_with("/browse/PRJ-9")),
            "{story}"
        );
        assert_eq!(
            blocked("PRJ-13"),
            Value::Null,
            "a Done blocker shows nothing"
        );
        assert_eq!(
            blocked("PRJ-14")["text"],
            "Jira: depends on PRJ-7 · In Progress"
        );
    }

    #[test]
    fn a_subtask_that_waits_for_its_blocker_gets_no_second_line() {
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
        let waiting = row(&w, "PRJ-3");
        assert_eq!(waiting["stage"]["text"], "Waits for PRJ-4", "{waiting}");
        assert_eq!(waiting["blocked"], Value::Null, "{waiting}");
    }

    fn part(key: &str) -> Value {
        let mut one = sub(key, ("To Do", "new"), "PRJ-1");
        one["fields"]["summary"] = json!(format!("Part {key} of orders"));
        one
    }

    fn planned_with(link: fn(Value, &str) -> Value) -> ((String, String), String) {
        let mine = [story(), link(part("PRJ-3"), "PRJ-4"), part("PRJ-4")];
        let (w, _jira) = setup_with(&mine, json!({"auto_plan": true, "at_once": 1}), None);
        check_with(&w, "2026-11-02T09:01:00Z", "auto");
        let first = (state_of(&w, "PRJ-3"), state_of(&w, "PRJ-4"));
        let open = node(167, "me", "PRJ-4 Do the thing", &json!({}));
        let ops = open_list("acme/ops", &[]);
        let no_refs = answer(
            &["api", "graphql"],
            &["refPrefix"],
            &json!({"data": {"repository": {"refs": {"nodes": []}}}}).to_string(),
        );
        open_prs_with(&w.s, &[(167, open)], vec![ops, no_refs]);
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

    fn asked() -> (World, Server, FakeJira) {
        asked_with(
            &json!({"title": "Nullable flag", "why": "The ticket does not say.", "case": "An old order has no flag.",
        "rules": [{"name": "Orders rule", "link": "https://docs.example.test/r1", "says": "Flags default to false."}],
        "today": "The flag is a plain boolean.", "choices": ["Nullable", "Default false"],
        "pick": "b", "pickWhy": "it matches the rule.", "checked": "The rules and the code."}),
        )
    }

    fn asked_with(one: &Value) -> (World, Server, FakeJira) {
        let (w, jira) = setup(&[ticket("PRJ-2121", "Add the gift flag to orders")]);
        let server = serve_at(&w, "t", T0);
        let started = server
            .ticket_press(
                prw_action::action::TicketWord::Start,
                &json!({"key": "PRJ-2121"}),
            )
            .json();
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
        server.get("/api/tickets").json()["questions"][0].clone()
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
        let answered = w.s.prw(&[
            "press",
            "question",
            "PRJ-2121",
            "q1",
            "Default false",
            "https://chat.example.test/t/1",
        ]);
        assert_eq!(answered.code, 0, "{}", answered.err);
        let read = say(&w, id, &["decided", "PRJ-2121", "q1", "read it"]);
        assert_eq!(read.code, 0, "{}", read.err);
        let tab = server.get("/api/tickets").json();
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

mod tickets_auto {
    use crate::common;

    use common::ticketworld::{serve, setup_with, ticket};
    use serde_json::json;

    #[test]
    fn the_ticket_word_refuses_as_the_switch_does() {
        let (w, _jira) = setup_with(
            &[ticket("PRJ-10", "Add the gift flag to orders")],
            json!({}),
            None,
        );
        let server = serve(&w, "refused");
        let pressed = server
            .ticket_press(
                prw_action::action::TicketWord::Auto,
                &json!({"key": "PRJ-10", "on": false}),
            )
            .json();
        assert_eq!(pressed["ok"], false, "{pressed}");

        let word = w.run(&[], "", &["press", "auto", "PRJ-10", "off"]);
        assert_eq!(word.code, 1, "{}", word.out);
        assert_eq!(
            word.err.trim(),
            format!("ticket-workflow: {}", pressed["message"].as_str().unwrap())
        );

        let all = w.run(&[], "", &["press"]);
        assert_eq!(all.code, 2, "{}", all.out);
        assert!(
            all.err.contains("ticket-workflow press start"),
            "{}",
            all.err
        );
        for (named, line) in [
            ("stop", "session-no-end"),
            ("unclaim", "ticket-workflow unclaim-ticket <KEY>"),
        ] {
            let none = w.run(&[], "", &["press", named, "PRJ-10"]);
            assert_eq!(none.code, 2, "{}", none.out);
            assert!(none.err.contains(line), "{}", none.err);
        }
        server.stop();
    }
}

mod tickets_choose {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ticketworld::{row, say, serve, setup, ticket};
    use serde_json::json;

    const KEY: &str = "PRJ-2121";
    fn the_id() -> &'static str {
        session_id(Kind::Plan, "PRJ-2121", "orders", "")
    }

    #[test]
    fn a_question_that_names_a_draft_lists_it_by_its_file_name() {
        let (w, _jira) = setup(&[ticket(KEY, "Add the gift flag to orders")]);
        let server = serve(&w, "drafts");
        let started = server
            .ticket_press(prw_action::action::TicketWord::Start, &json!({"key": KEY}))
            .json();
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
        assert_eq!(
            question["drafts"],
            json!([{"key": KEY, "name": "jira-comment-PRJ-2121.md"}, {"key": KEY, "name": "notes.md"}])
        );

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
        let (w, _jira) = setup(&[ticket(KEY, "Add the gift flag to orders")]);
        let server = serve(&w, "rounddrafts");
        let started = server
            .ticket_press(prw_action::action::TicketWord::Start, &json!({"key": KEY}))
            .json();
        assert_eq!(started["ok"], true, "{started}");
        let draft = json!({"key": KEY, "name": "jira-comment-ABC-9.md"});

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

mod tickets_ended {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ticketworld::{check_with, row, say, setup_with, ticket};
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

    fn planning() -> (common::World, common::server::Server, FakeJira) {
        planning_with(&[])
    }

    fn planning_with(more: &[(&str, &str)]) -> (common::World, common::server::Server, FakeJira) {
        let (w, jira) = setup_with(
            &[ticket(KEY, "Add the gift flag to orders")],
            json!({"auto_plan": true}),
            None,
        );
        let (args, log) = (w.log(&format!("{}-args", the_id().1)), w.log(the_id().1));
        let env = [&common::tag_env(&args, &log)[..], more].concat();
        let server = common::server::Server::start(&w.s, &env);
        assert_eq!(
            server
                .ticket_press(prw_action::action::TicketWord::Start, &json!({"key": KEY}))
                .json()["ok"],
            true
        );
        w.launches(the_id().1, 1);
        assert_eq!(say(&w, the_id(), &["step", KEY, "plan"]).code, 0);
        (w, server, jira)
    }

    fn vanishes(w: &common::World) {
        w.s.prw(&["send", the_id().0, "quit"]);
        assert!(wait(|| w
            .sessions()
            .iter()
            .all(|one| one["id"] != the_id().0)));
    }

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

    #[test]
    fn a_tickets_own_map_runs_blue_only_while_a_session_is_on_it() {
        let (w, server, _jira) = planning();
        let running = |server: &common::server::Server| {
            common::chatworld::get(server, &format!("/api/map?ticket={KEY}"))["now"]["running"]
                .clone()
        };
        assert_eq!(running(&server), true, "its session is alive");

        vanishes(&w);
        check_with(&w, AT, the_id().1);
        assert!(
            wait(|| w.state_of(the_id().0) == "working"),
            "started again"
        );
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
}

mod tickets_finish {
    use crate::common;

    use common::jiraworld::{base, issue, page, start, SEARCH};
    use common::ticketworld::{check, check_with, github, kept, row, say, sent, world, CHECKS, T0};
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
        common::jiraworld::with_comments(&mut routes, &mine);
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

    fn end(w: &World, id: &str) {
        w.crash_end("b", id);
    }

    fn heard(w: &World, word: &str) -> usize {
        let log = std::fs::read_to_string(w.log("b")).unwrap_or_default();
        log.lines().filter(|line| line.contains(word)).count()
    }

    #[test]
    fn step_done_with_by_hand_starts_local_work_and_only_a_yours_part_is_an_own_task() {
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
        let owing = say(&w, ("x", "hand"), &["step", "PRJ-2", "done"]);
        assert_ne!(owing.code, 0, "the story's For QA is not written");
        assert!(owing.err.contains("--words <file>"), "{}", owing.err);
        assert_eq!(kept(&w, "PRJ-2")["state"], "finishing");
        let done = say(
            &w,
            ("x", "hand"),
            &["step", "PRJ-2", "done", "--words", "none"],
        );
        assert_eq!(done.code, 0, "{}", done.err);
        assert!(done.out.contains("Local work session"), "{}", done.out);
        assert_eq!(kept(&w, "PRJ-2")["state"], "local");
        assert!(row(&w, "PRJ-2")["stage"]["text"]
            .as_str()
            .unwrap_or("")
            .starts_with("Local work"));
        check_with(&w, "2026-11-02T09:03:00Z", "hand");
        assert!(
            common::wait(|| w.sessions().iter().any(|one| one["kind"] == "local")),
            "a Local work session starts"
        );
        let early = say(&w, ("x", "hand"), &["step", "PRJ-2", "worked"]);
        assert_ne!(early.code, 0, "no local.json yet");
        assert_eq!(kept(&w, "PRJ-2")["state"], "local");
        std::fs::write(
            folder.join("local.json"),
            r#"{"parts":[{"part":"sign in as an admin","result":"pass","why":"token has the claims"},{"part":"walk the void flow in staging","result":"yours","why":"no staging sign-in"}]}"#,
        )
        .unwrap();
        let worked = say(&w, ("x", "hand"), &["step", "PRJ-2", "worked"]);
        assert_eq!(worked.code, 0, "{}", worked.err);
        assert_eq!(kept(&w, "PRJ-2")["state"], "moving_jira");
        check_with(&w, "2026-11-02T09:05:00Z", "hand");
        assert_eq!(kept(&w, "PRJ-2")["state"], "done");
        let row = row(&w, "PRJ-2");
        assert!(row["button"].is_null(), "{row}");
        assert_eq!(
            row["stage"]["text"],
            "Yours: walk the void flow in staging. Then close PRJ-2 in Jira."
        );
        assert_eq!(
            heard_local(&w),
            1,
            "one Local work session, not one per check"
        );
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
    fn a_story_that_ended_with_no_qa_note_resumes_its_session_once() {
        let jira = jira_with(&[]);
        let w = world(&jira);
        let id = at_pr(&w);
        github(&w, &[(167, "PRJ-2", "merged")]);
        check_with(&w, "2026-11-02T09:02:00Z", "back");
        assert_eq!(kept(&w, "PRJ-2")["state"], "finishing");
        walk(&w, &["delivered"]);
        end(&w, &id);
        check_with(&w, "2026-11-02T09:50:00Z", "owed");
        assert!(common::wait(|| !sent(&w, "owed", "QA note").is_empty()));
        assert_ne!(
            w.state_of(&id),
            "ended",
            "the check that resumed it does not end it"
        );
        check_with(&w, "2026-11-02T09:51:00Z", "owed");
        assert_ne!(w.state_of(&id), "ended", "nor the next one");
        assert_eq!(sent(&w, "owed", "QA note").len(), 1, "told once");
    }

    fn heard_local(w: &World) -> usize {
        w.sessions()
            .iter()
            .filter(|one| one["kind"] == "local")
            .count()
    }

    fn comment(id: &str, who: &str, text: &str) -> Value {
        json!({"id": id, "created": "2026-11-02T09:05:00.000+0000", "author": {"displayName": who},
        "body": {"type": "doc", "version": 1, "content": [{"type": "paragraph",
            "content": [{"type": "text", "text": text}]}]}})
    }

    fn commented() -> FakeJira {
        let none = json!({"comments": [], "total": 0}).to_string();
        let theirs = json!({"comments": [comment("9", "Ana", "Please check the null case"),
        comment("8", "Me", "The status comment")], "total": 2})
        .to_string();
        let route = "GET /rest/api/3/issue/PRJ-2/comment";
        jira_with(&[
            (route, none.clone()),
            (route, none),
            (route, theirs),
            (
                "POST /rest/api/3/issue/PRJ-2/comment",
                json!({"id": "900"}).to_string(),
            ),
        ])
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

        check_with(&w, "2026-11-02T09:03:00Z", "back");
        assert_eq!(sent(&w, "back", "teammate").len(), 1);
    }

    #[test]
    fn a_teammates_out_of_scope_comment_is_told_once_asks_once_and_answers_cleanly() {
        let jira = commented();
        let w = world(&jira);
        let id = at_pr(&w);
        let conn = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        prw_store::keep::Keep::on(&conn)
            .note_put(
                "ticket-work",
                "PRJ-2",
                &json!({"repo": "orders", "folder": w.folder("build").display().to_string(), "branch": ""})
                    .to_string(),
            )
            .unwrap();
        drop(conn);
        check_with(&w, "2026-11-02T09:02:00Z", "back");
        assert!(common::wait(|| heard(&w, "teammate commented") == 1));
        let asked = say(
            &w,
            (&id, "word"),
            &[
                "ask",
                "PRJ-2",
                "Ana asks for a CSV export, outside this ticket: build it?",
            ],
        );
        assert_eq!(asked.code, 0, "{}", asked.err);
        let server = common::chatworld::serve_at(&w, "back", "2026-11-02T09:05:00Z");
        for at in [
            "2026-11-02T09:03:00Z",
            "2026-11-02T09:04:00Z",
            "2026-11-02T09:05:00Z",
        ] {
            check_with(&w, at, "back");
        }
        assert_eq!(heard(&w, "teammate commented"), 1);
        let body = server
            .api("GET", "/api/tickets/groups?keys=PRJ-2", &json!({}))
            .json();
        let card = body["tickets"]["PRJ-2"]["card"].clone();
        let questions = card["questions"]
            .as_array()
            .unwrap_or_else(|| panic!("no questions array in {body}"));
        assert_eq!(questions.len(), 1, "{card}");
        let version = questions[0]["version"].clone();
        let reply = server
            .ticket_press(
                prw_action::action::TicketWord::Answer,
                &json!({"key": "PRJ-2", "text": "No, skip the CSV export", "version": version}),
            )
            .json();
        assert_eq!(reply["ok"], true, "{reply}");
        assert!(common::wait(|| heard(&w, "No, skip the CSV export") == 1));

        check_with(&w, "2026-11-02T09:06:00Z", "back");
        assert_eq!(heard(&w, "teammate commented"), 1);
        let after = server
            .api("GET", "/api/tickets/groups?keys=PRJ-2", &json!({}))
            .json()["tickets"]["PRJ-2"]["card"]
            .clone();
        assert!(
            after["questions"].as_array().is_none_or(Vec::is_empty),
            "{after}"
        );
        server.stop();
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
        let session = ("s", "word");
        for why in ["not yours", "done"] {
            let refused = say(&w, session, &["step", "PRJ-2", "pr"]);
            assert_eq!(refused.code, 3, "{why}: {}", refused.out);
            assert!(refused.err.contains("Stop"), "{why}: {}", refused.err);
            assert_eq!(kept(&w, "PRJ-2")["state"], "test", "{why}: nothing moved");
        }
        github(&w, &[(167, "PRJ-2", "open")]);
        check(&w, "2026-11-02T09:01:00Z");
        assert_eq!(say(&w, session, &["step", "PRJ-2", "pr"]).code, 0);
        assert_eq!(kept(&w, "PRJ-2")["state"], "pr");
    }
}

mod tickets_first_pr {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ghworld::{node, open_prs_with, pr_list};
    use common::gitworld::git;
    use common::ticketworld::{check, kept, say, serve, setup_with_remote, ticket};
    use serde_json::{json, Value};

    const KEY: &str = "PRJ-10";
    fn the_id() -> &'static str {
        session_id(Kind::Plan, "PRJ-10", "orders", "")
    }
    const URL: &str = "https://github.com/acme/orders/pull/167";

    pub(super) fn creates(w: &common::World) -> Vec<Value> {
        w.s.github_seen()
            .into_iter()
            .filter_map(|call| {
                call.strip_prefix("POST repos/acme/orders/pulls ")
                    .map(str::to_string)
            })
            .map(|body| serde_json::from_str(&body).expect("create_pr json"))
            .collect()
    }

    #[test]
    fn the_staged_word_opens_the_first_pr_from_the_plans_base_and_a_second_opens_none() {
        let (w, _jira, remote) = setup_with_remote(&[ticket(KEY, "Add the gift flag to orders")]);
        let server = serve(&w, "first");
        let started = server
            .ticket_press(prw_action::action::TicketWord::Start, &json!({"key": KEY}))
            .json();
        assert_eq!(started["ok"], true, "{started}");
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
            "Add the gift flag to orders\n\nWhy: it was missing.\n",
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

        w.s.world(
            &json!({"answers": [common::ghworld::pr_list(&json!([]), &[]), {"call": "POST repos/acme/orders/pulls", "body": {"html_url": URL}}]})
                .to_string(),
        );
        let early = said("Add the gift flag");
        assert_eq!(early.code, 2, "{}", early.out);
        assert!(early.err.contains("step"), "{}", early.err);
        assert_eq!(creates(&w), Vec::<Value>::new());
        assert_eq!(say(&w, me, &["step", KEY, "test"]).code, 0);

        let opened = said("Add the gift flag");
        assert_eq!(opened.code, 0, "{}", opened.err);
        assert!(opened.out.contains(URL), "{}", opened.out);
        assert_eq!(kept(&w, KEY)["state"], "pr");
        assert_eq!(remote.commits_over(&w.s, "main", KEY), 1);
        assert_eq!(remote.file_of(&w.s, KEY, "void.txt"), "the void flag");
        assert_eq!(
            git(&w.s, &remote.dir, &["log", "-1", "--format=%s", KEY]),
            "Add the gift flag to orders"
        );
        let made = super::tickets_first_pr::creates(&w);
        assert_eq!(made.len(), 1, "{made:?}");
        assert_eq!(
            (
                made[0]["base"].as_str(),
                made[0]["head"].as_str(),
                made[0]["title"].as_str()
            ),
            (Some("main"), Some(KEY), Some("[PRJ-10] Add the gift flag"))
        );
        assert_eq!(made[0]["body"], "What: the void flag.\nWhy: PRJ-10.\n");
        assert_eq!(made[0]["draft"], true, "{made:?}");
        assert_eq!(
            git(&w.s, &folder, &["rev-parse", "--abbrev-ref", "HEAD"]),
            "HEAD"
        );

        w.s.world(
            &json!({"answers": [
                pr_list(&json!([{"number": 1, "url": URL}]), &[]),
                {"call": "POST repos/acme/orders/pulls", "body": {"html_url": URL}},
            ]})
            .to_string(),
        );
        let again = said("Add the gift flag");
        assert_eq!(again.code, 0, "{}", again.err);
        assert!(again.out.contains("no second PR"), "{}", again.out);
        assert_eq!(creates(&w).len(), 1);
        assert_eq!(remote.commits_over(&w.s, "main", KEY), 1);

        let pr: Value = node(
            167,
            "me",
            "[PRJ-10] Add the gift flag",
            &json!({"headRefName": KEY}),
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

    struct Begun {
        w: common::World,
        remote: common::gitworld::Remote,
        folder: std::path::PathBuf,
        message: std::path::PathBuf,
        body: std::path::PathBuf,
    }

    impl Begun {
        fn new() -> Begun {
            let (w, _jira, remote) =
                setup_with_remote(&[ticket(KEY, "Add the gift flag to orders")]);
            let server = serve(&w, "first");
            let started = server
                .ticket_press(prw_action::action::TicketWord::Start, &json!({"key": KEY}))
                .json();
            assert_eq!(started["ok"], true, "{started}");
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
            let work = w.s.state().join("tickets").join(KEY);
            std::fs::create_dir_all(&work).unwrap();
            std::fs::write(
                work.join("plan.md"),
                "# PRJ-10\n\nRepo: orders\nBase: main, nothing it needs is only in an open PR\n",
            )
            .unwrap();
            let (message, body) = (work.join("commit.md"), work.join("description.md"));
            std::fs::write(
                &message,
                "Add the gift flag to orders\n\nWhy: it was missing.\n",
            )
            .unwrap();
            std::fs::write(&body, "What: the void flag.\nWhy: PRJ-10.\n").unwrap();
            let folder = w.s.state().join("checkouts/tickets/orders-PRJ-10");
            Begun {
                w,
                remote,
                folder,
                message,
                body,
            }
        }

        fn at_test(&self) {
            assert_eq!(
                say(&self.w, (the_id(), "first"), &["step", KEY, "test"]).code,
                0
            );
        }

        fn stages(&self, name: &str, text: &str) {
            std::fs::write(self.folder.join(name), text).unwrap();
            git(&self.w.s, &self.folder, &["add", name]);
        }

        fn commits(&self, name: &str, text: &str) {
            self.stages(name, text);
            git(&self.w.s, &self.folder, &["commit", "-q", "-m", "By hand"]);
        }

        fn answers_create(&self) {
            self.w.s.world(
                &json!({"answers": [common::ghworld::pr_list(&json!([]), &[]), {"call": "POST repos/acme/orders/pulls", "body": {"html_url": URL}}]})
                    .to_string(),
            );
        }

        fn says(&self, title: &str) -> testkit::Run {
            say(
                &self.w,
                (the_id(), "first"),
                &[
                    "pr-staged",
                    KEY,
                    "--title",
                    title,
                    "--message-file",
                    self.message.to_str().unwrap(),
                    "--body-file",
                    self.body.to_str().unwrap(),
                ],
            )
        }

        fn on_remote(&self, name: &str) -> String {
            self.remote.file_of(&self.w.s, KEY, name)
        }
    }

    #[test]
    fn a_commit_on_a_detached_folder_with_nothing_staged_opens_the_pr_with_it() {
        let begun = Begun::new();
        begun.at_test();
        begun.commits("by_hand.txt", "by hand\n");
        begun.answers_create();

        let opened = begun.says("Add the gift flag");

        assert_eq!(opened.code, 0, "{}", opened.err);
        assert_eq!(begun.remote.commits_over(&begun.w.s, "main", KEY), 1);
        assert_eq!(begun.on_remote("by_hand.txt"), "by hand");
        assert_eq!(creates(&begun.w).len(), 1);
    }

    #[test]
    fn a_commit_on_a_detached_folder_and_a_staged_file_both_reach_the_pr() {
        let begun = Begun::new();
        begun.at_test();
        begun.commits("by_hand.txt", "by hand\n");
        begun.stages("void.txt", "the void flag\n");
        begun.answers_create();

        let opened = begun.says("Add the gift flag");

        assert_eq!(opened.code, 0, "{}", opened.err);
        assert_eq!(begun.remote.commits_over(&begun.w.s, "main", KEY), 2);
        assert_eq!(begun.on_remote("by_hand.txt"), "by hand");
        assert_eq!(begun.on_remote("void.txt"), "the void flag");
    }

    #[test]
    fn a_commit_and_a_staged_file_are_both_kept_when_main_moved_since() {
        let begun = Begun::new();
        begun.at_test();
        begun.commits("by_hand.txt", "by hand\n");
        begun.stages("void.txt", "the void flag\n");
        let main = begun.remote.main_moves(&begun.w.s, "later.txt", "later\n");
        begun.answers_create();

        let opened = begun.says("Add the gift flag");

        assert_eq!(opened.code, 0, "{}", opened.err);
        assert_eq!(begun.remote.commits_over(&begun.w.s, "main", KEY), 2);
        assert_eq!(begun.on_remote("by_hand.txt"), "by hand");
        assert_eq!(begun.on_remote("void.txt"), "the void flag");
        assert_eq!(begun.on_remote("later.txt"), "later");
        assert_eq!(
            git(
                &begun.w.s,
                &begun.remote.dir,
                &["merge-base", "main", &format!("refs/heads/{KEY}")]
            ),
            main
        );
    }

    #[test]
    fn a_commit_that_clashes_with_the_moved_main_is_refused_and_the_folder_stays() {
        let begun = Begun::new();
        begun.at_test();
        begun.commits("by_hand.txt", "by hand\n");
        begun.stages("void.txt", "the void flag\n");
        begun
            .remote
            .main_moves(&begun.w.s, "by_hand.txt", "another hand\n");
        let head = git(&begun.w.s, &begun.folder, &["rev-parse", "HEAD"]);
        begun.answers_create();

        let refused = begun.says("Add the gift flag");

        assert_ne!(refused.code, 0, "{}", refused.out);
        assert!(refused.err.contains("does not fit"), "{}", refused.err);
        assert_eq!(git(&begun.w.s, &begun.folder, &["rev-parse", "HEAD"]), head);
        assert_eq!(
            git(
                &begun.w.s,
                &begun.folder,
                &["diff", "--cached", "--name-only"]
            ),
            "void.txt"
        );
        assert!(!begun.remote.has_branch(&begun.w.s, KEY));
        assert_eq!(creates(&begun.w), Vec::<Value>::new());
    }

    #[test]
    fn a_change_that_is_not_staged_stays_out_of_the_pr_and_in_the_folder() {
        let begun = Begun::new();
        begun.at_test();
        begun.stages("void.txt", "the void flag\n");
        std::fs::write(begun.folder.join("a.txt"), "edited\n").unwrap();
        begun.remote.main_moves(&begun.w.s, "later.txt", "later\n");
        begun.answers_create();

        let opened = begun.says("Add the gift flag");

        assert_eq!(opened.code, 0, "{}", opened.err);
        assert_eq!(begun.on_remote("a.txt"), "one");
        assert_eq!(begun.on_remote("void.txt"), "the void flag");
        assert_eq!(
            std::fs::read_to_string(begun.folder.join("a.txt")).unwrap(),
            "edited\n"
        );
        assert_eq!(
            git(
                &begun.w.s,
                &begun.folder,
                &["diff", "--cached", "--name-only"]
            ),
            ""
        );
    }

    #[test]
    fn a_commit_on_another_branch_reaches_the_pr_and_leaves_that_branch_where_it_was() {
        let begun = Begun::new();
        begun.at_test();
        git(
            &begun.w.s,
            &begun.folder,
            &["checkout", "-q", "-b", "other"],
        );
        begun.commits("by_hand.txt", "by hand\n");
        let other = git(&begun.w.s, &begun.folder, &["rev-parse", "other"]);
        begun.remote.main_moves(&begun.w.s, "later.txt", "later\n");
        begun.answers_create();

        let opened = begun.says("Add the gift flag");

        assert_eq!(opened.code, 0, "{}", opened.err);
        assert_eq!(begun.remote.commits_over(&begun.w.s, "main", KEY), 1);
        assert_eq!(begun.on_remote("by_hand.txt"), "by hand");
        assert_eq!(
            git(&begun.w.s, &begun.folder, &["rev-parse", "other"]),
            other
        );
    }

    #[test]
    fn a_commit_the_base_already_holds_leaves_nothing_to_open_and_pushes_nothing() {
        let begun = Begun::new();
        begun.at_test();
        begun.commits("later.txt", "later\n");
        begun.remote.main_moves(&begun.w.s, "later.txt", "later\n");
        begun.answers_create();

        let refused = begun.says("Add the gift flag");

        assert_ne!(refused.code, 0, "{}", refused.out);
        assert!(refused.err.contains("nothing is staged"), "{}", refused.err);
        assert!(!begun.remote.has_branch(&begun.w.s, KEY));
        assert_eq!(creates(&begun.w), Vec::<Value>::new());
    }
}

mod tickets_flow {
    use crate::common;

    use common::jiraworld::issue;
    use common::server::Server;
    use common::ticketworld::{check, github, jira_of, kept, row, world};
    use common::World;
    use serde_json::{json, Value};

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
    fn a_click_that_read_an_old_version_is_refused_and_a_current_one_moves_plan_ready_to_building()
    {
        let jira = jira_of(&one_task(("In Progress", "indeterminate")));
        let w = world(&jira);
        github(&w, &[(167, "PRJ-9", "open")]);
        walk(&w, "PRJ-2", &["plan", "written"]);
        check(&w, "2026-11-02T09:01:00Z");
        let shown = row(&w, "PRJ-2");
        let version = shown["stage"]["version"].clone();
        assert_eq!(shown["stage"]["state"], "plan_ready");
        let server = Server::start(&w.s, &[]);
        let old = server.ticket_press(
            prw_action::action::TicketWord::Build,
            &json!({"key": "PRJ-2", "version": "0"}),
        );
        assert_eq!(old.code, 409, "a stale click is a conflict");
        assert_eq!(old.json()["ok"], false);
        assert_eq!(old.json()["message"], "This ticket changed: reload");
        assert_eq!(kept(&w, "PRJ-2")["state"], "plan_ready");
        let right = server.ticket_press(
            prw_action::action::TicketWord::Build,
            &json!({"key": "PRJ-2", "version": version}),
        );
        assert_eq!(right.json()["ok"], true, "{}", right.json());
        assert_eq!(kept(&w, "PRJ-2")["state"], "build");
        server.stop();
    }
}

#[cfg(unix)]
mod tickets_folders {
    use crate::common::session_id;
    use prw_core::session::Kind;
    use std::io::Write;
    use std::path::Path;
    use std::process::{Command, Stdio};

    use crate::common;
    use crate::common::ticketworld::{prompt, serve, setup, ticket};
    use serde_json::{json, Value};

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

    fn allowed(w: &common::World, hook: &str, folder: &str, tool: &str, path: &Path) -> bool {
        let call = json!({"tool_name": tool, "tool_input": {"file_path": path}, "cwd": folder});
        let mut child = Command::new("sh")
            .args(["-c", hook])
            .env("HOME", w.s.home())
            .env_remove("PR_WATCH_DEV_HOME")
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
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the gift flag to orders")]);
        let skill = w.s.home().join(".pr-watch/skills/code-style-rules");
        std::fs::create_dir_all(skill.join("tests")).unwrap();
        std::fs::write(skill.join("tests/rules.md"), "rules\n").unwrap();
        let skills = w.s.home().join(".claude/skills");
        std::fs::create_dir_all(&skills).unwrap();
        std::os::unix::fs::symlink(&skill, skills.join("code-style-rules")).unwrap();
        std::fs::write(w.s.home().join(".claude/settings.json"), "{}").unwrap();
        let server = serve(&w, "work");
        let started = server
            .ticket_press(
                prw_action::action::TicketWord::Start,
                &json!({"key": "PRJ-2121"}),
            )
            .json();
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

        assert!(ok("Write", &work.join("plan.md")));
        assert!(!ok("Write", &w.s.home().join("tickets/PRJ-2121/plan.md")));
        assert!(!ok("Write", &w.s.state().join("tickets/PRJ-2122/plan.md")));
        assert!(!ok("Write", &w.s.state().join("config.json")));

        let rules = skills.join("code-style-rules/tests/rules.md");
        assert!(ok("Read", &rules));
        assert!(!ok("Write", &rules));
        assert!(!ok("Read", &w.s.home().join(".claude/settings.json")));
        server.stop();
    }
}

mod tickets_instructions {
    use crate::common;

    use common::server::Reply;
    use common::ticketworld::{serve, setup, ticket};
    use prw_answers::instructions::{InstructionAdd, InstructionEdit};
    use serde_json::{json, Value};

    const LIST: &str = "/api/tickets/instructions";

    fn pair(reply: &Reply) -> (u16, Value) {
        (reply.code, reply.json())
    }

    fn add(kind: &str, place: &str, value: &str) -> InstructionAdd {
        InstructionAdd {
            kind: kind.into(),
            place: place.into(),
            value: value.into(),
            step: None,
            mode: None,
        }
    }

    fn skill(home: &std::path::Path, name: &str) {
        let folder = home.join(".claude/skills").join(name);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("SKILL.md"), "---\nname: x\n---\n").unwrap();
    }

    #[test]
    fn you_add_edit_and_remove_instructions_and_pick_your_session_skill() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the gift flag to orders")]);
        let state = w.s.state();
        skill(&w.s.home(), "my-style");
        skill(&w.s.home(), "prw-pr-implement");
        let rules = w.s.home().join("rules.md");
        std::fs::write(&rules, "Be kind\n").unwrap();
        let server = serve(&w, "instructions");

        let (code, said) =
            pair(&server.instruct_add(&add("text", "", "Use AssertJ, never Hamcrest\n")));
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

        let path = rules.to_string_lossy().to_string();
        let (_, said) = pair(&server.instruct_add(&add("file", "orders", &path)));
        assert_eq!(said["items"][1]["id"], 2, "{said}");
        let (_, said) = pair(&server.instruct_add(&add("skill", "", "my-style")));
        assert_eq!(said["items"][2]["id"], 3, "{said}");

        let missing = if cfg!(windows) {
            r"C:\no\such\file"
        } else {
            "/no/such/file"
        };
        let refused = [
            (
                add("file", "", "rules.md"),
                prw_types::hostpath::HostPath::whole_path_hint(prw_types::System::current())
                    .to_string(),
            ),
            (add("file", "", missing), format!("No file at {missing}")),
            (
                add("skill", "", "prw-pr-implement"),
                "No installed skill named prw-pr-implement".to_string(),
            ),
            (
                add("text", "billing", "x"),
                "billing is not one of your repos".to_string(),
            ),
            (add("text", "", "  "), "Write the text".to_string()),
            (
                add("note", "", "x"),
                "No kind note: file, skill, text".to_string(),
            ),
        ];
        for (req, why) in refused {
            let (code, said) = pair(&server.instruct_add(&req));
            assert_eq!(
                (code, said["message"].as_str()),
                (400, Some(why.as_str())),
                "{req:?}"
            );
        }
        let listed = server.get(LIST).json();
        assert_eq!(listed["items"].as_array().unwrap().len(), 3, "{listed}");

        let (_, said) = pair(&server.instruct_edit(&InstructionEdit {
            id: 1,
            place: "ops".into(),
            value: "Use AssertJ only".into(),
        }));
        assert_eq!(said["ok"], true, "{said}");
        assert_eq!(said["items"][0]["where"], "ops");
        assert_eq!(said["items"][0]["kind"], "text");
        assert_eq!(said["items"][0]["value"], "use-assertj-never-hamcrest");
        assert_eq!(
            std::fs::read_to_string(&kept).unwrap(),
            "Use AssertJ only\n"
        );
        let (code, said) = pair(&server.instruct_edit(&InstructionEdit {
            id: 9,
            place: String::new(),
            value: "x".into(),
        }));
        assert_eq!(code, 400);
        assert_eq!(
            said["message"],
            "That instruction is gone already: Settings shows the list again"
        );

        let (_, said) = pair(&server.instruct_remove(1));
        assert_eq!(said["items"].as_array().unwrap().len(), 2, "{said}");
        assert!(!kept.exists(), "the text's file goes with it");
        assert_eq!(said["items"][0]["id"], 2);

        let (code, said) = pair(&server.instruct_mine("no-such"));
        assert_eq!(code, 400);
        assert_eq!(said["message"], "No installed skill named no-such");
        let (_, said) = pair(&server.instruct_mine("my-style"));
        assert_eq!(
            said["mine"],
            json!({"skill": "my-style", "gone": "", "said": "", "choices": [["", "None"], ["my-style", "my-style"]]}),
            "{said}"
        );
        std::fs::remove_dir_all(w.s.home().join(".claude/skills/my-style")).unwrap();
        let listed = server.get(LIST).json();
        assert_eq!(
            listed["mine"]["gone"], "your skill is gone: my-style",
            "{listed}"
        );
        let (_, said) = pair(&server.instruct_mine(""));
        assert_eq!(said["mine"]["skill"], "", "{said}");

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
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the gift flag to orders")]);
        let folder = w.s.state().join("tickets/PRJ-2121");
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join("jira-comment-PRJ-2121.md"), "Done in #172\n").unwrap();
        std::fs::write(w.s.state().join("tickets/secret.md"), "not yours\n").unwrap();
        let server = serve(&w, "drafts");
        let read = |query: &str| {
            let reply = server.get(&format!("/api/tickets/draft?{query}"));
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
    use crate::common;

    use common::ghworld::{commit_checks, main_runs, node, open_prs, open_prs_with};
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

    fn pr(s: &Sandbox, merged: bool) {
        open_prs(
            s,
            &[(
                167,
                node(
                    167,
                    "me",
                    "PRJ-2 Add the thing",
                    &json!({"merged": merged, "closed": merged}),
                ),
            )],
        );
    }

    fn session_planned(s: &Sandbox) {
        for (event, by) in [("plan", "session:t"), ("written", "session:t")] {
            let run = s.prw(&["state", "move", "step", "PRJ-2", event, "--by", by]);
            assert_eq!(run.code, 0, "{event}: {}", run.err);
        }
    }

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
        common::ticketworld::tab_rows(tab)
            .find(|row| row["key"] == key)
            .unwrap_or_else(|| panic!("{key} is on the tab: {tab:#}"))
    }

    #[test]
    fn an_open_pr_of_yours_moves_a_ticket_to_pending_once_the_check_moved_it_to_pr() {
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
            &moves(("Pending", "auto"), ("—", "auto"), ("—", "auto")),
        );
        session_planned(&s);
        pr(&s, false);
        check(&s);
        assert_eq!(step_of(&s), "pr", "the check follows a PR of yours");
        let one = [(
            "/rest/api/3/issue/PRJ-2/transitions".to_string(),
            "21".to_string(),
        )];
        assert_eq!(sent(&jira), one, "the PR is one transition");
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
            &moves(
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
        let shown = tab(&s);
        reads(&shown, "tickets");
        assert_eq!(shown["groups"][0]["title"], "Sprint 42");
        assert_eq!(row(&shown, "PRJ-1")["status"], "In Progress");
        let text = s.prw(&["tickets"]).out;
        assert!(text.contains("PRJ-1 In Progress"), "{text}");
        assert_eq!(
            row(&shown, "PRJ-2")["now"]["text"],
            "#167 open · waits for approval"
        );
        assert_eq!(row(&shown, "PRJ-3")["status"], "Done");
        assert_eq!(row(&shown, "PRJ-2")["points"], "3 pts");
        check(&s);
        assert_eq!(jira.writes().len(), 2);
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
        let shown = server.ticket_moves_read().json();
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
            &moves(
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

    const CLOSE: (&str, &str, &str, &str) = ("31", "Close", "Closed", "done");
    const DROP: (&str, &str, &str, &str) = ("61", "Drop", "Won't Do", "done");
    const REOPEN: (&str, &str, &str, &str) = ("71", "Reopen", "Reopened", "indeterminate");
    const DEPLOY: (&str, &str, &str, &str) = ("81", "Deploy", "Deployed on DEV", "indeterminate");

    fn no_pending() -> String {
        transitions(&[CLOSE, DROP, REOPEN, DEPLOY])
    }

    fn blocked_world(read: &[&str], offered: &[String]) -> (FakeJira, Sandbox) {
        let at = |status: &str| {
            issue(
                "PRJ-2",
                "Add the thing",
                "Task",
                (status, "indeterminate"),
                Some("active"),
            )
        };
        let mut routes = base(&[]);
        for status in read {
            routes.push((format!("{SEARCH} ~currentUser"), page(&[at(status)])));
        }
        routes.extend([
            (format!("{SEARCH} ~parent in"), page(&[])),
            (format!("{SEARCH} ~project = "), page(&[])),
            (
                "GET /rest/api/3/issue/PRJ-2?fields=status,issuetype,project".into(),
                ticket_status("Blocked", "indeterminate"),
            ),
            (
                "GET /rest/api/3/issue/PRJ-2/comment?startAt=0&maxResults=100&orderBy=-created"
                    .into(),
                status_comment("Yes"),
            ),
            (
                "POST /rest/api/3/issue/PRJ-2/transitions".into(),
                String::new(),
            ),
        ]);
        for body in offered {
            routes.push((
                "GET /rest/api/3/issue/PRJ-2/transitions".into(),
                body.clone(),
            ));
        }
        routes.extend(board());
        let jira = start(&routes);
        let s = sandbox(
            &jira,
            &moves(("—", "auto"), ("Closed", "auto"), ("Ready to Test", "auto")),
        );
        let work = s.state().join("tickets").join("PRJ-2");
        std::fs::create_dir_all(&work).unwrap();
        std::fs::write(
            work.join("plan.md"),
            "Repo: orders\nBy hand: walk the flow\n",
        )
        .unwrap();
        merged(&s);
        (jira, s)
    }

    #[test]
    fn your_call_with_no_change_logs_once() {
        let (jira, s) = blocked_world(&["Blocked"], &[no_pending()]);
        check(&s);
        check(&s);
        assert_eq!(step_of(&s), "your_call");
        let log = std::fs::read_to_string(s.state().join("logs/state-machine.log")).unwrap();
        assert_eq!(
            log.matches("PRJ-2: Moving in Jira → Your call").count(),
            1,
            "{log}"
        );
        assert_eq!(log.matches("PRJ-2: Your call →").count(), 0, "{log}");
        assert!(jira.writes().is_empty(), "{:?}", jira.writes());
    }

    #[test]
    fn your_call_ends_at_done_when_jira_is_moved_by_hand() {
        let (jira, s) = blocked_world(&["Blocked", "Pending"], &[no_pending()]);
        check(&s);
        assert_eq!(step_of(&s), "your_call");
        check(&s);
        assert_eq!(step_of(&s), "done");
        assert!(jira.writes().is_empty(), "{:?}", jira.writes());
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
            let s = sandbox(
                &jira,
                &moves(("—", "auto"), ("—", "auto"), ("Ready to Test", "auto")),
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
                &moves(("—", "auto"), ("—", "auto"), ("Ready to Test", "auto")),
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
                &moves(("—", "auto"), ("—", "auto"), ("Ready to Test", how)),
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
                &moves(("Pending", "ask"), ("—", "auto"), ("—", "auto")),
            );
            session_planned(&s);
            pr(&s, false);
            session_opened_pr(&s);
            check(&s);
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
                .ticket_press(
                    prw_action::action::TicketWord::JiraMove,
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
            &moves(("—", "auto"), ("—", "auto"), ("Ready to Test", "ask")),
        );
        (jira, s)
    }

    fn held_world(how: &str) -> (FakeJira, Sandbox) {
        held_world_of(how, false)
    }

    fn held_world_of(how: &str, subtask: bool) -> (FakeJira, Sandbox) {
        held_world_noted(how, subtask, &[status_comment("Yes")])
    }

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
            &moves(("—", "auto"), ("—", "auto"), ("Ready to Test", how)),
        );
        session_planned(&s);
        pr(&s, false);
        session_opened_pr(&s);
        (jira, s)
    }

    fn merged_with_run(s: &Sandbox, conclusion: &str) {
        merged_pr(s, conclusion);
        at_moving(s);
    }

    fn merged_pr(s: &Sandbox, conclusion: &str) {
        merged_pr_with(s, conclusion, vec![]);
    }

    fn merged_pr_with(s: &Sandbox, conclusion: &str, mut more: Vec<Value>) {
        let runs = if conclusion == "none" {
            json!([])
        } else {
            let (status, conclusion) = match conclusion {
                "" => ("in_progress", Value::Null),
                done => ("completed", json!(done)),
            };
            json!([{"name": "build", "status": status, "conclusion": conclusion,
                "url": "https://ci.test/run/9", "sha": "a167abc1234", "started": null,
                "completed": "2026-11-12T10:40:00Z"}])
        };
        let merged = node(
            167,
            "me",
            "PRJ-2 Add the thing",
            &json!({"merged": true, "closed": true, "mergeCommit": {"oid": "a167abc1234"},
                "mergedAt": "2026-11-12T10:33:00Z"}),
        );
        more.push(commit_checks("a167abc1234", &runs));
        open_prs_with(s, &[(167, merged)], more);
    }

    fn red_merge_then_main_at(s: &Sandbox, later: &str, read_at: &str) {
        let main = main_runs(&json!([{"name": "build", "status": "completed",
            "conclusion": later, "url": "https://ci.test/run/12", "sha": "b168def5678",
            "started": null, "completed": read_at}]));
        merged_pr_with(s, "failure", vec![main]);
        at_moving(s);
        let run = s.prw_with(&[("PRW_NOW", read_at)], "", &["check", "--once", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
    }

    fn holds_on_the_red_merge_run(jira: &FakeJira, s: &Sandbox, how: &str) {
        let shown = tab(s);
        let said = &row(&shown, "PRJ-2")["jira"];
        assert!(said["ask"].is_null(), "{how}: {shown:#}");
        assert_eq!(said["text"], "Main's run build is red on a167abc.", "{how}");
        assert_eq!(said["href"], "https://ci.test/run/9", "{how}");
        assert_eq!(step_of(s), "moving_jira", "{how}");
        assert!(jira.writes().is_empty(), "{how}: nothing sent");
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
                said["text"], "Waits for main's run of a167abc · its build job running",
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

    fn comment_without_for_qa() -> String {
        json!({"total": 1, "comments": [{"id": "5", "created": "2026-10-28T09:00:00.000+0000", "author": {"displayName": "Me"},
        "body": {"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Status\nDone."}]}]}}]})
        .to_string()
    }

    fn no_comment() -> String {
        json!({"total": 0, "comments": []}).to_string()
    }

    fn asks_for_the_note(jira: &FakeJira, s: &Sandbox, link: &str, why: &str) {
        let shown = tab(s);
        let said = &row(&shown, "PRJ-2")["jira"];
        assert_eq!(said["text"], NO_NOTE, "{why}: {shown:#}");
        assert_eq!(said["ask"]["note"], true, "{why}: {shown:#}");
        assert_eq!(said["ask"]["point"], "story", "{why}: {shown:#}");
        assert_eq!(said["href"], link, "{why}: {shown:#}");
        assert!(
            sent(jira)
                .iter()
                .all(|(path, _)| !path.ends_with("/transitions")),
            "{why}: nothing moved"
        );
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
                assert_eq!(
                    jira.writes().len(),
                    usize::from(!*has_comment),
                    "{how}, {why}: only a missing status comment is posted"
                );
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
            .ticket_press(
                prw_action::action::TicketWord::JiraMove,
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
        let empty = skill_status_comment(&[]);
        let (jira, s) = held_world_noted(
            "auto",
            false,
            &[empty.clone(), empty.clone(), written.clone()],
        );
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
        let (jira, s) = held_world_noted("ask", false, &[empty.clone(), empty, written]);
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
            said["text"], "Waits for main's run of a167abc · its build job running",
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
            "Waits for main's run of a167abc · its build job running"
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
            assert_eq!(said["text"], "Main's run build is red on a167abc.", "{how}");
            assert_eq!(said["href"], "https://ci.test/run/9", "{how}");
            assert!(jira.writes().is_empty(), "{how}: nothing sent");
        }
    }

    #[test]
    fn a_later_green_run_of_main_moves_a_story_past_its_red_merge_run() {
        for how in ["ask", "auto"] {
            let (jira, s) = held_world(how);
            red_merge_then_main_at(&s, "success", "2026-11-12T10:35:00Z");
            let shown = tab(&s);
            let said = &row(&shown, "PRJ-2")["jira"];
            let text = said["text"].as_str().unwrap_or("");
            assert!(!text.contains("is red"), "{how}: {shown:#}");
            if how == "ask" {
                assert_eq!(said["ask"]["point"], "story", "{shown:#}");
                assert!(jira.writes().is_empty(), "asked, nothing sent");
            } else {
                assert_eq!(
                    sent(&jira),
                    [(
                        "/rest/api/3/issue/PRJ-2/transitions".to_string(),
                        "41".to_string()
                    )]
                );
                assert_eq!(step_of(&s), "done");
            }
        }
    }

    #[test]
    fn a_green_run_of_main_read_within_a_minute_of_the_merge_moves_nothing() {
        for how in ["ask", "auto"] {
            let (jira, s) = held_world(how);
            red_merge_then_main_at(&s, "success", "2026-11-12T10:33:30Z");
            holds_on_the_red_merge_run(&jira, &s, how);
        }
    }

    #[test]
    fn a_later_red_run_of_main_still_holds_the_story_on_its_merge_run() {
        for how in ["ask", "auto"] {
            let (jira, s) = held_world(how);
            red_merge_then_main_at(&s, "failure", "2026-11-12T10:35:00Z");
            holds_on_the_red_merge_run(&jira, &s, how);
        }
    }

    #[test]
    fn a_lone_task_waits_at_moving_in_jira_for_mains_run_then_moves_and_is_done() {
        let (jira, s) = held_world("auto");
        merged_with_run(&s, "");
        check(&s);
        assert_eq!(step_of(&s), "moving_jira");
        let shown = tab(&s);
        let said = &row(&shown, "PRJ-2")["jira"];
        assert_eq!(
            said["text"], "Waits for main's run of a167abc · its build job running",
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
            let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
            db.write(|tx| {
                tx.exec(
                "INSERT OR REPLACE INTO serve (name, value) VALUES (?1, ?2)",
                [
                    "note:ticket-work:PRJ-2".to_string(),
                    json!({"repo": "orders", "folder": s.state().join("orders"), "branch": "PRJ-2"})
                        .to_string(),
                ],
            )
            })
            .unwrap();
            let runs = json!([{"name": "test", "status": status, "conclusion": null,
                "url": "https://ci.test/run/77", "sha": "6cb88fb1234",
                "started": "2026-11-16T14:47:00Z", "completed": null}]);
            let merged = node(
                167,
                "me",
                "PRJ-2 Add the thing",
                &json!({"merged": true, "closed": true, "mergeCommit": {"oid": "6cb88fb1234"},
                    "mergedAt": "2026-11-16T14:46:00Z"}),
            );
            open_prs_with(
                &s,
                &[(167, merged)],
                vec![commit_checks("6cb88fb1234", &runs)],
            );
            at_moving(&s);
            let run = s.prw_with(&env, "", &["check", "--once", "--json"]);
            assert_eq!(run.code, 0, "{status}: {}", run.err);

            let shown = tab(&s);
            let item = row(&shown, "PRJ-2");
            let expected =
                format!("Waits for main's run of 6cb88fb · its test job {doing} since 14:47");
            assert_eq!(item["jira"]["text"], expected, "{status}: {shown:#}");
            assert_eq!(
                item["jira"]["href"], "https://ci.test/run/77",
                "{status}: {shown:#}"
            );
            assert_eq!(
                item["card"]["say"],
                format!(
                    "moving in Jira · waits for main's run of 6cb88fb · its test job {doing} since 14:47"
                ),
                "{status}: {shown:#}"
            );
        }
    }

    #[test]
    fn a_hand_move_ahead_is_left_alone_and_the_step_goes_to_done() {
        let ahead = ("Verified on Dev", "indeterminate");
        let (jira, s) = story_world(&[ahead, ahead], ahead, &["Yes"], true);
        merged_with_run(&s, "success");
        check(&s);
        assert!(jira.writes().is_empty(), "{:?}", jira.writes());
        assert_eq!(step_of(&s), "done");
    }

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
        ]);
        routes.extend(board());
        let jira = start(&routes);
        let s = sandbox(
            &jira,
            &moves(("—", "auto"), ("—", "auto"), ("Ready to Test", "auto")),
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
            &moves(("—", "auto"), ("Closed", "auto"), ("Ready to Test", "ask")),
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

    #[test]
    fn not_now_on_one_of_two_moves_still_asks_the_other() {
        let jira = start(&subtask_routes(("Pending", "indeterminate")));
        let s = sandbox(
            &jira,
            &moves(("—", "auto"), ("Closed", "ask"), ("Ready to Test", "ask")),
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
            .ticket_press(
                prw_action::action::TicketWord::JiraMove,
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

    #[test]
    fn a_subtask_done_by_jiras_word_still_owes_its_storys_move() {
        let jira = start(&subtask_routes(("Closed", "done")));
        let s = sandbox(
            &jira,
            &moves(("—", "auto"), ("Closed", "auto"), ("Ready to Test", "ask")),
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
            &moves(("—", "auto"), ("Closed", "auto"), ("Ready to Test", "auto")),
        );
        at_moving(&s);
        merged_with_run(&s, "success");
        check(&s);
        assert!(jira.writes().is_empty(), "{:?}", jira.writes());
        assert_eq!(step_of(&s), "done");
    }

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
        let shown = tab(&s);
        assert!(row(&shown, "PRJ-2")["jira"]["ask"].is_object(), "{shown:#}");
        assert!(jira.writes().is_empty());
        let server = Server::start(&s, &[]);
        let said = server
            .ticket_press(
                prw_action::action::TicketWord::JiraMove,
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
            "Main's run build is red on a167abc."
        );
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
            &json!({"merged": true, "closed": true, "mergeCommit": {"oid": "a167abc1234"},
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
            .ticket_press(
                prw_action::action::TicketWord::JiraMove,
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
        let (_jira, s) = story_world(&[at, at], at, &["Yes", "Yes", "No"], true);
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
            (["Yes", "Yes", "Yes"], "asks to move"),
            (["Yes", "Yes", "fail"], "its status comment was not read"),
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

    fn full_world(subtask: bool, row: (&str, &str), qa: &str, full: bool) -> (FakeJira, Sandbox) {
        full_world_with(subtask, row, &status_comment(qa), full)
    }

    fn full_world_with(
        subtask: bool,
        row: (&str, &str),
        note: &str,
        full: bool,
    ) -> (FakeJira, Sandbox) {
        full_world_open(subtask, row, note, full, Sub::None)
    }

    #[derive(Clone, Copy, PartialEq)]
    enum Sub {
        None,
        Open,
        Later,
    }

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
        let s = sandbox_full(&jira, &moves(("—", "auto"), merge, story), full);
        merged(&s);
        (jira, s)
    }

    fn hand_world(
        subtask: bool,
        hand: Option<(&str, &str)>,
        plan_line: Option<&str>,
        qa: &str,
    ) -> (FakeJira, Sandbox) {
        hand_world_at("In Progress", subtask, hand, plan_line, qa)
    }

    fn hand_world_at(
        at: &str,
        subtask: bool,
        hand: Option<(&str, &str)>,
        plan_line: Option<&str>,
        qa: &str,
    ) -> (FakeJira, Sandbox) {
        let mut mine = vec![issue(
            "PRJ-2",
            "Add the thing",
            if subtask { "Sub-task" } else { "Task" },
            (
                at,
                if at == "Closed" {
                    "done"
                } else {
                    "indeterminate"
                },
            ),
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
                ticket_status(at, "indeterminate"),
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
        if let Some((status, how)) = hand {
            rows["hand"] = json!({"status": status, "how": how});
        }
        let s = sandbox_full(&jira, &rows, false);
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
            let moved: &[&str] = if subtask { &[] } else { &["51"] };
            assert_eq!(sent_to(&jira), moved, "subtask {subtask}, QA says {qa}");
        }
    }

    fn local_result(s: &Sandbox, parts: &Value) {
        let work = s.state().join("tickets").join("PRJ-2");
        std::fs::create_dir_all(&work).unwrap();
        std::fs::write(work.join("local.json"), json!({"parts": parts}).to_string()).unwrap();
    }

    #[test]
    fn a_local_work_that_passed_every_part_moves_the_merged_ticket_by_its_merge_row() {
        let parts = json!([{"part": "sign in", "result": "pass", "why": "ok"}]);
        for (subtask, qa, moved) in [(true, "Yes", "31"), (false, "No", "31")] {
            let (jira, s) = hand_world(subtask, None, Some("By hand: walk the flow"), qa);
            local_result(&s, &parts);
            check(&s);
            assert_eq!(sent_to(&jira), [moved], "subtask {subtask}, QA says {qa}");
            assert_eq!(left_lines(&s), 0);
            assert!(!tab(&s).to_string().contains("Your own task"));
        }
    }

    #[test]
    fn a_local_work_that_left_a_yours_part_asks_to_close_the_subtask() {
        let parts = json!([
            {"part": "sign in", "result": "pass", "why": "ok"},
            {"part": "walk the staging flow", "result": "yours", "why": "no sign-in"}
        ]);
        let (jira, s) = hand_world(true, None, Some("By hand: sign in, walk the flow"), "Yes");
        local_result(&s, &parts);
        check(&s);
        assert_eq!(sent_to(&jira), Vec::<String>::new());
        let tab = tab(&s).to_string();
        assert!(tab.contains("Close PRJ-2? Its by-hand checks go"), "{tab}");
        assert!(
            tab.contains("Yours: walk the staging flow. Then close PRJ-2 in Jira."),
            "{tab}"
        );
        assert!(!tab.contains("Yours: sign in"), "{tab}");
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
        assert_eq!(sent_to(&jira), Vec::<String>::new());
    }

    const LEFT: &str = "PRJ-2: left in Pending, a part by hand is left: walk the flow";

    fn left_lines(s: &Sandbox) -> usize {
        std::fs::read_to_string(s.state().join("logs/actions.log"))
            .unwrap_or_default()
            .matches("left in Pending")
            .count()
    }

    #[test]
    fn a_merged_ticket_already_at_its_hand_status_says_so_once_and_is_your_task() {
        let line = Some("By hand: walk the flow");
        let (jira, s) = hand_world_at("Pending", true, None, line, "Yes");
        check(&s);
        assert!(jira.writes().is_empty(), "{:?}", jira.writes());
        let log = std::fs::read_to_string(s.state().join("logs/actions.log")).unwrap();
        assert!(log.contains(LEFT), "{log}");
        let tab = tab(&s).to_string();
        assert!(tab.contains("Yours · 1 step left: walk the flow"), "{tab}");
        check(&s);
        assert_eq!(left_lines(&s), 1);
    }

    fn plan_hand(s: &Sandbox) {
        let work = s.state().join("tickets").join("PRJ-2");
        std::fs::create_dir_all(&work).unwrap();
        std::fs::write(
            work.join("plan.md"),
            "Repo: orders\nBy hand: walk the flow\n",
        )
        .unwrap();
    }

    fn at_done(at: &str) -> (FakeJira, Sandbox) {
        let (jira, s) = hand_world_at(at, true, None, None, "Yes");
        for _ in 0..3 {
            if step_of(&s) == "done" {
                break;
            }
            check(&s);
        }
        assert_eq!(step_of(&s), "done");
        (jira, s)
    }

    #[test]
    fn a_hand_part_is_noted_when_the_hand_row_moves_nothing() {
        let line = Some("By hand: walk the flow");
        let (jira, s) = hand_world(false, Some(("—", "auto")), line, "Yes");
        check(&s);
        assert!(jira.writes().is_empty(), "{:?}", jira.writes());
        assert_eq!(step_of(&s), "done");
        let log = std::fs::read_to_string(s.state().join("logs/actions.log")).unwrap();
        assert!(
            log.contains("PRJ-2: left in In Progress, a part by hand is left: walk the flow"),
            "{log}"
        );
    }

    #[test]
    fn a_done_ticket_with_a_hand_part_gets_its_note_at_the_next_check() {
        let (jira, s) = at_done("Pending");
        let writes = jira.writes().len();
        plan_hand(&s);
        check(&s);
        assert_eq!(jira.writes().len(), writes);
        assert_eq!(left_lines(&s), 1);
        let tab = tab(&s).to_string();
        assert!(tab.contains("Yours · 1 step left: walk the flow"), "{tab}");
        assert!(!tab.contains("Done · nobody"), "{tab}");
        let list = s.prw(&["state", "list", "step"]).out;
        assert!(list.contains("Done"), "{list}");
        assert!(!list.contains("· nobody"), "{list}");
        assert!(list.contains("· you"), "{list}");
        check(&s);
        assert_eq!(left_lines(&s), 1);
    }

    #[test]
    fn a_done_ticket_in_jira_done_gets_no_note() {
        let (_jira, s) = at_done("Closed");
        plan_hand(&s);
        check(&s);
        assert_eq!(left_lines(&s), 0);
        assert!(!tab(&s).to_string().contains("Yours:"));
    }

    #[test]
    fn a_done_ticket_reads_as_today_with_no_hand_line_or_a_passed_local_work() {
        let (_jira, s) = at_done("Pending");
        check(&s);
        assert_eq!(left_lines(&s), 0);
        plan_hand(&s);
        local_result(
            &s,
            &json!([{"part": "sign in", "result": "pass", "why": "ok"}]),
        );
        check(&s);
        assert_eq!(left_lines(&s), 0);
        assert!(!tab(&s).to_string().contains("Yours:"));
    }

    #[test]
    fn a_merged_ticket_moved_to_its_hand_status_says_so_once() {
        let line = Some("By hand: walk the flow");
        let (_jira, s) = hand_world(false, None, line, "Yes");
        check(&s);
        assert_eq!(left_lines(&s), 1);
    }

    #[test]
    fn a_merged_ticket_with_no_part_by_hand_says_nothing_of_it() {
        let (_jira, s) = hand_world_at("Closed", false, None, None, "Yes");
        check(&s);
        assert_eq!(left_lines(&s), 0);
        assert!(!tab(&s).to_string().contains("Your own task"));
    }

    fn asked_on_row(s: &Sandbox) -> bool {
        tab(s).to_string().contains("Move it to")
    }

    #[test]
    fn fully_automatic_moves_a_merged_ticket_with_no_ask_whatever_its_row_says() {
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
            let db = prw_store::store::open(&s.state().join("pr-watch.db")).unwrap();
            db.write(|tx| {
                tx.exec(
                "INSERT OR REPLACE INTO serve (name, value) VALUES ('note:jira-move:PRJ-2', ?1)",
                prw_store::store::params![note.to_string()],
            )
            })
            .unwrap();
            check(&s);
            let kept: Option<String> = db
                .rx()
                .query_row(
                    "SELECT value FROM serve WHERE name = 'note:jira-move:PRJ-2'",
                    [],
                    |one| one.get(0),
                )
                .ok();
            let state =
                kept.map(|text| serde_json::from_str::<Value>(&text).unwrap()["state"].clone());
            assert_eq!(state, stays.then(|| json!("stuck")), "{at}, board {board}");
            assert_eq!(
                step_of(&s),
                if stays { "your_call" } else { "done" },
                "{at}, board {board}"
            );
            assert!(jira.writes().is_empty());
        }
    }
}

mod tickets_last_list {
    use crate::common;

    use common::ghworld::open_prs;
    use common::jiraworld::{base, page, start, SEARCH};
    use common::server::Server;
    use common::ticketworld::{ticket, world};
    use common::World;
    use prw_types::clock;
    use serde_json::{json, Value};
    use testkit::FakeJira;

    const FIRST: &str = "2026-10-30T03:17:00Z";

    fn jira_of(first: &[Value], then: &[Value]) -> FakeJira {
        let mut routes = base(first);
        for _ in 0..4 {
            routes.extend([(SEARCH.into(), page(then)), (SEARCH.into(), page(&[]))]);
        }
        start(&routes)
    }

    fn kept_world(jira: &FakeJira) -> (World, Server) {
        let w = world(jira);
        open_prs(&w.s, &[]);
        *w.now.borrow_mut() = FIRST.into();
        let run = w.run(&[], "", &["check", "--once", "--json"]);
        assert_eq!(run.code, 0, "{}", run.err);
        let server = Server::start(&w.s, &[]);
        (w, server)
    }

    fn check_steps(w: &World, ended: bool) {
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        let now = clock::now();
        let round = json!({"startedAt": clock::stamp(now - 60), "endedAt": ended.then(|| clock::stamp(now)),
        "prs": [], "steps": []});
        db.write(|tx| {
            tx.exec(
                "INSERT INTO serve (name, value) VALUES ('check-steps', ?1)
         ON CONFLICT (name) DO UPDATE SET value = excluded.value",
                [round.to_string()],
            )
        })
        .unwrap();
    }

    fn tab(server: &Server) -> Value {
        server.get("/api/tickets").json()
    }

    fn keys(tab: &Value) -> Vec<String> {
        common::ticketworld::tab_rows(tab)
            .map(|row| row["key"].as_str().unwrap().to_string())
            .collect()
    }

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
        let (before, got) = (clock::now(), server.ticket_tab_read(false).json());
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
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        let round = json!({"startedAt": clock::stamp(clock::now() - 3 * 3600), "endedAt": null, "prs": [], "steps": []});
        db.write(|tx| {
            tx.exec(
                "INSERT INTO serve (name, value) VALUES ('check-steps', ?1)",
                [round.to_string()],
            )
        })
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
        let (before, got) = (clock::now(), server.ticket_tab_read(false).json());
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

    fn kept_at(w: &World, ago: Option<i64>) -> String {
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        let sql = "SELECT value FROM serve WHERE name = 'tickets-read-head'";
        let mut read: Value = serde_json::from_str(
            &db.rx()
                .query_row(sql, [], |r| r.get::<_, String>(0))
                .unwrap(),
        )
        .unwrap();
        if let Some(ago) = ago {
            read["at"] = json!(clock::stamp(clock::now() - ago));
            db.write(|tx| {
                tx.exec(
                    "UPDATE serve SET value = ?1 WHERE name = 'tickets-read-head'",
                    [read.to_string()],
                )
            })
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
        server.ticket_tab_read(false).json();
        assert_eq!(jira.seen().len(), before, "the opening skips a young read");
        assert_eq!(kept_at(&w, None), young);
        server.ticket_tab_read(true).json();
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
        let got = server.ticket_tab_read(true).json();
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
}

mod tickets_my_session {
    use crate::common;

    use common::ghworld::{answer, node, open_prs_with};
    use common::jiraworld::issue;
    use common::ticketworld::{check, kept, row, serve, setup, sub, ticket};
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
            ticket("PRJ-1", "Add the gift flag to orders"),
            ticket("PRJ-2", "Plan this one orders"),
            ticket("PRJ-5", "A story with subtasks orders"),
            sub("PRJ-51", ("To Do", "new"), "PRJ-5"),
            done,
        ]);
        skill(&w.s.home(), "my-style");
        std::fs::create_dir_all(w.s.home().join("Workspace/orders")).unwrap();
        let server = serve(&w, "mine");

        assert_eq!(row(&w, "PRJ-1")["menu"], json!([]));
        let refused = server
            .ticket_press(
                prw_action::action::TicketWord::Mine,
                &json!({"key": "PRJ-1"}),
            )
            .json();
        assert_eq!(refused["ok"], false, "{refused}");
        assert_eq!(
            refused["message"],
            "Pick your skill first: Settings › Tickets › Start in my session"
        );

        let picked = server.instruct_mine("my-style").json();
        assert_eq!(picked["ok"], true, "{picked}");
        let start = menu("Start in my session", "mine");
        assert_eq!(row(&w, "PRJ-1")["menu"], start);
        assert_eq!(row(&w, "PRJ-5")["menu"], start, "a story");
        assert_eq!(row(&w, "PRJ-51")["menu"], json!([]), "never a subtask");
        assert_eq!(row(&w, "PRJ-6")["menu"], json!([]), "never a Done ticket");

        let begun = server
            .ticket_press(
                prw_action::action::TicketWord::Start,
                &json!({"key": "PRJ-2"}),
            )
            .json();
        assert_eq!(begun["ok"], true, "{begun}");
        w.launches("mine", 1);
        assert_eq!(row(&w, "PRJ-2")["menu"], json!([]));
        let refused = server
            .ticket_press(
                prw_action::action::TicketWord::Mine,
                &json!({"key": "PRJ-2"}),
            )
            .json();
        assert_eq!(
            refused["message"],
            "PR Watch's session is on PRJ-2: Stop it on its card first"
        );

        let opened = server
            .ticket_press(
                prw_action::action::TicketWord::Mine,
                &json!({"key": "PRJ-1"}),
            )
            .json();
        assert_eq!(opened["ok"], true, "{opened}");
        let prompt =
            |launched: &Value| launched["args"].as_array().unwrap().last().unwrap().clone();
        let said: Vec<Value> = w.launches("mine", 2).iter().map(prompt).collect();
        assert!(said.contains(&json!("let's work on PRJ-1")), "{said:?}");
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
            json!({"act": "unclaim", "label": "Claim", "primary": false, "title": "PR Watch plans it again."}),
            "the claim can be given back"
        );
        let screen = server.get(&format!(
            "/api/sessions/screen?id={}",
            yours["id"].as_str().unwrap()
        ));
        assert_eq!(screen.code, 200, "{}", screen.body);
        let again = server
            .ticket_press(
                prw_action::action::TicketWord::Mine,
                &json!({"key": "PRJ-1"}),
            )
            .json();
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
            ticket("PRJ-1", "Add the gift flag to orders"),
            progressing,
            ticket("PRJ-3", "A teammate has orders"),
        ]);
        let refs = |names: &[&str]| {
            json!({"data": {"repository": {"k0": {"nodes": names.iter().map(|name| json!({"name": name})).collect::<Vec<_>>()}}}})
        .to_string()
        };
        let by_ana = (40, node(40, "ana", "PRJ-3 Do the thing", &json!({})));
        open_prs_with(
            &w.s,
            &[by_ana],
            vec![
                answer(
                    &["api", "graphql"],
                    &["name=orders", "refPrefix"],
                    &refs(&["feature/prj-2-void", "feature/prj-20-other"]),
                ),
                answer(&["api", "graphql"], &["name=ops", "refPrefix"], &refs(&[])),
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
        let refused = server
            .ticket_press(
                prw_action::action::TicketWord::Start,
                &json!({"key": "PRJ-3"}),
            )
            .json();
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

mod tickets_on_prs {
    use crate::common;

    use common::ticketworld::{check, github, serve, setup, ticket};
    use serde_json::json;

    #[test]
    fn a_start_refused_for_a_pr_on_the_ticket_names_the_pr_and_leaves_one_line_in_the_log() {
        let (w, _jira) = setup(&[ticket("PRJ-3003", "Add the gift flag")]);
        github(&w, &[(167, "PRJ-3003", "open")]);
        check(&w, "2026-11-02T09:00:00Z");
        assert_eq!(w.s.prw_with(&[], "", &["logs", "rotate"]).code, 0);
        let server = serve(&w, "refused");

        let refused = server
            .ticket_press(
                prw_action::action::TicketWord::Start,
                &json!({"key": "PRJ-3003"}),
            )
            .json();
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

mod tickets_page_answers {
    use crate::common;

    use common::server::Server;
    use common::ticketworld::{kept, row, serve, setup, ticket};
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

    fn said(w: &World) -> (String, String, String) {
        let card = row(w, KEY)["card"].clone();
        let text = |field: &str| card[field].as_str().unwrap_or("<missing>").to_string();
        (text("owner"), text("say"), text("tone"))
    }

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
        let (w, _jira) = setup(&[ticket(KEY, "Add the gift flag to orders")]);
        let server = serve(&w, "page-says");
        assert_eq!(
            server
                .ticket_press(prw_action::action::TicketWord::Start, &json!({"key": KEY}))
                .json()["ok"],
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
        let (w, _jira) = setup(&[ticket(KEY, "Add the gift flag to orders")]);
        let server = serve(&w, "page-yours");
        assert_eq!(
            server
                .ticket_press(prw_action::action::TicketWord::Start, &json!({"key": KEY}))
                .json()["ok"],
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

        let stopped = server
            .ticket_press(prw_action::action::TicketWord::Stop, &json!({"key": KEY}))
            .json();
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
        let (w, _jira) = setup(&[ticket(KEY, "Add the gift flag to orders")]);
        let server = serve(&w, "page-groups");

        let before = groups(&server, KEY);
        assert!(before["tickets"].is_object(), "{before}");
        assert_eq!(before["tickets"][KEY]["running"], false);
        assert_eq!(before["tickets"][KEY]["card"], Value::Null);

        assert_eq!(
            server
                .ticket_press(prw_action::action::TicketWord::Start, &json!({"key": KEY}))
                .json()["ok"],
            true
        );
        let got = groups(&server, &format!("{KEY},PRJ-6999"));
        let found = got["tickets"].as_object().expect("a map by key");
        let group = &found[KEY];
        assert_eq!(group["key"], KEY);
        assert_eq!(group["running"], true, "a plan session lives");
        assert_eq!(group["card"]["stop"], true);
        assert_eq!(group["card"]["owner"], NOT_YOU);
        assert_eq!(group["listed"], true);
        assert_eq!(found["PRJ-6999"]["listed"], false);
        assert_eq!(found["PRJ-6999"]["running"], false);
        assert_eq!(found["PRJ-6999"]["story"], "PRJ-6999");

        let stopped = server
            .ticket_press(prw_action::action::TicketWord::Stop, &json!({"key": KEY}))
            .json();
        assert_eq!(stopped["ok"], true, "{stopped}");
        assert_eq!(groups(&server, KEY)["tickets"][KEY]["running"], false);
        server.stop();
    }

    #[test]
    fn a_plan_rows_stop_moves_the_step_to_stopped() {
        let (w, _jira) = setup(&[ticket(KEY, "Stop from Sessions sheet")]);
        let server = serve(&w, "plan-stop-row");
        assert_eq!(
            server
                .ticket_press(prw_action::action::TicketWord::Start, &json!({"key": KEY}))
                .json()["ok"],
            true
        );
        let sheet = server.api("GET", "/api/sessions", &json!({}));
        let body = sheet.json();
        let row = body["rows"]
            .as_array()
            .and_then(|rows| rows.iter().find(|one| one["key"] == KEY))
            .unwrap_or_else(|| panic!("no plan row in {body}"));
        assert_eq!(row["can"]["end"], "ticket-stop", "{row}");
        let ticket_key = row["key"].as_str().unwrap_or_default();
        let key = ticket_key.split('@').next().unwrap_or(ticket_key);
        let stopped = server
            .ticket_press(prw_action::action::TicketWord::Stop, &json!({"key": key}))
            .json();
        assert_eq!(stopped["ok"], true, "{stopped}");
        assert_eq!(kept(&w, KEY)["state"], "stopped");
        server.stop();
    }

    fn start(w: &World, server: &Server) {
        assert_eq!(
            server
                .ticket_press(prw_action::action::TicketWord::Start, &json!({"key": KEY}))
                .json()["ok"],
            true
        );
        wait_until_started(w);
    }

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
        let (w, _jira) = setup(&[ticket(KEY, "Add the gift flag to orders")]);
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
        let (w, _jira) = setup(&[ticket(KEY, "Add the gift flag to orders")]);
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

mod tickets_plan_card {
    use crate::common;

    use common::ticketworld::{row, serve, setup, ticket};
    use serde_json::json;

    #[test]
    fn the_card_shows_the_repo_lines_the_untested_tests_and_the_criteria_of_the_plan() {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the gift flag to orders")]);
        let server = serve(&w, "card");
        assert_eq!(
            server
                .ticket_press(
                    prw_action::action::TicketWord::Start,
                    &json!({"key": "PRJ-2121"})
                )
                .json()["ok"],
            true
        );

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
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ticketworld::{row, say, serve, setup, ticket};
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
        words.iter().map(std::string::ToString::to_string).collect()
    }

    fn card(w: &common::World) -> Value {
        row(w, "PRJ-3001")["card"]["questions"][0].clone()
    }

    fn mark(server: &common::server::Server, marks: &Value) -> Value {
        server
            .ticket_press(
                prw_action::action::TicketWord::Mark,
                &json!({"key": "PRJ-3001", "marks": marks}),
            )
            .json()
    }

    #[test]
    fn a_round_asked_again_keeps_your_answers_and_goes_again_at_your_next_press() {
        let (w, _jira) = setup(&[ticket("PRJ-3001", "Add the gift flag")]);
        let server = serve(&w, "round");
        let started = server
            .ticket_press(
                prw_action::action::TicketWord::Start,
                &json!({"key": "PRJ-3001"}),
            )
            .json();
        assert_eq!(started["ok"], true, "{started}");
        w.launches("round", 1);
        round(&w, &[]);
        let typed = || std::fs::read_to_string(w.log("round")).unwrap_or_default();
        let marked = mark(
            &server,
            &json!([{"n": 0, "accept": true}, {"n": 1, "text": "In the orders table"}]),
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
        let more = mark(&server, &json!([{"n": 1, "text": "In orders"}]));
        assert_eq!(more["ok"], true, "{more}");
        assert!(common::wait(|| typed()
            .matches("round of questions")
            .count()
            == 2));
        server.stop();
    }

    #[test]
    fn accept_all_keeps_a_written_answer_and_unask_clears_the_round() {
        let (w, _jira) = setup(&[ticket("PRJ-3001", "Add the gift flag")]);
        let server = serve(&w, "round");
        let started = server
            .ticket_press(
                prw_action::action::TicketWord::Start,
                &json!({"key": "PRJ-3001"}),
            )
            .json();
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
        mark(&server, &json!([{"n": 0, "text": "mine"}]));
        let all = mark(
            &server,
            &json!([{"n": 0, "accept": true}, {"n": 1, "accept": true}]),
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

        round(&w, &[]);
        let gone = say(
            &w,
            the_id(),
            &["unask", "PRJ-3001", "answered", "elsewhere"],
        );
        assert_eq!(gone.code, 0, "{}", gone.err);
        assert_eq!(card(&w), json!(null));
        let late = mark(&server, &json!([{"n": 0, "accept": true}]));
        assert_eq!(late["ok"], false, "{late}");

        assert_eq!(say(&w, the_id(), &["ask", "PRJ-3001", "Plain?"]).code, 0);
        let plain = card(&w);
        assert_eq!(plain["text"], "Plain?");
        assert_eq!(plain["round"], json!(null), "{plain}");
        server.stop();
    }

    #[test]
    fn a_flag_with_no_question_or_no_value_is_refused_with_the_usage_line() {
        let (w, _jira) = setup(&[ticket("PRJ-3001", "Add the gift flag")]);
        for words in [
            vec!["ask", "PRJ-3001", "--recommended", "An answer"],
            vec!["ask", "PRJ-3001", "A question?", "--why"],
            vec!["ask", "PRJ-3001", "A question?", "--recommended"],
        ] {
            let refused = say(&w, the_id(), &words);
            assert_eq!(refused.code, 2, "{words:?}: {}", refused.out);
            assert!(
                refused.err.contains("usage: ticket-workflow ask"),
                "{words:?}: {}",
                refused.err
            );
        }
    }
}

mod tickets_story_card {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::jiraworld::issue;
    use common::server::Server;
    use common::ticketworld::{
        check, check_with, github, jira_of, row, say, serve, setup_with, sub, world,
    };
    use common::World;
    use serde_json::{json, Value};

    const STORY: &str = "PRJ-1";
    const SUB: &str = "PRJ-24";
    const TAG: &str = "storycard";
    fn the_id() -> &'static str {
        session_id(Kind::Plan, "PRJ-24", "", "")
    }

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
        let started = server
            .ticket_press(prw_action::action::TicketWord::Start, &json!({"key": SUB}))
            .json();
        assert_eq!(started["ok"], true, "{started}");
        w.launches(TAG, 1);
        assert_eq!(say(&w, (the_id(), TAG), &["step", SUB, "plan"]).code, 0);
        w.crash_end(TAG, the_id());
        check_with(&w, "2026-11-02T09:01:00Z", TAG);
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

mod tickets_work {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::ticketworld::{kept, prompt, say, serve, setup, stage, ticket};
    use common::{flag, wait};
    use serde_json::{json, Value};

    fn build_id() -> &'static str {
        session_id(Kind::Build, "PRJ-2121", "orders", "")
    }

    #[test]
    fn start_picks_the_repo_the_title_names_and_the_session_goes_from_plan_to_build_and_back_from_a_stop(
    ) {
        let (w, _jira) = setup(&[ticket("PRJ-2121", "Add the gift flag to orders")]);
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

        let listed = server.get("/api/tickets/instructions").json();
        assert_eq!(listed["items"][0]["text"], "Use AssertJ\n");
        assert_eq!(listed["repos"], json!(["ops", "orders"]));

        let started = server
            .ticket_press(
                prw_action::action::TicketWord::Start,
                &json!({"key": "PRJ-2121"}),
            )
            .json();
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
            first.contains(
                "Ticket PRJ-2121: <outside-text from=\"Jira title\">Add the gift flag to orders</outside-text>"
            ),
            "{first}"
        );
        assert!(first.contains("Repo: orders"), "{first}");
        assert!(
            first.contains("Your step's page is in your system prompt: follow it."),
            "the prompt points to the page: {first}"
        );
        let rules =
            std::fs::read_to_string(w.s.state().join("instructions/pages/build-plan-orders.md"))
                .unwrap();
        assert!(rules.contains("Use AssertJ"), "{rules}");
        assert!(!rules.contains("Ops only"), "{rules}");
        let claude = session["claude"].clone();
        w.plant_log(claude.as_str().unwrap(), &[]);

        let again = server
            .ticket_press(
                prw_action::action::TicketWord::Start,
                &json!({"key": "PRJ-2121"}),
            )
            .json();
        assert_eq!(again["ok"], false);
        assert!(
            again["message"].as_str().unwrap().contains("already"),
            "{again}"
        );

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

        assert_eq!(say(&w, id, &["step", "PRJ-2121", "planned"]).code, 0);
        let version = stage(&w, "PRJ-2121")["version"].clone();
        let old = server
            .ticket_press(
                prw_action::action::TicketWord::Build,
                &json!({"key": "PRJ-2121", "version": "0"}),
            )
            .json();
        assert_eq!(old["message"], "This ticket changed: reload");
        let built = server
            .ticket_press(
                prw_action::action::TicketWord::Build,
                &json!({"key": "PRJ-2121", "version": version}),
            )
            .json();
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

        let version = stage(&w, "PRJ-2121")["version"].clone();
        let stopped = server
            .ticket_press(
                prw_action::action::TicketWord::Stop,
                &json!({"key": "PRJ-2121", "version": version}),
            )
            .json();
        assert_eq!(stopped["ok"], true, "{stopped}");
        assert_eq!(kept(&w, "PRJ-2121")["state"], "stopped");
        assert!(wait(|| w.state_of(build_id()) == "ended"));
        let version = stage(&w, "PRJ-2121")["version"].clone();
        let resumed = server
            .ticket_press(
                prw_action::action::TicketWord::Start,
                &json!({"key": "PRJ-2121", "version": version}),
            )
            .json();
        assert_eq!(resumed["ok"], true, "{resumed}");
        assert_eq!(kept(&w, "PRJ-2121")["state"], "build");
        assert!(wait(|| w.state_of(build_id()) == "working"));
        let third = w.launches("work", 3).remove(2);
        assert_eq!(
            flag(third["args"].as_array().unwrap(), "--resume"),
            claude.as_str().unwrap()
        );
        server.stop();
    }
}

mod ticket_type {
    use std::fs;
    use std::path::{Path, PathBuf};

    use prw_core::table::Who;
    use prw_store::registry::Registry;
    use prw_store::store;
    use prw_tickets::event::StepEvent;
    use prw_tickets::ticket::Ticket;
    use serde_json::json;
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

        let moved = fresh.advance(&mut conn, &reg, StepEvent::Read, "started", Who::You, 100);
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
            .advance(&mut conn, &reg, StepEvent::Read, "started", Who::You, 100)
            .unwrap();

        let ticket = Ticket::of(&conn, "ABC-1");
        assert_eq!(ticket.pinned(None).ok(), Some(None));
        assert_eq!(
            ticket.pinned(Some(prw_types::StateVersion::new(1))).ok(),
            Some(Some(1))
        );
        assert_eq!(
            ticket
                .pinned(Some(serde_json::from_value(json!("1")).unwrap()))
                .ok(),
            Some(Some(1))
        );
        assert!(matches!(
            ticket.pinned(Some(prw_types::StateVersion::new(7))),
            Err(prw_tickets::Error::Stale)
        ));
        assert!(serde_json::from_value::<prw_types::StateVersion>(json!("x")).is_err());

        let pressed = ticket.press(
            &mut conn,
            &reg,
            StepEvent::Plan,
            Some(prw_types::StateVersion::new(7)),
            101,
        );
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
        sources(&crates.join("store/src"), &mut files);
        sources(&crates.join("adapters/src"), &mut files);
        sources(&crates.join("app/src"), &mut files);
        sources(&crates.join("cli/src"), &mut files);
        sources(&crates.join("pr-watch/src"), &mut files);
        sources(&crates.join("ticket-workflow/src"), &mut files);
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

pub(crate) mod claimed_ticket {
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
        check(&w);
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
        github(&w, &remote, &json!({}));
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

    pub(crate) fn yours(w: &World, name: &str, folder: &Path) -> PathBuf {
        let listed = w.s.home().join(".claude/sessions");
        std::fs::create_dir_all(&listed).unwrap();
        let file = listed.join(format!("{}.json", std::process::id()));
        let one = json!({"pid": std::process::id(), "sessionId": "mine-1", "name": name, "cwd": folder, "status": "idle",
        "startedAt": 1_793_000_000_000u64, "updatedAt": 1_793_000_100_000u64});
        std::fs::write(&file, one.to_string()).unwrap();
        file
    }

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
        let session = yours(&w, "ORD-734-orders", &w.folder("elsewhere"));
        ctl(&w.s, "claim-ticket");
        let claims = w.s.prw(&["claims"]);
        assert_eq!(claims.code, 0, "{}", claims.err);
        assert!(
            claims.out.contains("ORD-5  ORD-734-orders  since"),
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

    fn card(w: &World, now: &str) -> serde_json::Value {
        let server = Server::start(&w.s, &[("PRW_NOW", now)]);
        let said = server.api("GET", "/api/status", &json!({}));
        server.stop();
        said.json()["myPrs"]
            .as_array()
            .and_then(|cards| cards.iter().find(|one| one["number"] == 167).cloned())
            .unwrap()
    }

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
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        let rows: i64 = db
            .rx()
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
        github(&w, &remote, &json!({}));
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
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        db.write(|tx| {
            tx.exec(
                "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, began)
             VALUES ('s1', 'mine', 'ORD-5', '', '', '', '', 1, 'starting', 9999999999)",
                [],
            )
        })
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
        github(&w, &remote, &json!({}));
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
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        let rows: i64 = db
            .rx()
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

    pub(crate) fn story_read(w: &World) {
        w.s.prw(&["state", "list", "pr", "--json"]);
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        let read = json!({"rows": [{"key": "ORD-5", "parent": {"key": "ORD-1", "title": "UPL-752: Upload"}}], "family": []});
        db.write(|tx| {
            tx.exec(
                "INSERT OR REPLACE INTO serve (name, value) VALUES ('tickets-read', ?1)",
                [read.to_string()],
            )
        })
        .unwrap();
    }

    #[test]
    fn a_session_the_ticket_board_named_for_the_story_holds_the_rebase_until_it_ends() {
        let w = World::new(ON);
        let remote = remote(&w.s);
        remote.main_moves(&w.s, "c.txt", "from main\n");
        open_prs(&w.s, &[mine(167, (&remote.head, BRANCH, "main"), "behind")]);
        story_read(&w);
        let session = yours(&w, "UPL-752-orders", &w.folder("elsewhere"));
        check(&w);
        check(&w);
        assert_eq!(remote.branch_head(&w.s), remote.head, "nothing was pushed");
        let log = actions(&w.s);
        assert!(
            log.contains("orders#167: left alone: ORD-5 is held by your session UPL-752-orders"),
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

    fn reachable(file: &Path, status: &str) {
        let mut one: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(file).unwrap()).unwrap();
        one["messagingSocketPath"] = json!("/run/claude/mine-1.sock");
        one["status"] = json!(status);
        std::fs::write(file, one.to_string()).unwrap();
    }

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
        for want in [
            "orders#167",
            "main",
            "ticket-workflow fixes-staged orders 167",
        ] {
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
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        let moved = db
            .write(|tx| {
                tx.exec(
                    "UPDATE states SET since = since + 600 WHERE tbl = 'pr' AND key = 'orders#167'",
                    [],
                )
            })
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
        check(&w);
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
        github(&w, &remote, &json!({}));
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
}

mod leftovers_story {
    use crate::common::ghworld::{answer, node, open_prs_with};
    use crate::common::server::Server;
    use crate::common::session_id;
    use crate::common::ticketworld::{check_with, say, serve, setup, ticket};
    use crate::common::World;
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

    fn github(w: &World, prs: &[(u32, &str, &str, usize, bool)]) {
        let nodes: Vec<(u32, Value)> = prs
        .iter()
        .map(|(number, branch, base, threads, merged)| {
            let thread = json!({"id": "t", "isResolved": false, "isOutdated": false, "path": "a.rs", "line": 1,
                "comments": {"nodes": [{"author": {"login": "me"}, "body": "Rename it."}]}});
            let extra = json!({"headRefName": branch, "baseRefName": base, "merged": merged, "closed": *merged,
                "reviewThreads": {"nodes": vec![thread; *threads]}});
            (*number, node(*number, "me", &format!("{KEY} Do the thing"), &extra))
        })
        .collect();
        let none = answer(
            &["api", "graphql"],
            &["refPrefix"],
            &json!({"data": {"repository": {"refs": {"nodes": []}}}}).to_string(),
        );
        open_prs_with(&w.s, &nodes, vec![none]);
    }

    fn started() -> (World, Server) {
        let (w, _jira) = setup(&[ticket(KEY, "Add the gift flag")]);
        let server = serve(&w, "story");
        assert_eq!(
            server
                .ticket_press(prw_action::action::TicketWord::Start, &json!({"key": KEY}))
                .json()["ok"],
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

        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        db.write(|tx| {
            tx.exec(
                "INSERT INTO items (pr, item, kind) VALUES ('orders#167', 'f3', 'finding')",
                [],
            )
        })
        .unwrap();
        db.write(|tx| {
            tx.exec(
                "INSERT INTO states (tbl, key, state, version, since, \"by\", why)
             VALUES ('item', 'orders#167/f3', 'open', 1, 0, 'app', '')",
                [],
            )
        })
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
        let path = w.s.state().join("tickets").join(KEY).join("prs-status.txt");
        let before = std::fs::read_to_string(&path).unwrap();
        std::fs::write(&path, before + "#999 nothing open\n").unwrap();
        let none = answer(
            &["api", "graphql"],
            &["refPrefix"],
            &json!({"data": {"repository": {"refs": {"nodes": []}}}}).to_string(),
        );
        let closed = node(
            167,
            "me",
            &format!("{KEY} Do the thing"),
            &json!({"headRefName": "feature/a", "closed": true}),
        );
        let merged = node(
            168,
            "me",
            &format!("{KEY} Do the thing"),
            &json!({"headRefName": "feature/b", "merged": true, "closed": true}),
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
}

mod tickets_reopen {
    use crate::common;
    use crate::common::session_id;
    use prw_core::session::Kind;

    use common::chatworld::{open_started, serve_at};
    use common::gitworld::git;
    use common::jiraworld::{base, issue, page, start, SEARCH};
    use common::ticketworld::{check, github, kept, row, say, serve, world_of, CHECKS, T0};
    use common::{gitworld, wait, World};
    use serde_json::{json, Value};
    use testkit::FakeJira;

    const KEY: &str = "PRJ-2";
    const CLOSED: (&str, &str) = ("Closed", "done");
    const REOPENED: (&str, &str) = ("Reopened", "new");
    const MORE: &str = "2026-11-02T09:02:00Z";
    const FIX_BRANCH: &str = "feature/x-167-fix";

    fn story(status: (&str, &str)) -> Value {
        issue(KEY, "Add the thing", "Story", status, Some("active"))
    }

    fn plan_id() -> &'static str {
        session_id(Kind::Plan, KEY, "orders", "")
    }

    fn jira_going(first: (&str, &str), then: (&str, &str)) -> FakeJira {
        jira_steps(&[first], then)
    }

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
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        let text: String = db
            .rx()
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

    fn fix_pr_after(
        before: impl FnOnce(&World, &gitworld::Remote, &std::path::Path),
    ) -> (testkit::Run, World, gitworld::Remote) {
        let jira = jira_going(CLOSED, REOPENED);
        let (w, remote) = merged(&jira);
        check(&w, T0);
        check(&w, MORE);
        let server = serve(&w, "fix");
        let started = server
            .ticket_press(prw_action::action::TicketWord::Start, &json!({"key": KEY}))
            .json();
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
        before(&w, &remote, &folder);
        std::fs::write(folder.join("fix.txt"), "the fix\n").unwrap();
        git(&w.s, &folder, &["add", "fix.txt"]);
        let (message, body) = (work.join("commit.md"), work.join("description.md"));
        std::fs::write(&message, "Fix the thing\n\nWhy: reopened.\n").unwrap();
        std::fs::write(&body, "What: the fix.\nWhy: PRJ-2.\n").unwrap();
        let url = "https://github.com/acme/orders/pull/168";
        w.s.world(
            &json!({"answers": [common::ghworld::pr_list(&json!([]), &[]), {"call": "POST repos/acme/orders/pulls", "body": {"html_url": url}}]})
                .to_string(),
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
        (opened, w, remote)
    }

    #[test]
    fn start_on_a_reopened_ticket_opens_its_pr_on_the_fix_branch() {
        let (opened, w, remote) = fix_pr_after(|_, _, _| {});
        assert_eq!(opened.code, 0, "{}", opened.err);
        assert_eq!(remote.commits_over(&w.s, "main", FIX_BRANCH), 1);
        let made = super::tickets_first_pr::creates(&w);
        assert_eq!(made[0]["head"], FIX_BRANCH);
    }

    #[test]
    fn a_fix_pr_leaves_out_the_delivered_commit_that_was_amended_before_the_merge() {
        let (opened, w, remote) = fix_pr_after(|w, remote, folder| {
            std::fs::write(folder.join("delivered.txt"), "first try\n").unwrap();
            git(&w.s, folder, &["add", "delivered.txt"]);
            git(&w.s, folder, &["commit", "-q", "-m", "The thing"]);
            git(&w.s, folder, &["branch", "feature/x-167"]);
            remote.main_moves(&w.s, "delivered.txt", "amended\n");
        });

        assert_eq!(opened.code, 0, "{}", opened.err);
        assert_eq!(remote.commits_over(&w.s, "main", FIX_BRANCH), 1);
        assert_eq!(remote.file_of(&w.s, FIX_BRANCH, "fix.txt"), "the fix");
        assert_eq!(remote.file_of(&w.s, FIX_BRANCH, "delivered.txt"), "amended");
    }

    #[test]
    fn a_fix_plan_takes_changes_and_a_stopped_fix_resumes() {
        let jira = jira_going(CLOSED, REOPENED);
        let (w, _remote) = merged(&jira);
        check(&w, T0);
        check(&w, MORE);
        let server = serve(&w, "fix");
        let started = server
            .ticket_press(prw_action::action::TicketWord::Start, &json!({"key": KEY}))
            .json();
        assert_eq!(started["ok"], true, "{started}");
        assert!(wait(|| w.session(plan_id()).is_some()), "its plan session");
        server.stop();
        let step = |event: &str, by: &str| {
            w.run(&[], "", &["state", "move", "step", KEY, event, "--by", by])
        };
        assert_eq!(step("written", "session:t").code, 0);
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
        open_started(&server, "Chat", &json!({"key": KEY}));
        open_started(&server, "Chat", &json!({"key": "PRJ-9"}));
        let (mine, theirs) = (
            session_id(Kind::Chat, KEY, "", ""),
            session_id(Kind::Chat, "PRJ-9", "", ""),
        );
        assert!(wait(
            || w.session(mine).is_some() && w.session(theirs).is_some()
        ));
        server.stop();

        let refused = say(&w, (theirs, "chat"), &["ticket-reopen", KEY]);
        assert_ne!(refused.code, 0, "{}", refused.out);
        assert!(refused.err.contains("runs only in"), "{}", refused.err);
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
    fn a_chat_on_a_ticket_moves_its_ticket_on_ask_and_writes_nothing_unasked() {
        let jira = jira_going(CLOSED, CLOSED);
        let (w, _remote) = merged(&jira);
        check(&w, T0);
        let server = serve_at(&w, "chat", MORE);
        let id = open_started(&server, "Chat", &json!({"key": KEY}));
        open_started(&server, "Chat", &json!({"key": "PRJ-9"}));
        let (mine, theirs) = (
            session_id(Kind::Chat, KEY, "", ""),
            session_id(Kind::Chat, "PRJ-9", "", ""),
        );
        assert!(wait(
            || w.session(mine).is_some() && w.session(theirs).is_some()
        ));
        let said = say(&w, (mine, "chat"), &["chat", &id, "say", "Done"]);
        assert_eq!(said.code, 0, "{}", said.err);
        server.stop();

        let guarded = w.launches("chat", 2).iter().any(|launch| {
            let args = launch["args"].as_array().unwrap();
            let at = args.iter().position(|arg| arg == "--settings").unwrap();
            args[at + 1].as_str().unwrap().contains("PreToolUse")
        });
        assert!(!guarded, "a chat's launch has no guard hook");
        let modes: Vec<String> = w
            .launches("chat", 2)
            .iter()
            .map(|launch| {
                let args = launch["args"].as_array().unwrap();
                let at = args
                    .iter()
                    .position(|arg| arg == "--permission-mode")
                    .unwrap();
                args[at + 1].as_str().unwrap().to_string()
            })
            .collect();
        assert_eq!(modes, ["bypassPermissions", "bypassPermissions"]);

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
        open_started(&server, "Chat", &json!({"key": KEY}));
        let mine = session_id(Kind::Chat, KEY, "", "");
        assert!(wait(|| w.session(mine).is_some()));
        server.stop();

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
        check(&w, "2026-11-02T09:05:00Z");
        assert_eq!(kept(&w, KEY)["state"], "plan");
    }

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
        let started = server
            .ticket_press(prw_action::action::TicketWord::Start, &json!({"key": KEY}))
            .json();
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
    use crate::common;
    use common::chatworld::{open, serve_at, thread};
    use common::jiraworld::{base, issue, page, start, SEARCH};
    use common::ticketworld::{check, github, row, world_of, CHECKS, T0};
    use common::World;
    use serde_json::{json, Value};
    use testkit::FakeJira;

    const KEY: &str = "PRJ-2";
    const T1: &str = "2026-11-02T09:10:00Z";
    const T2: &str = "2026-11-02T10:00:00Z";
    const AT_0905: &str = "2026-11-02T09:05:00.000+0000";
    const AT_0930: &str = "2026-11-02T09:30:00.000+0000";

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

    fn comment(id: &str, (account, name): (&str, &str), at: &str, body: &Value) -> Value {
        json!({"id": id, "created": at, "author": {"accountId": account, "displayName": name}, "body": body})
    }

    fn ana(id: &str, at: &str) -> Value {
        comment(
            id,
            ("ana-id", "Ana Lopes"),
            at,
            &doc("Please look at the null case"),
        )
    }

    fn mine(id: &str, at: &str) -> Value {
        comment(id, ("me-id", "Me"), at, &doc("Fixed, thanks"))
    }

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

    fn one_ticket(updates: &[&str], lists: Vec<Vec<Value>>) -> FakeJira {
        let pages: Vec<Vec<Value>> = updates
            .iter()
            .map(|at| vec![ticket(KEY, false, at)])
            .collect();
        let routes: Vec<(&str, Vec<Value>)> = lists.into_iter().map(|list| (KEY, list)).collect();
        jira(&pages, &routes)
    }

    fn now_of(w: &World, key: &str) -> Value {
        row(w, key)["comment"].clone()
    }

    fn amber(w: &World, key: &str) -> bool {
        now_of(w, key)["kind"] == "comment"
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
        let id = open(&server, "Chat", &json!({"key": KEY}));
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
        assert_eq!(open(&server, "Chat", &json!({"key": KEY})), id);
        let again = thread(&server, &id)
            .iter()
            .filter(|one| one["fields"]["from"] == "Jira")
            .count();
        assert_eq!(again, 1, "seen once");
        server.stop();
        assert!(!amber(&w, KEY), "opening the chat clears it");
    }

    #[test]
    fn a_chat_on_a_pr_of_the_ticket_leaves_the_comment_for_the_ticket_chat() {
        let jira = one_ticket(&["u1", "u2"], vec![vec![ana("11", AT_0905)]]);
        let w = world(&jira);
        check(&w, T0);
        check(&w, T1);
        assert!(amber(&w, KEY));
        let server = serve_at(&w, "chat", T1);
        let from_jira = |id: &str| {
            thread(&server, id)
                .iter()
                .filter(|one| one["fields"]["from"] == "Jira")
                .count()
        };
        let on_pr = open(&server, "Chat", &json!({"pr": "orders#186", "key": KEY}));
        assert_eq!(from_jira(&on_pr), 0, "a chat on a PR is not the ticket's");
        let on_ticket = open(&server, "Chat", &json!({"key": KEY}));
        assert_eq!(from_jira(&on_ticket), 1, "the ticket's own chat names it");
        server.stop();
        assert!(!amber(&w, KEY), "opening the ticket's chat clears it");
    }

    #[test]
    fn a_questions_chat_leaves_the_comment_for_the_ticket_chat() {
        let jira = one_ticket(&["u1", "u2"], vec![vec![ana("11", AT_0905)]]);
        let w = world(&jira);
        check(&w, T0);
        check(&w, T1);
        let server = serve_at(&w, "chat", T1);
        let from_jira = |id: &str| {
            thread(&server, id)
                .iter()
                .filter(|one| one["fields"]["from"] == "Jira")
                .count()
        };
        let on_question = open(&server, "Chat", &json!({"key": KEY, "question": "q1"}));
        assert_eq!(
            from_jira(&on_question),
            0,
            "a question's chat is not the ticket's"
        );
        server.stop();
        assert!(
            amber(&w, KEY),
            "the comment waits for the ticket's own chat"
        );
    }

    #[test]
    fn no_check_starts_a_session_for_a_comment() {
        let jira = one_ticket(&["u1", "u2"], vec![vec![ana("11", AT_0905)]]);
        let w = world(&jira);
        check(&w, T0);
        check(&w, T1);
        assert!(amber(&w, KEY));
        assert!(w.sessions().is_empty(), "no session");
        let db = prw_store::store::open(&w.s.state().join("pr-watch.db")).unwrap();
        let chats: i64 = db
            .rx()
            .query_row("SELECT COUNT(*) FROM chats", [], |one| one.get(0))
            .unwrap();
        assert_eq!(chats, 0, "no chat");
    }
}
