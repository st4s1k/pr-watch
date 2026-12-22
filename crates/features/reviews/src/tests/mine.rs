use super::*;
use crate::parts::ReviewParts;
use crate::rules::pass::ByHand;
use crate::sessionworld::{repo, Mocks, World};
use crate::ticketmark::TicketMark;
use prw_core::git::{Git, MockGit};
use prw_core::githost::{GitHost, MockGitHost};

fn at(head: &str) -> Picture {
    Picture {
        base: "main".into(),
        head: head.parse().ok(),
        ..Picture::default()
    }
}

fn with_review<T>(
    name: &str,
    host: Option<&MockGitHost>,
    git: Option<&MockGit>,
    act: impl FnOnce(&PrivateReview) -> T,
) -> T {
    let mut world = World::new(name);
    let mocks = Mocks::default();
    world.ctx(|state_dir, sessions, programs, _| {
        let close = Close::of(state_dir, sessions, programs);
        let parts = ReviewParts {
            host: host.map(|host| host as &dyn GitHost),
            git: git.map(|git| git as &dyn Git),
            ..mocks.reviews(state_dir, sessions, programs)
        };
        let review = parts.private(&close);
        act(&review)
    })
}

fn compared(status: &'static str) -> MockGitHost {
    let mut reads = MockGitHost::new();
    reads
        .expect_compare()
        .returning(move |_, _, _, _| Ok(status.into()));
    reads
}

fn pushed_since(reviewed: &str) -> ReadScope {
    ReadScope::SincePush {
        reviewed: reviewed.into(),
    }
}

#[test]
fn recheck_lines_with_rebased_head_names_git_range_diff_and_no_git_fetch() {
    let pr = PrKey::new("orders".parse().unwrap(), prw_types::PrNumber::new(192));
    let reads = compared("diverged");
    let lines = with_review("recheck-rebased", Some(&reads), None, |review| {
        review.recheck_lines(
            &repo(),
            &pr,
            &at("abe13d0"),
            &pushed_since("9ef10c3"),
            false,
        )
    });
    let text = lines.join("\n");
    assert!(text.contains("git range-diff"), "{text}");
    assert!(!text.contains("git fetch"), "{text}");
}

#[test]
fn a_head_ahead_of_the_last_review_reads_the_range_of_the_pr() {
    let pr = PrKey::new("orders".parse().unwrap(), prw_types::PrNumber::new(192));
    let reads = compared("ahead");
    let lines = with_review("recheck-ahead", Some(&reads), None, |review| {
        review.recheck_lines(
            &repo(),
            &pr,
            &at("abe13d0"),
            &pushed_since("9ef10c3"),
            false,
        )
    });
    assert_eq!(
        lines[1],
        "range: `pr-watch read pr orders 192 range 9ef10c3 abe13d0` (what changed since the last review)"
    );
}

#[test]
fn rechecks_matches_the_pass_line() {
    let pr = PrKey::new("orders".parse().unwrap(), prw_types::PrNumber::new(192));
    let decided = TicketMark {
        said: "ORD-5's decisions changed".into(),
        head: Some("abe13d0".into()),
        why: Why::Decided,
    };
    let cases = [
        (
            None,
            "abe13d0",
            None,
            "pass: a full review: the first private review of this PR",
        ),
        (
            Some("abe13d0"),
            "abe13d0",
            None,
            "pass: a full review: Review now at abe13d0, the head reviewed before",
        ),
        (
            None,
            "abe13d0",
            Some(&decided),
            "pass: a recheck at abe13d0, the head reviewed before: the code is the same, the story's decisions changed",
        ),
        (
            Some("abe13d0"),
            "9ef10c3",
            None,
            "pass: a recheck since abe13d0",
        ),
    ];
    for (reviewed, head, mark, line) in cases {
        let picture = Picture {
            private_head: reviewed.and_then(|head| head.parse().ok()),
            ..at(head)
        };
        let marks = Marks {
            ticket: mark.cloned(),
            ..Marks::default()
        };
        let scope = ReadScope::of(&picture, &marks, ByHand::No);
        let lines = with_review("recheck-cases", None, None, |review| {
            review.recheck_lines(&repo(), &pr, &picture, &scope, false)
        });
        assert!(lines[0].starts_with(line), "{}", lines[0]);
        assert_eq!(
            scope.is_recheck(),
            line.starts_with("pass: a recheck"),
            "{}",
            lines[0]
        );
    }
}

