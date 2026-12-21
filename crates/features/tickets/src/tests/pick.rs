use super::*;
use std::sync::Arc;

const WATCHED: [&str; 3] = ["orders", "ops", "billing"];

#[test]
fn the_parents_prs_win_over_the_tickets_own_words() {
    assert_eq!(
        RepoPick { names: &WATCHED }.repo("Add the gift flag to orders", "", &["ops"]),
        Some("ops")
    );
}

#[test]
fn a_name_is_a_whole_word_and_without_one_the_parent_decides() {
    assert_eq!(
        RepoPick { names: &WATCHED }.repo("Fix preorders", "", &["ops"]),
        Some("ops")
    );
    assert_eq!(
        RepoPick { names: &WATCHED }.repo("Fix preorders", "", &[]),
        None
    );
    assert_eq!(
        RepoPick { names: &WATCHED }.repo("Fix it", "", &["ops", "orders"]),
        None,
        "two repos is no pick"
    );
    assert_eq!(
        RepoPick { names: &WATCHED }.repo("Orders and billing", "", &[]),
        None,
        "its own two names are no pick either"
    );
    assert_eq!(
        RepoPick { names: &WATCHED }.repo("Orders and billing", "", &["ops"]),
        Some("ops"),
        "the parent's PR decides before own ambiguous words"
    );
}

#[test]
fn the_story_names_the_repo_when_the_ticket_and_the_parents_prs_do_not() {
    assert_eq!(
        RepoPick { names: &WATCHED }.repo("Fix it", "Billing | Retry", &[]),
        Some("billing")
    );
    assert_eq!(
        RepoPick { names: &WATCHED }.repo("Fix it", "Orders and billing", &[]),
        None
    );
    assert_eq!(
        RepoPick { names: &WATCHED }.repo("Fix it", "Billing", &["ops"]),
        Some("ops"),
        "the parent's PRs come before the story's words"
    );
}

#[test]
fn the_deployable_line_and_the_components_count_as_the_tickets_own() {
    let own = RepoPick::own_text("Fix it", &["Billing"], "Why\nDeployable: orders");
    assert_eq!(
        RepoPick { names: &WATCHED }.named(&own),
        ["orders", "billing"]
    );
    let own = RepoPick::own_text("Fix it", &[], "Deployable: billing");
    assert_eq!(
        RepoPick { names: &WATCHED }.repo(&own, "", &["ops"]),
        Some("ops"),
        "the parent's PRs beat the ticket's own words"
    );
    assert_eq!(
        RepoPick { names: &WATCHED }.repo(&own, "Orders", &[]),
        Some("billing"),
        "without PRs the ticket's own words beat the story's words"
    );
}

#[test]
fn code_names_are_found_in_a_text() {
    let text = "Fix OrderService when void_flag is set, see /orders/{id}/void. Not PRJ-12 or Fix.";
    assert_eq!(
        RepoPick::names_in(text),
        ["OrderService", "void_flag", "/orders/{id}/void"]
    );
}

#[test]
fn the_repo_with_the_most_names_wins_and_a_tie_is_no_pick() {
    let counts = |a, b| vec![("orders".to_string(), a), ("ops".to_string(), b)];
    assert_eq!(RepoPick::most(&counts(2, 1)), Some("orders".into()));
    assert_eq!(RepoPick::most(&counts(1, 0)), Some("orders".into()));
    assert_eq!(RepoPick::most(&counts(1, 1)), None);
    assert_eq!(RepoPick::most(&counts(0, 0)), None);
}

#[test]
fn the_storys_module_line_beats_the_tickets_own_words() {
    let story = RepoPick::module_line("Why\nRepo / Module: orders\nMore");
    let own = RepoPick::own_text("Fix billing step", &[], "");
    let pick = RepoPick { names: &WATCHED };
    assert_eq!(pick.by_line("", &story), Some("orders"));
    assert_eq!(
        pick.repo(&own, "", &["orders"]),
        Some("orders"),
        "the parent's PRs beat the own words"
    );
    assert_eq!(
        pick.repo(&own, "Orders", &[]),
        Some("billing"),
        "without line or PRs the own words beat the story's words"
    );
}

#[test]
fn a_module_line_alone_decides_and_the_tickets_own_line_wins() {
    let pick = RepoPick { names: &WATCHED };
    assert_eq!(pick.by_line("billing", ""), Some("billing"));
    assert_eq!(pick.by_line("billing", "orders"), Some("billing"));
    assert_eq!(RepoPick::module_line("repo/module: Ops"), " ops");
    assert_eq!(RepoPick::module_line("Deployable: ops"), "");
}

