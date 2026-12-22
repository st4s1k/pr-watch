use super::*;
use prw_store::testhelp::TestDb;
use std::sync::Arc;

fn pr(repo: &str, merged: bool, closed: bool) -> Pr {
    Pr {
        repo: repo.into(),
        number: PrNumber::new(1),
        merged,
        closed,
        state_since: None,
    }
}

#[test]
fn a_kept_pr_row_reads_back_with_its_number() {
    let conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    let picture = Picture {
        mine: true,
        ticket: "SHOP-42".parse().ok(),
        ..Picture::default()
    };
    let json = serde_json::to_string(&picture).unwrap();
    keep::Keep::on(&conn)
        .put_picture(PR, "orders#42", 1000, &json)
        .unwrap();
    keep::Keep::on(&conn)
        .put_picture(PR, "orders#bad", 1000, &json)
        .unwrap();

    let found = Pr::by_ticket(&conn);
    let prs = found.get("SHOP-42").expect("ticket has one valid PR");
    assert_eq!(prs.len(), 1);
    assert_eq!(prs[0].repo, "orders");
    assert_eq!(prs[0].number, PrNumber::new(42));
}

#[test]
fn the_prs_of_twenty_tickets_are_read_under_one_read_lock() {
    let conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    for number in 1..=20 {
        let picture = Picture {
            mine: true,
            ticket: format!("SHOP-{number}").parse().ok(),
            ..Picture::default()
        };
        let json = serde_json::to_string(&picture).unwrap();
        keep::Keep::on(&conn)
            .put_picture(PR, &format!("orders#{number}"), 1000, &json)
            .unwrap();
    }

    let before = conn.read_locks();
    let read = TicketPrs::read(&conn);

    assert_eq!(read.of("SHOP-20").len(), 1);
    assert_eq!(conn.read_locks() - before, 1);
}

#[test]
fn an_open_pr_counts_and_a_merged_one_only_when_it_changed_code() {
    let prs = [
        pr("open", false, false),
        pr("docs", true, false),
        pr("code", true, false),
        pr("shut", false, true),
    ];
    assert_eq!(
        Pr::repos_of(prs.iter(), |pr| if pr.repo == "code" {
            CodeChange::Code
        } else {
            CodeChange::NoCode
        }),
        Some(vec!["open".into(), "code".into()])
    );
    assert_eq!(Pr::repos_of(prs.iter(), |_| CodeChange::NotRead), None);
}

#[test]
fn changes_code_ignores_docs_and_text_files_and_reports_not_read_on_error_or_without_reads() {
    use prw_core::githost::MockGitHost;
    use serde_json::json;

    let root = prw_types::fresh_dir("prw-prs-code");
    let dir = StateDir::new(&root);
    std::fs::write(
        dir.config(),
        json!({"repos": [{"repo": "acme/orders", "name": "orders"}]}).to_string(),
    )
    .unwrap();
    let one = pr("orders", true, false);

    let mut docs_only = MockGitHost::new();
    docs_only.expect_files().times(1).returning(|_, _| {
        Ok(vec![
            "README.md".into(),
            "docs/guide.yaml".into(),
            "notes.txt".into(),
        ])
    });
    assert_eq!(one.changes_code(&dir, Some(&docs_only)), CodeChange::NoCode);

    let mut with_code = MockGitHost::new();
    with_code
        .expect_files()
        .times(1)
        .returning(|_, _| Ok(vec!["README.md".into(), "src/main.rs".into()]));
    assert_eq!(one.changes_code(&dir, Some(&with_code)), CodeChange::Code);

    let mut failed = MockGitHost::new();
    failed
        .expect_files()
        .times(1)
        .returning(|_, _| Err(prw_core::HostError::Said("502 Bad Gateway".into())));
    assert_eq!(one.changes_code(&dir, Some(&failed)), CodeChange::NotRead);
    assert_eq!(one.changes_code(&dir, None), CodeChange::NotRead);

    let _ = std::fs::remove_dir_all(root);
}