#[test]
fn review_now_after_a_ticket_edit_and_a_push_names_both_heads() {
    let pr = PrKey::new("orders".parse().unwrap(), prw_types::PrNumber::new(192));
    let scope = ReadScope::Whole {
        reviewed: Some("abe13d0".into()),
    };
    let lines = with_review("pressed-pushed", None, None, |review| {
        review.recheck_lines(&repo(), &pr, &at("9ef10c3"), &scope, true)
    });
    assert_eq!(
        lines,
        ["pass: a full review: Review now at 9ef10c3, the last review read abe13d0: review the whole PR as a first review"]
    );
}

#[test]
fn staged_work_in_a_folder_is_its_diff_against_the_staged_head() {
    let folder = std::env::temp_dir();
    let place = folder.to_str().unwrap().to_string();
    let mut git = MockGit::new();
    let asked = folder.clone();
    git.expect_diff_working()
        .withf(move |dir, against| dir == asked && against == "h1")
        .times(1)
        .returning(|_, _| Ok("+a line\n".into()));
    let change = with_review("change-in", None, Some(&git), |review| {
        review.change_in(&place, Some("h1"))
    });
    assert_eq!(change, ("+a line\n".to_string(), false));
}

#[test]
fn with_no_git_the_staged_work_names_why() {
    let place = std::env::temp_dir().to_str().unwrap().to_string();
    let change = with_review("change-in-no-git", None, None, |review| {
        review.change_in(&place, None)
    });
    assert_eq!(
        change.0,
        "(git is not installed: PR Watch pushes through it)"
    );
}

mod passes {
    use super::*;
    use crate::pass::ReviewPass;
    use crate::sessionworld::{KEY, NOW};
    use crate::textpass::TextPass;
    use crate::ticketprint::TicketPrint;
    use prw_core::jira::ticket::{Person, Ticket};
    use prw_core::session::Kind;
    use prw_core::ticketboard::{BatchItem, MockTicketBoard, TicketBoard, TicketScope};
    use prw_pr::engine::PrivateHead;
    use prw_pr::items::{ItemRow, SUMMARY};
    use prw_pr::lastpass::LastPass;
    use prw_pr::picture::Picture;
    use prw_store::door::Call;
    use prw_store::pass::PassEvent;
    use serde_json::{json, Value};

    const SESSION: &str = "s1";
    const HEAD: &str = "abc1230";
    const TICKET: &str = "ORD-5";

    fn reading(summary: &'static str) -> MockTicketBoard {
        commented(summary, 0)
    }

    fn commented(summary: &'static str, comments: i64) -> MockTicketBoard {
        let mut board = MockTicketBoard::new();
        board.expect_me().returning(|| {
            Ok(Person {
                account_id: "me-id".parse().ok(),
                ..Person::default()
            })
        });
        board
            .expect_read_tickets()
            .withf(|_, scope| *scope == TicketScope::Print)
            .returning(move |_, _| {
                vec![BatchItem {
                    key: TICKET.parse().unwrap(),
                    result: Ok(Some(Ticket {
                        summary: summary.into(),
                        description: Value::Null,
                        comment_total: Some(comments),
                        ..Ticket::stub(TICKET.parse().unwrap())
                    })),
                }]
            });
        board
    }

