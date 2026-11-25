use super::*;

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