#[test]
fn a_module_line_of_an_unwatched_repo_is_no_clue() {
    let pick = RepoPick { names: &WATCHED };
    assert_eq!(pick.by_line("elsewhere", ""), None);
    assert_eq!(pick.by_line("elsewhere", "orders"), Some("orders"));
    assert_eq!(
        pick.by_line("orders and ops", "billing"),
        None,
        "two repos is no pick"
    );
}

fn adf_doc(text: &str) -> serde_json::Value {
    serde_json::json!({
        "type": "doc",
        "content": [{"type": "paragraph", "content": [{"type": "text", "text": text}]}]
    })
}

fn setup_work_env(
    name: &str,
    repos: &[&str],
) -> (
    std::path::PathBuf,
    prw_types::statedir::StateDir,
    prw_store::store::Db,
) {
    let path = prw_types::fresh_dir(&format!("prw-pick-{name}"));
    let state_dir = prw_types::statedir::StateDir::new(path.clone());
    let repos: Vec<_> = repos
        .iter()
        .map(|name| serde_json::json!({"repo": format!("acme/{name}"), "name": name}))
        .collect();
    std::fs::write(
        state_dir.config(),
        serde_json::json!({"me": "me", "repos": repos}).to_string(),
    )
    .unwrap();
    let conn = prw_store::store::open(&state_dir.db()).unwrap();
    (path, state_dir, conn)
}