    fn reviewing(name: &str, ticket: bool) -> World {
        let mut world = World::new(name);
        let state_dir = world.state_dir();
        prw_core::config::Settings::put(
            &state_dir,
            &["repos"],
            json!([{"name": "orders", "repo": "acme/orders"}]),
        )
        .unwrap();
        world.picture(&Picture {
            key: KEY.into(),
            head: HEAD.parse().ok(),
            base: "main".into(),
            mine: true,
            title: "Add the order total".into(),
            description: "Adds the total".into(),
            ticket: ticket.then(|| TICKET.parse().unwrap()),
            ..Picture::default()
        });
        world.live(SESSION, Kind::Review, "working", NOW - 5);
        Call {
            tbl: "pr",
            key: KEY,
            event: "seen_draft",
            by: "check",
            version: None,
            why: Some("seen_draft"),
            job_kind: None,
        }
        .send(&mut world.conn, &world.reg, NOW)
        .unwrap();
        world.gone_on_end();
        again(&mut world);
        world
    }

    fn again(world: &mut World) {
        again_by(world, ByHand::No);
    }

    fn again_by(world: &mut World, by_hand: ByHand) {
        world.ctx(|_, _, _, ctx| {
            let pass = ReviewPass::of(KEY);
            pass.queue(ctx).unwrap();
            PrivateReview::take_for_review(ctx, KEY).unwrap();
            pass.advance(ctx, PassEvent::Start, prw_core::table::Who::App)
                .unwrap();
            pass.started(ctx, SESSION, by_hand).unwrap();
        });
    }

    fn start(world: &mut World, board: Option<&MockTicketBoard>) -> String {
        let mocks = Mocks::default();
        world.ctx(|state_dir, sessions, programs, ctx| {
            let close = Close::of(state_dir, sessions, programs);
            let parts = ReviewParts {
                board: board
                    .map(|board| board as &dyn TicketBoard)
                    .ok_or(prw_core::ticketboard::signedout::SignedOut::NothingSaved),
                ..mocks.reviews(state_dir, sessions, programs)
            };
            parts
                .private(&close)
                .start(ctx, KEY, SESSION, |_, _, _| Vec::new())
                .unwrap()
        })
    }

    fn end_file(world: &mut World, written: &Value) -> Result<String, Failure> {
        let mocks = Mocks::default();
        world.ctx(|state_dir, sessions, programs, ctx| {
            let file = state_dir.join("jobs").join(SESSION).join("findings.json");
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(&file, written.to_string()).unwrap();
            let close = Close::of(state_dir, sessions, programs);
            mocks
                .reviews(state_dir, sessions, programs)
                .private(&close)
                .end(ctx, KEY, SESSION, None, |_, _, _, _| {
                    Ok::<Vec<String>, String>(Vec::new())
                })
        })
    }

    fn end(world: &mut World, findings: &Value) -> Result<String, Failure> {
        end_file(
            world,
            &json!({"head": HEAD, "summary": "a summary", "findings": findings}),
        )
    }

    fn code_finding() -> Value {
        json!({"file": "a.rs", "line": 3, "title": "A wrong total", "problem": "It adds twice", "severity": "minor"})
    }

    fn bad_finding() -> Value {
        json!({"file": "a.rs", "line": 3, "title": "A wrong total", "problem": "It adds twice", "severity": "huge"})
    }

    fn note(world: &World, kind: &str) -> Option<String> {
        keep::Keep::on(&world.conn).note_get(kind, KEY).unwrap()
    }

    fn put(world: &World, kind: &str, text: &str) {
        keep::Keep::on(&world.conn)
            .note_put(kind, KEY, text)
            .unwrap();
    }

    fn findings(world: &mut World) -> Vec<(String, String)> {
        world.ctx(|_, _, _, ctx| {
            ItemRow::list(ctx, KEY)
                .unwrap()
                .into_iter()
                .filter(|row| row.kind == "finding")
                .map(|row| (row.item, row.state))
                .collect()
        })
    }

