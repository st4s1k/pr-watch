use std::fs;

use prw_action::action::Refs;
use prw_answers::repostool::{ReposAct, ReposPress, ReposPressOutcome};
use prw_core::git::MockGit;
use prw_core::jira::confluence::ConfluencePage;
use prw_core::jira::Fail;
use prw_core::ticketboard::signedout::SignedOut;
use prw_core::ticketboard::MockTicketBoard;
use serde_json::json;

use crate::refcommits::RefCommits;
use crate::refconfluence::{RefConfluence, PAGE_FILE, REFUSED};
use crate::refs::{label, Kind};
use crate::refsread::RefRead;
use crate::refworld::RefWorld;
use crate::repostool::ReposTool;
use crate::repostooltyped::ReposToolTyped;

const SITE: &str = "https://acme.atlassian.net";
const URL: &str = "https://acme.atlassian.net/wiki/spaces/ENG/pages/123456/Architecture+Decisions";

fn sample_page(version: u64, text: &str) -> ConfluencePage {
    ConfluencePage {
        id: "123456".into(),
        title: "Architecture decisions".into(),
        version,
        updated: "2026-11-03".into(),
        text: text.into(),
    }
}

fn board_with(result: Result<ConfluencePage, Fail>) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board.expect_site().returning(|| SITE.into());
    board
        .expect_confluence_page()
        .returning(move |_| result.clone());
    board
}

fn configure_confluence(world: &RefWorld, refs: &[&str]) {
    let config = json!({
        "me": "me",
        "jira_site": SITE,
        "repos": [{"repo": "acme/api"}],
        "reference_repos": refs,
    });
    fs::write(world.state_dir.config(), config.to_string()).unwrap();
}

#[test]
fn check_address_requires_jira_site_and_matching_wiki_link() {
    assert_eq!(
        RefConfluence::check_address(URL, SITE).unwrap().id,
        "123456"
    );
    assert!(RefConfluence::check_address(URL, "")
        .unwrap_err()
        .to_string()
        .contains("Settings › Accounts"));
    assert!(RefConfluence::check_address(
        "https://other.atlassian.net/wiki/spaces/ENG/pages/123456",
        SITE
    )
    .unwrap_err()
    .to_string()
    .contains(SITE));
    assert!(
        RefConfluence::check_address("https://acme.atlassian.net/browse/PRJ-1", SITE)
            .unwrap_err()
            .to_string()
            .contains("/wiki/")
    );
}

#[test]
fn fetch_maps_refused_token_to_settings_jira_words() {
    let board = board_with(Err(Fail::Refused("HTTP 401".into())));
    let why = RefConfluence::fetch(URL, SITE, &Ok(&board))
        .unwrap_err()
        .to_string();
    assert_eq!(why, REFUSED);
}

#[test]
fn a_synced_page_says_why_the_jira_login_is_not_there() {
    let world = RefWorld::new("confluence-login");
    configure_confluence(&world, &[URL]);
    let error = |out: SignedOut| {
        RefCommits::of(&world.state_dir, None)
            .with_board(Err(out))
            .sync()
            .unwrap()[0]["error"]
            .clone()
    };
    let keychain = "the keychain did not give the Jira login: the keychain is locked";
    assert_eq!(
        error(SignedOut::Unread(Fail::Failed {
            status: None,
            line: keychain.into(),
        })),
        json!(keychain)
    );
    assert_eq!(
        error(SignedOut::NothingSaved),
        json!("no Jira login saved, sign in at Settings › Accounts")
    );
}

fn pressed(world: &RefWorld, board: &MockTicketBoard, act: ReposAct) -> ReposPressOutcome {
    let tool = ReposTool::of(&world.state_dir, None, Err("no gh")).with_board(Some(board));
    ReposToolTyped(&tool).press_typed(&ReposPress { stamp: None, act })
}

#[test]
fn refs_add_accepts_readable_confluence_page_and_refuses_denied_token() {
    let world = RefWorld::new("confluence-add");
    configure_confluence(&world, &[]);
    let add = || ReposAct::RefsAdd { folder: URL.into() };

    let refused_board = board_with(Err(Fail::Refused("HTTP 403".into())));
    let outcome = pressed(&world, &refused_board, add());
    assert_eq!(outcome.status, 400);
    assert!(outcome.message.contains(REFUSED), "{outcome:?}");

    let ok_board = board_with(Ok(sample_page(12, "Keep services small.\n")));
    let outcome = pressed(&world, &ok_board, add());
    assert_eq!(outcome.status, 200, "{outcome:?}");

    let outcome = pressed(&world, &ok_board, ReposAct::RefsDrop { folder: URL.into() });
    assert_eq!(outcome.status, 200, "{outcome:?}");
}