fn put_pr(conn: &Db, key: &str, ticket: &str, picture: Picture) {
    let picture = Picture {
        ticket: ticket.parse().ok(),
        ..picture
    };
    keep::Keep::on(conn)
        .put_picture(PR, key, 1000, &serde_json::to_string(&picture).unwrap())
        .unwrap();
}

#[test]
fn the_snapshot_answers_for_own_merged_closed_and_teammates_prs() {
    let mut conn = prw_store::store::open(std::path::Path::new(":memory:")).unwrap();
    let mine = || Picture {
        mine: true,
        ..Picture::default()
    };
    let theirs = |author: &str| Picture {
        author: author.into(),
        ..Picture::default()
    };
    put_pr(&conn, "orders#1", "SHOP-1", mine());
    put_pr(
        &conn,
        "orders#2",
        "SHOP-2",
        Picture {
            merged: true,
            ..mine()
        },
    );
    put_pr(
        &conn,
        "orders#3",
        "SHOP-3",
        Picture {
            closed: true,
            ..mine()
        },
    );
    keep::Keep::on(&conn)
        .note_put(MERGED_NOTE, "SHOP-4", "orders#4")
        .unwrap();
    put_pr(&conn, "orders#5", "SHOP-5", mine());
    let mut reg = prw_store::registry::Registry::default();
    reg.add(prw_core::state::table_of::<PrState>());
    for event in ["seen_open", "merged"] {
        door::Call {
            tbl: PR,
            key: "orders#5",
            event,
            by: "check",
            version: None,
            why: Some(event),
            job_kind: None,
        }
        .send(&mut conn, &reg, 1000)
        .unwrap();
    }
    put_pr(&conn, "orders#10", "SHOP-6", theirs("ana"));
    put_pr(&conn, "orders#9", "SHOP-6", theirs("ben"));
    put_pr(&conn, "stock#1", "SHOP-6", theirs("eva"));
    put_pr(
        &conn,
        "orders#11",
        "SHOP-7",
        Picture {
            closed: true,
            ..theirs("ana")
        },
    );
    put_pr(
        &conn,
        "orders#12",
        "SHOP-7",
        Picture {
            merged: true,
            ..theirs("ana")
        },
    );

    let prs = TicketPrs::read(&conn);
    for (ticket, has_any, delivered) in [
        ("SHOP-1", true, false),
        ("SHOP-2", true, true),
        ("SHOP-3", true, false),
        ("SHOP-4", true, true),
        ("SHOP-5", true, true),
        ("SHOP-6", false, false),
        ("SHOP-7", false, false),
        ("SHOP-8", false, false),
    ] {
        assert_eq!(prs.has_any(ticket), has_any, "{ticket}");
        assert_eq!(prs.delivered(ticket), delivered, "{ticket}");
        let teammate = prs
            .teammate(ticket)
            .map(|(pr, author)| format!("{} by {author}", pr.key()));
        let first = (ticket == "SHOP-6").then(|| "orders#9 by ben".to_string());
        assert_eq!(teammate, first, "{ticket}");
    }
    assert!(
        !Pr::by_ticket_as(&conn, false)["SHOP-5"][0].merged,
        "the kept state is left out on purpose"
    );
}