    fn describe(world: &mut World, text: &str) {
        let mut picture = world.ctx(|_, _, _, ctx| ctx.picture(KEY).unwrap());
        picture.description = text.into();
        world.picture(&picture);
    }

    fn watch_text(world: &mut World) {
        world.ctx(|_, _, _, ctx| TextPass::watch(ctx).unwrap());
    }

    fn watch_ticket(world: &mut World, board: &MockTicketBoard) {
        world.ctx(|_, _, _, ctx| TicketPrint::of(Some(board)).watch(ctx).unwrap());
    }

    fn mark_refs(world: &World) {
        put(
            world,
            "refs-read",
            &json!({"head": HEAD, "reads": {"lib": {"a.md": "old1"}}}).to_string(),
        );
        put(world, "refs-changed", "lib changed");
        put(
            world,
            "refs-changed-repos",
            &json!({"lib": "new1"}).to_string(),
        );
    }

    fn short_line(said: &str) -> &str {
        said.lines()
            .find(|line| line.starts_with("pass: a short pass"))
            .unwrap_or_else(|| panic!("no short pass line: {said}"))
    }

    #[test]
    fn a_refused_file_of_a_references_pass_changes_nothing_and_the_next_end_keeps_the_code_findings(
    ) {
        let mut world = reviewing("typo-refs", false);
        start(&mut world, None);
        end(&mut world, &json!([code_finding()])).unwrap();
        let before = findings(&mut world);
        assert_eq!(before.len(), 1);
        let summary = note(&world, SUMMARY);
        mark_refs(&world);
        again(&mut world);
        start(&mut world, None);
        let started = note(&world, "refs-start");
        assert!(started.is_some());

        assert!(end(&mut world, &json!([bad_finding()])).is_err());
        assert_eq!(note(&world, "refs-changed").as_deref(), Some("lib changed"));
        assert_eq!(note(&world, "refs-start"), started);
        assert_eq!(findings(&mut world), before);

        end(&mut world, &json!([])).unwrap();
        assert_eq!(findings(&mut world), before);
        assert_eq!(note(&world, SUMMARY), summary);
        assert_eq!(note(&world, "refs-changed"), None);
        assert_eq!(note(&world, "refs-start"), None);
        let kept: Value = serde_json::from_str(&note(&world, "refs-read").unwrap()).unwrap();
        assert_eq!(kept["reads"]["lib"]["a.md"], "new1");
    }

    #[test]
    fn a_text_pass_that_died_is_the_same_short_pass_the_next_time_and_its_end_drops_the_mark() {
        let mut world = reviewing("typo-text", false);
        start(&mut world, None);
        end(&mut world, &json!([code_finding()])).unwrap();
        describe(&mut world, "Adds the total, with a flag");
        watch_text(&mut world);
        assert!(note(&world, "text-changed").is_some());

        let first = start(&mut world, None);
        assert!(
            first.contains("a short pass on the title and description"),
            "{first}"
        );
        assert!(note(&world, "text-changed").is_some());
        let second = start(&mut world, None);
        assert_eq!(second, first);

        end(&mut world, &json!([])).unwrap();
        assert_eq!(note(&world, "text-changed"), None);
        assert_eq!(note(&world, "text-start"), None);
        watch_text(&mut world);
        assert_eq!(note(&world, "text-changed"), None);
        assert_eq!(findings(&mut world).len(), 1);
    }