#[test]
fn sync_saves_confluence_page_metadata_text_and_detects_version_change() {
    let world = RefWorld::new("confluence-sync");
    configure_confluence(&world, &[URL]);

    let board = board_with(Ok(sample_page(12, "Rule one: stay simple.\n")));
    let records = RefCommits::of(&world.state_dir, None)
        .with_board(Ok(&board))
        .sync()
        .unwrap();
    assert_eq!(records.len(), 1);
    let record = &records[0];
    assert_eq!(Kind::of(record), Kind::Confluence);
    assert_eq!(record["name"], json!("Architecture decisions"));
    assert_eq!(record["sha"], json!("12"));
    assert_eq!(record["date"], json!("2026-11-03"));
    assert_eq!(record["web"], json!(URL));
    assert_eq!(
        label(record).as_deref(),
        Some("page version 12 of 2026-11-03")
    );
    assert_eq!(
        fs::read_to_string(
            RefConfluence::of(&world.state_dir)
                .page_dir("123456")
                .unwrap()
                .join(PAGE_FILE),
        )
        .unwrap(),
        "Rule one: stay simple.\n"
    );

    let paths = vec![PAGE_FILE.to_string()];
    assert_eq!(
        RefCommits::of(&world.state_dir, None).changed("Architecture decisions", "12", &paths),
        Vec::<String>::new()
    );

    let newer = board_with(Ok(sample_page(13, "Rule one: stay simple.\nRule two.\n")));
    RefCommits::of(&world.state_dir, None)
        .with_board(Ok(&newer))
        .sync()
        .unwrap();
    assert_eq!(
        RefCommits::of(&world.state_dir, None).changed("Architecture decisions", "12", &paths),
        paths
    );
}

#[test]
fn read_refs_ls_show_diff_grep_and_permalink_work_on_a_confluence_page() {
    let world = RefWorld::new("confluence-read");
    configure_confluence(&world, &[URL]);
    let board = board_with(Ok(sample_page(12, "Rule one: stay simple.\n")));
    RefCommits::of(&world.state_dir, None)
        .with_board(Ok(&board))
        .sync()
        .unwrap();

    let mut git = MockGit::new();
    let expected_dir = RefConfluence::of(&world.state_dir)
        .page_dir("123456")
        .unwrap();
    git.expect_grep_at()
        .withf(move |dir, words, rev, _| {
            dir == expected_dir && words == ["-e", "simple"] && rev.is_none()
        })
        .returning(|_, _, _, _| Ok((true, "page.txt:1:Rule one: stay simple.\n".into())));

    let read = RefRead::of(&world.state_dir, Some(&git)).with_board(Ok(&board));
    assert_eq!(
        read.run(
            false,
            &Refs::Ls {
                repo: "Architecture decisions",
                dir: None,
            }
        )
        .unwrap(),
        "page.txt\n"
    );
    assert_eq!(
        read.run(
            false,
            &Refs::Show {
                repo: "Architecture decisions",
                path: "page.txt",
            }
        )
        .unwrap(),
        "Rule one: stay simple.\n"
    );
    assert_eq!(
        read.run(
            false,
            &Refs::Diff {
                repo: "Architecture decisions",
                from: "11",
                paths: &["page.txt"],
            }
        )
        .unwrap(),
        "== page.txt\nRule one: stay simple.\n"
    );
    assert_eq!(
        read.run(false, &Refs::Grep(&["simple", "Architecture decisions"]))
            .unwrap(),
        "Architecture decisions:page.txt:1:Rule one: stay simple.\n"
    );
    assert_eq!(
        read.run(
            false,
            &Refs::Permalink {
                repo: "Architecture decisions",
                path: "page.txt",
                lines: None,
            }
        )
        .unwrap(),
        format!("{URL}\n")
    );
}

#[test]
fn confluence_cache_rejects_traversal_page_ids() {
    let world = RefWorld::new("confluence-bad-id");
    let cache = RefConfluence::of(&world.state_dir);
    for bad in ["../../etc/passwd", "..", ".", "/abs", "a/b", "a\\b", ""] {
        assert!(cache.save_text(bad, "x").is_err(), "save {bad}");
        assert!(cache.read_text(bad).is_err(), "read {bad}");
    }
}