#[test]
fn a_failed_read_is_an_error_and_a_picture_that_does_not_parse_is_left_out() {
    let path = prw_types::fresh_dir("prw-prs-unread");
    let dir = StateDir::new(&path);
    let conn = prw_store::store::open(&dir.db()).unwrap();
    let mine = Picture {
        mine: true,
        ..Picture::default()
    };
    put_pr(&conn, "orders#1", "SHOP-1", mine);
    keep::Keep::on(&conn)
        .put_picture(PR, "orders#2", 1000, "{")
        .unwrap();
    let read = || Pr::by_ticket_checked_on(&conn, &PictureShelf::new());

    assert_eq!(read().unwrap()["SHOP-1"].len(), 1);
    for table in ["pictures", "states"] {
        let gone = format!("{table}_gone");
        TestDb::rename_table(&dir.db(), table, &gone).unwrap();
        let found = read();
        TestDb::rename_table(&dir.db(), &gone, table).unwrap();
        assert_eq!(
            found.unwrap_err().to_string(),
            format!("pr-watch.db: no such table: {table}")
        );
    }
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

mod parses_per_pass {
    use std::fs;

    use prw_core::cli::provider::MockProvider;
    use prw_core::jira::ticket::Ticket as JiraTicket;
    use prw_core::notifier::MockNotifier;
    use prw_core::state::table_of;
    use prw_core::ticketboard::MockTicketBoard;
    use prw_store::claimed;
    use prw_store::door::Call;
    use prw_store::registry::Registry;
    use serde_json::{json, Value};

    use super::*;
    use crate::flow::TABLE;
    use crate::read::Read;
    use crate::step::Step;
    use crate::triage::Triage;
    use crate::view::Tab;
    use crate::work::Work;

    const NOW: i64 = 1_762_074_000;

    struct World {
        dir: StateDir,
        conn: Db,
        reg: Registry,
        rows: Vec<Value>,
        prs: usize,
    }

    impl World {
        fn row(&mut self, key: &str, story: Option<&str>, mine: bool, category: &str) {
            self.rows.push(json!({
                "key": key,
                "title": "Add the gift flag to orders",
                "url": format!("https://jira.example/browse/{key}"),
                "status": "Open",
                "category": category,
                "subtask": story.is_some(),
                "parent": story.map(|key| json!({"key": key, "title": "Gifts"})),
                "sprint": {"id": 1, "name": "Sprint 1", "state": "active"},
                "mine": mine,
                "assignee": if mine { "Me" } else { "" },
            }));
        }

        fn step(&mut self, key: &str, event: &str, by: &str) {
            Call {
                tbl: TABLE,
                key,
                event,
                by,
                version: None,
                why: Some(event),
                job_kind: None,
            }
            .send(&mut self.conn, &self.reg, NOW)
            .unwrap();
        }

        fn ended_session(&mut self, key: &str) {
            let id: prw_types::SessionId = format!("{key}-orders-plan").parse().unwrap();
            let record = Record {
                kind: Kind::Plan,
                key: prw_sessions::SessionKey::parse(key),
                host: Some(id.clone()),
                began: NOW,
                since: NOW,
                ..Record::new(id.clone())
            };
            Record::claim(&mut self.conn, &record, false).unwrap();
            Record::set_state(&mut self.conn, &id, prw_sessions::Session::Ended).unwrap();
        }

        fn fill(&mut self, at: usize) {
            let [one, two, three] =
                [1000, 3000, 6000].map(|from| format!("PRJ-{}", from + at).to_string());
            let keys = [&one, &two, &three];
            let (mut mine, mut named) = (true, format!("OLD-{}", at + 1));
            match at % 6 {
                0 => {
                    self.row(&one, None, true, "new");
                    self.row(&two, Some(&one), false, "new");
                    self.row(&three, Some(&one), false, "new");
                }
                1 => {
                    for key in keys {
                        self.row(key, None, true, "indeterminate");
                    }
                    named.clone_from(&two);
                }
                2 => {
                    for key in keys {
                        self.row(key, None, true, "indeterminate");
                        keep::Keep::on(&self.conn)
                            .note_put(
                                claimed::NOTE,
                                key,
                                &json!({"by": "you", "who": "session", "at": "2026-11-19T14:02:00Z"})
                                    .to_string(),
                            )
                            .unwrap();
                    }
                }
                3 => {
                    for key in keys {
                        self.row(key, None, true, "indeterminate");
                    }
                    self.step(&one, "plan", "session:p");
                    if at % 24 == 3 {
                        self.ended_session(&one);
                    }
                }
                4 => {
                    self.row(&one, None, true, "indeterminate");
                    self.row(&two, Some(&one), true, "new");
                    self.row(&three, Some(&one), true, "new");
                    self.step(&two, "wait", "app");
                    self.step(&three, "plan", "session:p");
                    Work {
                        repo: "orders".into(),
                        folder: "/work/orders".into(),
                        branch: format!("{three}-gift-fix"),
                    }
                    .keep(&mut self.conn, &three)
                    .unwrap();
                }
                _ => {
                    for key in keys {
                        self.row(key, None, true, "new");
                    }
                    mine = false;
                    named.clone_from(&two);
                }
            }
            put_pr(
                &self.conn,
                &format!("orders#{}", at + 1),
                &named,
                Picture {
                    mine,
                    author: "ana".into(),
                    ..Picture::default()
                },
            );
        }

        fn of(prs: usize) -> Self {
            let path = prw_types::fresh_dir(&format!("prw-prs-parses-{prs}"));
            let dir = StateDir::new(&path);
            fs::write(
                dir.config(),
                json!({"me": "me", "tickets": {"auto_plan": true}}).to_string(),
            )
            .unwrap();
            let conn = prw_store::store::open(&dir.db()).unwrap();
            let mut reg = Registry::default();
            reg.add(table_of::<Step>());
            let mut world = Self {
                dir,
                conn,
                reg,
                rows: Vec::new(),
                prs,
            };
            for at in 0..prs {
                world.fill(at);
            }
            world
        }

        fn passes(&self) -> usize {
            picture_parses().div_ceil(self.prs)
        }
    }

    impl Drop for World {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.dir);
        }
    }

    fn board() -> MockTicketBoard {
        let mut board = MockTicketBoard::new();
        board
            .expect_site()
            .returning(|| "https://jira.example".into());
        board.expect_sign_in().returning(|| Ok(()));
        board
            .expect_read_ticket()
            .returning(|key, _| Ok(JiraTicket::stub(key.clone())));
        board.expect_assign_ticket().returning(|_, _| Ok(()));
        board
    }

    fn passes_of(prs: usize) -> [(&'static str, usize); 3] {
        let mut world = World::of(prs);
        assert_eq!(world.rows.len(), prs * 3);
        let data = json!({
            "site": "https://jira.example",
            "at": "2026-12-02T10:00:00Z",
            "me": "Me",
            "meId": "me",
            "rows": world.rows,
            "family": [],
            "sprints": true,
        });
        Read::keep(&mut world.conn, Arc::new(data.clone()));
        let board = board();
        let keys: Vec<String> = world
            .rows
            .iter()
            .filter_map(|row| row["key"].as_str().map(String::from))
            .collect();
        let asked: Vec<&str> = keys.iter().map(String::as_str).collect();

        reset_picture_parses();
        let page = Tab::groups_of(&world.dir, &world.conn, &board, &asked);
        let page_passes = world.passes();
        assert_eq!(page["tickets"].as_object().unwrap().len(), prs * 3);

        reset_picture_parses();
        let pane = Tab::answer(&world.dir, &world.conn, &board);
        let pane_passes = world.passes();
        assert_eq!(pane["count"], prs * 3);

        let mut claude = MockProvider::new();
        claude
            .expect_turn()
            .returning(|_| Ok(r#"{"PRJ-3000": {"for": "you"}}"#.into()));
        let claude = Arc::new(claude);
        let sorting = crate::Sorting::new(std::sync::Arc::clone(&claude) as _);
        let notifier = MockNotifier::new();
        let parts = crate::triage::TriageParts {
            state_dir: &world.dir,
            claude: &*claude,
            notifier: &notifier,
            sorting: &sorting,
        };
        reset_picture_parses();
        let started = Triage::follow(&parts, &mut world.conn, &board, &data, NOW);
        assert!(started.is_empty(), "{started:?}");
        sorting.settle();
        let lines = Triage::follow(&parts, &mut world.conn, &board, &data, NOW);
        assert_eq!(lines.len(), 2, "{lines:?}");
        [
            ("Tab::groups_of", page_passes),
            ("Tab::answer", pane_passes),
            ("Triage::follow", world.passes()),
        ]
    }

    #[test]
    fn the_page_my_tickets_and_the_triage_step_read_every_pr_at_most_three_times_at_any_size() {
        let small = passes_of(60);
        for (read, passes) in small {
            assert!((1..=3).contains(&passes), "{read}: {small:?}");
        }
        assert_eq!(small, passes_of(240));
    }
}