    #[test]
    fn a_ticket_pass_that_died_prints_the_same_changes_and_not_the_old_criteria() {
        let mut world = reviewing("typo-ticket", true);
        let before = reading("Add the total");
        start(&mut world, Some(&before));
        end_file(
            &mut world,
            &json!({
                "head": HEAD, "summary": "a summary", "findings": [],
                "acs": [{"ac": "1", "says": "it totals", "verdict": "met"}],
                "acs_from": "Acceptance criteria"
            }),
        )
        .unwrap();
        let after = reading("Add the total, with a flag");
        watch_ticket(&mut world, &after);
        assert_eq!(
            note(&world, "ticket-changed").as_deref(),
            Some("ORD-5 edited")
        );

        again(&mut world);
        let first = start(&mut world, Some(&after));
        assert!(
            first.contains("ticket: changed since the last review (ORD-5 edited)"),
            "{first}"
        );
        assert!(!first.contains("  AC 1"), "{first}");
        let second = start(&mut world, Some(&after));
        assert_eq!(second, first);

        end(&mut world, &json!([])).unwrap();
        assert_eq!(note(&world, "ticket-changed"), None);
        watch_ticket(&mut world, &after);
        assert_eq!(note(&world, "ticket-changed"), None);
    }

    #[test]
    fn a_decision_recheck_that_died_is_a_recheck_the_next_time_and_its_end_drops_the_mark() {
        let mut world = reviewing("typo-decided", true);
        let board = reading("Add the total");
        start(&mut world, Some(&board));
        end(&mut world, &json!([])).unwrap();
        put_decision(&world);
        watch_ticket(&mut world, &board);
        assert_eq!(
            note(&world, "ticket-changed").as_deref(),
            Some("ORD-5's decisions changed")
        );
        assert!(note(&world, "ticket-decided-at").is_some());

        again(&mut world);
        let first = start(&mut world, Some(&board));
        assert!(
            first.contains("decisions: changed since the last review"),
            "{first}"
        );
        assert!(first.contains("pass: a recheck"), "{first}");
        let second = start(&mut world, Some(&board));
        assert_eq!(second, first);

        end(&mut world, &json!([])).unwrap();
        assert_eq!(note(&world, "ticket-changed"), None);
        assert_eq!(note(&world, "ticket-decided-at"), None);
    }

    const CRITERION: &str = "  AC 1 met it totals";

    fn reviewed_with_a_criterion(name: &str) -> World {
        let mut world = reviewing(name, true);
        start(&mut world, Some(&reading("Add the total")));
        end_file(
            &mut world,
            &json!({
                "head": HEAD, "summary": "a summary", "findings": [],
                "acs": [{"ac": "1", "says": "it totals", "verdict": "met"}],
                "acs_from": "Acceptance criteria"
            }),
        )
        .unwrap();
        world
    }

    fn last_pass(world: &World) -> LastPass {
        LastPass::of(&world.conn, KEY).unwrap().unwrap()
    }

    fn a_changed_ticket_is_a_recheck(name: &str, after: &MockTicketBoard, said: &str) {
        let mut world = reviewed_with_a_criterion(name);
        watch_ticket(&mut world, after);
        assert_eq!(note(&world, "ticket-changed").as_deref(), Some(said));
        assert_eq!(reviewed_head(&world), None);

        again(&mut world);
        let first = start(&mut world, Some(after));
        assert!(
            first.contains("pass: a recheck at abc1230, the head reviewed before: the code is the same, the ticket changed: check every criterion of the new text against the PR and each earlier finding; a new finding only for a criterion the PR does not meet, or for a real defect\n"),
            "{first}"
        );
        assert!(
            first.contains(&format!("ticket: changed since the last review ({said})")),
            "{first}"
        );
        assert!(!first.contains("decisions: changed"), "{first}");
        assert!(!first.contains(CRITERION), "{first}");
        let second = start(&mut world, Some(after));
        assert_eq!(second, first);

        end(&mut world, &json!([])).unwrap();
        let pass = last_pass(&world);
        assert!(pass.recheck);
        assert_eq!(pass.previous, HEAD);
        for kind in ["ticket-changed", "ticket-edited-at", "ticket-decided-at"] {
            assert_eq!(note(&world, kind), None, "{kind}");
        }
        assert_eq!(reviewed_head(&world).as_deref(), Some(HEAD));
        watch_ticket(&mut world, after);
        assert_eq!(note(&world, "ticket-changed"), None);
    }

