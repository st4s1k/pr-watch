use std::collections::BTreeMap;
use std::fs;

use prw_types::clock;

use super::*;

#[test]
fn answer_typed_counts_kinds_filters_extracts_urls_and_skips_check_done() {
    let base = prw_types::fresh_dir("prw-activity-sheet");
    let state_dir = StateDir::new(&base);
    fs::create_dir_all(state_dir.logs()).unwrap();
    fs::write(
        state_dir.config(),
        r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#,
    )
    .unwrap();
    fs::write(
        state_dir.log(log::ACTIONS),
        concat!(
            "2026-11-02T10:03:00Z orders PR 168: request changes: conflicts with main\n",
            "2026-11-02T10:04:00Z check done: 1 repos, 1 open, 0 new\n",
            "2026-11-02T10:05:00Z orders PR 167: background review finished; tmux review-orders-167 · https://github.com/acme/orders/pull/167#pullrequestreview-9\n",
        ),
    )
    .unwrap();
    fs::write(
        state_dir.log(log::SETTINGS),
        "2026-11-02T10:06:00Z config changed: check every 5 min (page)\n",
    )
    .unwrap();

    let now = clock::parse("2026-11-02T12:00:00Z").unwrap();
    let all = Sheet {
        kind: "",
        repo: "",
        page: "1",
    }
    .answer_typed(&state_dir, now, &[]);

    let expected_kinds: BTreeMap<String, usize> = [
        ("config", 1),
        ("guard", 1),
        ("learned", 0),
        ("press", 0),
        ("review", 1),
        ("update", 0),
    ]
    .into_iter()
    .map(|(k, v)| (k.to_string(), v))
    .collect();
    assert_eq!(all.kinds, expected_kinds);
    assert_eq!(all.total, 3);
    assert_eq!(all.repos, vec!["orders".to_string()]);

    let review = all
        .items
        .iter()
        .find(|item| item.kind == "review")
        .expect("review item");
    assert_eq!(review.repo.as_deref(), Some("orders"));
    assert_eq!(review.number.map(prw_types::PrNumber::get), Some(167));
    assert_eq!(review.text, "orders #167 review finished");
    assert_eq!(
        review.url.as_deref(),
        Some("https://github.com/acme/orders/pull/167#pullrequestreview-9")
    );

    let guard = all
        .items
        .iter()
        .find(|item| item.kind == "guard")
        .expect("guard item");
    assert_eq!(guard.repo.as_deref(), Some("orders"));
    assert_eq!(guard.number.map(prw_types::PrNumber::get), Some(168));
    assert_eq!(
        guard.url.as_deref(),
        Some("https://github.com/acme/orders/pull/168")
    );

    let filtered = Sheet {
        kind: "review",
        repo: "orders",
        page: "1",
    }
    .answer_typed(&state_dir, now, &[]);
    assert_eq!(filtered.total, 1);
    assert_eq!(filtered.items.len(), 1);
    assert_eq!(filtered.items[0].kind, "review");
    assert_eq!(filtered.items[0].repo.as_deref(), Some("orders"));

    let _ = fs::remove_dir_all(&base);
}
