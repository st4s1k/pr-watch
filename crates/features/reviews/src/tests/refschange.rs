use std::fs;

use prw_core::jira::confluence::ConfluencePage;
use prw_core::ticketboard::MockTicketBoard;
use prw_pr::engine::PrivateHead;
use prw_pr::picture::Picture;
use prw_settings::refcommits::RefCommits;
use prw_settings::refconfluence::PAGE_FILE;
use prw_store::keep;
use serde_json::json;

use super::*;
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