#[test]
fn a_repo_service_line_decides_even_when_a_subtasks_title_names_another_repo() {
    assert_eq!(
        RepoPick::module_line("Why\nRepo / Service: acme-accounts"),
        " acme-accounts"
    );
    assert_eq!(RepoPick::module_line("repo/service: accounts"), " accounts");

    let (path, state_dir, mut conn) = setup_work_env("service-line", &["accounts", "platform"]);
    let story = serde_json::json!({
        "key": "PRJ-7205",
        "title": "Platform team van",
        "components": [],
        "descriptionDoc": adf_doc("Why\nRepo / Service: acme-accounts"),
    });
    let subtask = serde_json::json!({
        "key": "PRJ-7266",
        "title": "Platform team van",
        "components": [],
        "parent": {"key": "PRJ-7205"},
        "descriptionDoc": serde_json::Value::Null,
    });
    crate::read::Read::keep(
        &mut conn,
        Arc::new(serde_json::json!({"rows": [subtask.clone(), story]})),
    );
    assert_eq!(
        crate::work::Work::pick_repo(&state_dir, &conn, None, None, &subtask),
        "accounts"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn sibling_prs_beat_title_words_and_two_repos_or_non_code_merges_do_not_pick() {
    let pick = RepoPick {
        names: &["accounts", "platform"],
    };
    assert_eq!(
        pick.repo(
            "[BE] Print holiday greetings for Platform team parcel boxes",
            "",
            &["accounts"]
        ),
        Some("accounts")
    );
    assert_eq!(
        pick.repo(
            "[BE] Print holiday greetings for Platform team parcel boxes",
            "",
            &["accounts", "platform"]
        ),
        None
    );
    assert_eq!(
        pick.repo(
            "[BE] Print holiday greetings for Platform team parcel boxes",
            "",
            &[]
        ),
        Some("platform")
    );

    let (path, state_dir, mut conn) = setup_work_env("merged-noncode", &["accounts", "platform"]);
    let story = serde_json::json!({
        "key": "PRJ-7205",
        "title": "Story",
        "components": [],
        "descriptionDoc": serde_json::Value::Null,
    });
    let sibling = serde_json::json!({
        "key": "PRJ-7364",
        "title": "Sibling",
        "components": [],
        "parent": {"key": "PRJ-7205"},
        "descriptionDoc": serde_json::Value::Null,
    });
    let subtask = serde_json::json!({
        "key": "PRJ-7941",
        "title": "[BE] Print holiday greetings for Platform team parcel boxes",
        "components": [],
        "parent": {"key": "PRJ-7205"},
        "descriptionDoc": serde_json::Value::Null,
    });
    crate::read::Read::keep(
        &mut conn,
        Arc::new(serde_json::json!({"rows": [subtask.clone(), sibling, story]})),
    );
    let merged_pic = prw_pr::picture::Picture {
        mine: true,
        ticket: "PRJ-7364".parse().ok(),
        merged: true,
        ..prw_pr::picture::Picture::default()
    };
    prw_store::keep::Keep::on(&conn)
        .put_picture(
            prw_pr::engine::PR,
            "accounts#192",
            1_000_000,
            &serde_json::to_string(&merged_pic).unwrap(),
        )
        .unwrap();
    let mut doc_reads = prw_core::githost::MockGitHost::new();
    doc_reads
        .expect_files()
        .times(1)
        .returning(|_, _| Ok(vec!["docs/guide.md".into()]));
    assert_eq!(
        crate::work::Work::pick_repo(&state_dir, &conn, None, Some(&doc_reads), &subtask),
        "platform",
        "a merged PR that changed no code is skipped so title words decide"
    );
    drop(conn);
    let _ = std::fs::remove_dir_all(path);
}

#[test]
fn by_code_picks_the_sole_winning_repo_and_returns_none_on_tie_or_missing_branches() {
    use prw_core::githost::MockGitHost;

    let repo = |name: &str| Repo::at("", format!("acme/{name}").parse().unwrap());
    let watched = [repo("accounts"), repo("billing")];
    let mut winner = MockGitHost::new();
    winner
        .expect_code_holds()
        .returning(|repo, name| Ok(repo.name.as_str() == "billing" && name == "InvoiceService"));
    assert_eq!(
        RepoPick::by_code(Some(&winner), &watched, "Fix InvoiceService"),
        Some("billing".into())
    );

    let mut tied = MockGitHost::new();
    tied.expect_code_holds().returning(|_, _| Ok(true));
    assert_eq!(
        RepoPick::by_code(Some(&tied), &watched, "Fix InvoiceService"),
        None
    );
    assert_eq!(
        RepoPick::by_code(None, &watched, "Fix InvoiceService"),
        None
    );
}

#[test]
fn a_failed_code_search_in_one_repo_picks_no_repo_and_searches_no_more() {
    use prw_core::githost::MockGitHost;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let repo = |name: &str| Repo::at("", format!("acme/{name}").parse().unwrap());
    let watched = [repo("accounts"), repo("billing")];
    let calls = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&calls);
    let mut limited = MockGitHost::new();
    limited.expect_code_holds().returning(move |repo, _| {
        counted.fetch_add(1, Ordering::SeqCst);
        match repo.name.as_str() {
            "accounts" => Err(prw_core::HostError::Said("rate limit reached".into())),
            _ => Ok(true),
        }
    });
    let (picked, lines) = prw_core::log::captured(|| {
        RepoPick::by_code(Some(&limited), &watched, "Fix InvoiceService")
    });
    assert_eq!(picked, None, "billing answering alone is no win");
    assert_eq!(
        calls.load(Ordering::SeqCst),
        1,
        "the limit that failed one search fails the next too"
    );
    assert_eq!(
        lines,
        vec![
            "tickets: GitHub code search failed in accounts, so no repo is picked by code: rate limit reached"
                .to_string()
        ]
    );
}

#[test]
fn a_code_search_that_fails_after_some_answered_picks_no_repo() {
    use prw_core::githost::MockGitHost;

    let repo = |name: &str| Repo::at("", format!("acme/{name}").parse().unwrap());
    let watched = [repo("accounts"), repo("billing")];
    let mut partly = MockGitHost::new();
    partly
        .expect_code_holds()
        .returning(|repo, name| match (repo.name.as_str(), name) {
            ("accounts", "InvoiceService") => Ok(true),
            ("accounts", _) => Err(prw_core::HostError::Said("rate limit reached".into())),
            _ => Ok(true),
        });
    assert_eq!(
        RepoPick::by_code(
            Some(&partly),
            &watched,
            "Fix InvoiceService and LedgerEntry"
        ),
        None,
        "accounts and billing would be compared on different names"
    );
}

mod random_texts {
    use proptest::prelude::*;
    use testkit::Texts;

    use super::super::RepoPick;
    use super::WATCHED;

    fn tickets() -> BoxedStrategy<String> {
        Texts::new()
            .pieces(&[
                "orders",
                "OPS",
                "Billing",
                "repo / module:",
                "deployable:",
                "/src/a_b/c-d",
                "OrderFeed",
                "retry_count",
                "_",
                "\u{130}",
                "\u{df}",
                "(",
                ")",
                "{",
                "}",
            ])
            .samples(&[
                "Add the gift flag to orders\nrepo / module: ops\ndeployable: billing",
                "Fix OrderFeed and retry_count in /src/orders/{id}/lines.\nSee \u{e9}\u{2014}",
            ])
            .strategy()
    }

    proptest! {
        #[test]
        fn a_ticket_text_names_a_repo_or_none_without_stopping(own in tickets(), story in tickets(), parent in prop::sample::select(vec![vec![], vec!["ops"]])) {
            let pick = RepoPick { names: &WATCHED };
            let _ = pick.by_line(&own, &story);
            let _ = pick.repo(&own, &story, &parent);
            let _ = RepoPick::own_text(&own, &["Orders"], &story);
            let _ = RepoPick::module_line(&story);
            let _ = RepoPick::names_in(&own);
        }
    }
}