    #[test]
    fn an_edited_ticket_at_the_same_head_is_a_recheck_each_time_and_its_end_drops_the_mark() {
        a_changed_ticket_is_a_recheck(
            "typo-edited",
            &reading("Add the total, with a flag"),
            "ORD-5 edited",
        );
    }

    #[test]
    fn a_new_comment_at_the_same_head_is_a_recheck_each_time_and_its_end_drops_the_mark() {
        a_changed_ticket_is_a_recheck(
            "typo-commented",
            &commented("Add the total", 1),
            "ORD-5 new comment",
        );
    }

    #[test]
    fn a_push_after_a_ticket_edit_is_a_recheck_since_the_head_reviewed() {
        let mut world = reviewed_with_a_criterion("typo-edited-pushed");
        let after = reading("Add the total, with a flag");
        watch_ticket(&mut world, &after);
        let mut picture = world.ctx(|_, _, _, ctx| ctx.picture(KEY).unwrap());
        picture.head = "def4560".parse().ok();
        world.picture(&picture);

        again(&mut world);
        let said = start(&mut world, Some(&after));
        assert!(said.contains("pass: a recheck since abc1230\n"), "{said}");
        assert!(
            said.contains("range: git range-diff") && said.contains("origin/main abc1230 def4560"),
            "{said}"
        );
        assert!(
            said.contains("ticket: changed since the last review (ORD-5 edited)"),
            "{said}"
        );
        assert!(!said.contains(CRITERION), "{said}");
    }

    #[test]
    fn a_mark_from_before_the_head_was_kept_gets_one_full_review() {
        let mut world = reviewed_with_a_criterion("typo-edited-old");
        let after = reading("Add the total, with a flag");
        watch_ticket(&mut world, &after);
        keep::Keep::on(&world.conn)
            .note_del("ticket-edited-at", KEY)
            .unwrap();
        again(&mut world);
        let said = start(&mut world, Some(&after));
        assert!(said.contains("pass: a full review again"), "{said}");
    }

    fn review_now(world: &mut World, board: &MockTicketBoard) -> String {
        again_by(world, ByHand::Whole);
        start(world, Some(board))
    }

    fn assert_go_first_is_a_recheck(world: &mut World, board: &MockTicketBoard) {
        again_by(world, ByHand::First);
        let said = start(world, Some(board));
        assert!(said.contains("pass: a recheck at abc1230"), "{said}");
    }

    const REVIEW_NOW: &str = "pass: a full review: Review now at abc1230, the head reviewed before: review the whole PR as a first review\n";

    #[test]
    fn review_now_after_a_ticket_edit_is_a_full_review() {
        let mut world = reviewed_with_a_criterion("typo-edited-pressed");
        let after = reading("Add the total, with a flag");
        watch_ticket(&mut world, &after);
        let said = review_now(&mut world, &after);
        assert!(said.contains(REVIEW_NOW), "{said}");
        assert!(
            said.contains("ticket: changed since the last review (ORD-5 edited)"),
            "{said}"
        );
        end(&mut world, &json!([])).unwrap();
        assert!(!last_pass(&world).recheck);
        assert_eq!(note(&world, "ticket-changed"), None);
    }

    #[test]
    fn review_now_after_a_changed_decision_is_a_full_review() {
        let mut world = reviewed_with_a_criterion("typo-decided-pressed");
        let board = reading("Add the total");
        put_decision(&world);
        watch_ticket(&mut world, &board);
        let said = review_now(&mut world, &board);
        assert!(said.contains(REVIEW_NOW), "{said}");
        assert!(
            said.contains("decisions: changed since the last review"),
            "{said}"
        );
    }

    fn reviewed_with_a_finding(name: &str) -> World {
        let mut world = reviewing(name, false);
        start(&mut world, None);
        end(&mut world, &json!([code_finding()])).unwrap();
        world
    }

