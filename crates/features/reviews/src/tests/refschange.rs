use std::fs;

use prw_core::jira::confluence::ConfluencePage;
use prw_core::ticketboard::MockTicketBoard;
use prw_pr::engine::PrivateHead;
use prw_pr::picture::Picture;
use prw_settings::refcommits::RefCommits;
use prw_settings::refconfluence::PAGE_FILE;
use prw_settings::refs::Kind;
use prw_store::keep;
use serde_json::json;

use super::*;
use crate::lockqa::Source;
use crate::sessionworld::{World, KEY};

const SITE: &str = "https://acme.atlassian.net";
const URL: &str = "https://acme.atlassian.net/wiki/spaces/ENG/pages/123456/Architecture+Decisions";

fn board_at(version: u64) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board.expect_site().returning(|| SITE.into());
    board.expect_confluence_page().returning(move |_| {
        Ok(ConfluencePage {
            id: "123456".into(),
            title: "Architecture decisions".into(),
            version,
            updated: "2026-11-03".into(),
            text: format!("Version {version} rules.\n"),
        })
    });
    board
}

#[test]
fn a_newer_confluence_page_version_marks_the_review_out_of_date_by_title() {
    let mut world = World::new("refschange-confluence");
    let config = json!({
        "me": "me",
        "jira_site": SITE,
        "reference_repos": [URL],
    });
    let state_dir = world.state_dir();
    fs::write(state_dir.config(), config.to_string()).unwrap();

    let v12 = board_at(12);
    RefCommits::of(&state_dir, None)
        .with_board(Some(&v12))
        .sync();

    world.picture(&Picture {
        key: KEY.into(),
        head: "abc1230".parse().ok(),
        ..Picture::default()
    });
    world.ctx(|_, _, _, ctx| {
        PrivateHead::set(ctx.conn, KEY, "abc1230").unwrap();
        keep::Keep::on(ctx.conn)
            .note_put(
                READ,
                KEY,
                &json!({
                    "head": "abc1230",
                    "reads": {"Architecture decisions": {PAGE_FILE: "12"}}
                })
                .to_string(),
            )
            .unwrap();
        RefsChange::watch(ctx, &state_dir, None, Some(&v12)).unwrap();
    });
    assert_eq!(RefsChange::marked(&world.conn, KEY), None);

    let v13 = board_at(13);
    world.ctx(|_, _, _, ctx| {
        RefsChange::watch(ctx, &state_dir, None, Some(&v13)).unwrap();
    });
    assert_eq!(
        RefsChange::marked(&world.conn, KEY).as_deref(),
        Some("Architecture decisions changed")
    );
    assert_eq!(PrivateHead::get(&world.conn, KEY).unwrap(), None);
}

fn read_note(world: &World, reads: &serde_json::Value) {
    keep::Keep::on(&world.conn)
        .note_put(
            READ,
            KEY,
            &json!({"head": "abc1230", "reads": reads}).to_string(),
        )
        .unwrap();
}

#[test]
fn a_repo_read_outside_the_reference_repos_is_listed_with_its_commit_and_a_link() {
    let world = World::new("refschange-read-repos");
    read_note(
        &world,
        &json!({
            "acme/money-lib": {"src/lib.rs": "aaaa1111", ".": "aaaa1111"},
            "ghe.test/acme/billing": {"a.rs": "bbbb2222"},
            "Docs CI/CD": {"page": "7"},
            "architecture": {"a.md": "cccc3333"},
        }),
    );
    let known = vec![Source {
        name: "Docs CI/CD".into(),
        kind: Kind::Confluence,
        sha: "7".into(),
        date: None,
        error: None,
        web: None,
        used: false,
    }];

    let listed: Vec<(String, String, Option<String>, bool)> =
        Source::read_by(&world.conn, KEY, "s1", &known)
            .into_iter()
            .map(|one| (one.name, one.sha, one.web, one.used))
            .collect();
    assert_eq!(
        listed,
        vec![
            (
                "acme/money-lib".to_string(),
                "aaaa1111".to_string(),
                Some("https://github.com/acme/money-lib".to_string()),
                true
            ),
            (
                "ghe.test/acme/billing".to_string(),
                "bbbb2222".to_string(),
                Some("https://ghe.test/acme/billing".to_string()),
                true
            ),
        ]
    );
}

#[test]
fn a_repo_read_outside_the_reference_repos_is_never_marked_changed() {
    let world = World::new("refschange-read-unchanged");
    read_note(
        &world,
        &json!({"acme/money-lib": {"src/lib.rs": "aaaa1111"}}),
    );
    let (_, read) = RefsChange::kept_reads(&world.conn, KEY);
    let tips =
        std::collections::BTreeMap::from([("architecture".to_string(), "dddd4444".to_string())]);
    let state_dir = world.state_dir();
    assert!(RefsChange::changes(&state_dir, None, &read, &tips).is_empty());
}
