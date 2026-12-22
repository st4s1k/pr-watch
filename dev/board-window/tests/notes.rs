use prw_dev::notes::*;
use prw_dev::reader::queue::QueueRow;
use prw_dev::reader::releases::{Made, Release};
use std::path::Path;

fn row(made: Made, minutes: i64) -> Release {
    Release {
        made,
        tag: "v1".into(),
        at: 10_000 - minutes * 60,
        when: "x".into(),
        titles: vec!["A title".into()],
        sha: String::new(),
    }
}

#[test]
fn only_new_app_and_ticketboard_releases_are_noted() {
    for made in [Made::PrWatch, Made::Ticketboard] {
        let got = release_notes(&[row(made, 5)], 10_000);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].lines, ["A title"]);
        assert!(release_notes(&[row(made, 20)], 10_000).is_empty());
    }
    assert!(release_notes(&[row(Made::Devboard, 1)], 10_000).is_empty());
}

#[test]
fn drawn_picture_waits_surface_in_notifications_with_clickable_link() {
    std::env::remove_var("PR_WATCH_DEV_HOME");
    let home = Path::new("/Users/you");
    let pic = "~/.pr-watch-dev/mockups/card/after.png";
    let drawn = QueueRow {
        id: "card".into(),
        title: "Card layout".into(),
        picture: vec![pic.into()],
        drawn: true,
        ..QueueRow::default()
    };
    let pending = QueueRow {
        id: "other".into(),
        title: "Other".into(),
        picture: vec!["~/.pr-watch-dev/mockups/other/after.png".into()],
        drawn: false,
        ..QueueRow::default()
    };
    let got = picture_notes("queue", "App", &[drawn, pending], home);
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].key, "picture:queue:card");
    assert!(got[0].words.contains("App: Card layout"));
    assert!(got[0].words.contains("waits for your Yes"));
    assert_eq!(
        got[0].links,
        vec![NoteLink {
            label: pic.into(),
            url: "file:///Users/you/.pr-watch-dev/mockups/card/after.png".into(),
        }]
    );
}