    #[test]
    fn review_now_after_a_text_edit_is_a_full_review_and_its_end_drops_the_mark() {
        let mut world = reviewed_with_a_finding("typo-text-pressed");
        describe(&mut world, "Adds the total, with a flag");
        watch_text(&mut world);
        again_by(&mut world, ByHand::Whole);
        let said = start(&mut world, None);
        assert!(said.contains(REVIEW_NOW), "{said}");
        assert!(!said.contains("a short pass"), "{said}");
        assert!(said.contains("earlier findings:\n"), "{said}");
        assert_eq!(note(&world, "text-start"), None);

        end(&mut world, &json!([])).unwrap();
        assert_eq!(note(&world, "text-changed"), None);
        watch_text(&mut world);
        assert_eq!(note(&world, "text-changed"), None);
    }

    #[test]
    fn review_now_after_a_reference_change_is_a_full_review_that_reads_the_change_too() {
        let mut world = reviewed_with_a_finding("typo-refs-pressed");
        mark_refs(&world);
        PrivateHead::clear(&world.conn, KEY).unwrap();
        again_by(&mut world, ByHand::Whole);
        let said = start(&mut world, None);
        assert!(said.contains(REVIEW_NOW), "{said}");
        assert!(!said.contains("a short pass"), "{said}");
        assert!(
            said.contains("reference repos: lib changed since the last review"),
            "{said}"
        );
        end(&mut world, &json!([])).unwrap();
        assert_eq!(note(&world, "refs-changed"), None);
    }

    #[test]
    fn go_first_after_a_text_edit_stays_the_short_pass() {
        let mut world = reviewed_with_a_finding("typo-text-first");
        describe(&mut world, "Adds the total, with a flag");
        watch_text(&mut world);
        again_by(&mut world, ByHand::First);
        let said = start(&mut world, None);
        assert!(
            short_line(&said).contains("title and description"),
            "{said}"
        );
    }

    #[test]
    fn review_now_after_a_push_is_a_full_review() {
        let mut world = reviewed_with_a_finding("typo-pushed-pressed");
        let mut picture = world.ctx(|_, _, _, ctx| ctx.picture(KEY).unwrap());
        picture.head = "def4560".parse().ok();
        world.picture(&picture);
        again_by(&mut world, ByHand::First);
        let first = start(&mut world, None);
        assert!(first.contains("pass: a recheck since abc1230\n"), "{first}");
        again_by(&mut world, ByHand::Whole);
        let said = start(&mut world, None);
        assert!(
            said.contains("pass: a full review: Review now at def4560, the last review read abc1230: review the whole PR as a first review\n"),
            "{said}"
        );
    }

    #[test]
    fn go_first_after_a_ticket_edit_is_a_recheck() {
        let mut world = reviewed_with_a_criterion("typo-edited-first");
        let after = reading("Add the total, with a flag");
        watch_ticket(&mut world, &after);
        assert_go_first_is_a_recheck(&mut world, &after);
    }

    #[test]
    fn go_first_after_a_changed_decision_is_a_recheck() {
        let mut world = reviewed_with_a_criterion("typo-decided-first");
        let board = reading("Add the total");
        put_decision(&world);
        watch_ticket(&mut world, &board);
        assert_go_first_is_a_recheck(&mut world, &board);
    }

    #[test]
    fn a_paused_recheck_of_an_edited_ticket_goes_on_as_a_recheck() {
        let mut world = reviewed_with_a_criterion("typo-edited-paused");
        let after = reading("Add the total, with a flag");
        watch_ticket(&mut world, &after);
        again(&mut world);
        let first = start(&mut world, Some(&after));
        assert!(first.contains("pass: a recheck at abc1230"), "{first}");
        world.ctx(|_, _, _, ctx| {
            let pass = ReviewPass::of(KEY);
            for (event, who) in [
                (PassEvent::Pause, prw_core::table::Who::You),
                (PassEvent::Resume, prw_core::table::Who::App),
            ] {
                pass.advance(ctx, event, who).unwrap();
            }
        });
        assert_eq!(start(&mut world, Some(&after)), first);
        end(&mut world, &json!([])).unwrap();
        assert!(last_pass(&world).recheck);
    }

    fn put_decision(world: &World) {
        let decision =
            json!([{"id": "d1", "link": "https://example.test/d1", "text": "A flag per shop"}]);
        keep::Keep::on(&world.conn)
            .note_put("ticket-decisions", TICKET, &decision.to_string())
            .unwrap();
    }

    #[test]
    fn a_references_pass_that_died_is_the_same_short_pass_the_next_time() {
        let mut world = reviewing("typo-refs-died", false);
        start(&mut world, None);
        end(&mut world, &json!([])).unwrap();
        mark_refs(&world);
        let first = start(&mut world, None);
        assert!(short_line(&first).contains("only lib changed"), "{first}");
        let second = start(&mut world, None);
        assert_eq!(short_line(&second), short_line(&first));
    }

    #[test]
    fn a_text_edited_while_the_pass_runs_marks_the_review_again_after_its_end() {
        let mut world = reviewing("typo-text-during", false);
        start(&mut world, None);
        end(&mut world, &json!([])).unwrap();
        describe(&mut world, "Adds the total, with a flag");
        watch_text(&mut world);
        start(&mut world, None);
        describe(&mut world, "Adds the total, with two flags");
        end(&mut world, &json!([])).unwrap();
        assert_eq!(note(&world, "text-changed"), None);
        watch_text(&mut world);
        assert!(note(&world, "text-changed").is_some());
        assert_eq!(reviewed_head(&world), None);
    }

    #[test]
    fn a_ticket_edited_while_the_pass_runs_marks_the_review_again_after_its_end() {
        let mut world = reviewing("typo-ticket-during", true);
        let first = reading("Add the total");
        start(&mut world, Some(&first));
        let second = reading("Add the total, with a flag");
        end(&mut world, &json!([])).unwrap();
        assert_eq!(note(&world, "ticket-changed"), None);
        watch_ticket(&mut world, &second);
        assert_eq!(
            note(&world, "ticket-changed").as_deref(),
            Some("ORD-5 edited")
        );
    }

    fn reviewed_head(world: &World) -> Option<String> {
        PrivateHead::get(&world.conn, KEY).unwrap()
    }

    #[test]
    fn a_short_pass_after_a_full_one_that_died_keeps_the_print_of_the_last_full_end() {
        let mut world = reviewing("typo-died-full", true);
        let first = reading("Add the total");
        start(&mut world, Some(&first));
        end(&mut world, &json!([])).unwrap();
        let kept = note(&world, "ticket-read");
        assert!(kept.is_some());

        let second = reading("Add the total, with a flag");
        start(&mut world, Some(&second));
        describe(&mut world, "Adds the total, with a flag");
        watch_text(&mut world);
        assert!(note(&world, "text-changed").is_some());
        start(&mut world, Some(&second));
        end(&mut world, &json!([])).unwrap();
        assert_eq!(note(&world, "ticket-read"), kept);
    }

    #[test]
    fn a_text_pass_started_before_an_update_ends_with_the_text_read_as_it_was() {
        let mut world = reviewing("typo-old-start", false);
        start(&mut world, None);
        end(&mut world, &json!([code_finding()])).unwrap();
        let read = json!({"head": HEAD, "print": "p1"}).to_string();
        put(&world, "text-read", &read);
        put(&world, "text-start", "only");

        end(&mut world, &json!([])).unwrap();
        assert_eq!(findings(&mut world).len(), 1);
        assert_eq!(findings(&mut world)[0].1, "open");
        assert_eq!(note(&world, "text-read").as_deref(), Some(read.as_str()));
        assert_eq!(note(&world, "text-start"), None);
    }
}
