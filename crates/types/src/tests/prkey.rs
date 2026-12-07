use super::*;
use serde_json::json;

#[test]
fn a_pr_number_parses_prints_and_roundtrips_json() {
    assert_eq!("12".parse::<PrNumber>().unwrap(), PrNumber::new(12));
    assert_eq!("#12".parse::<PrNumber>().unwrap(), PrNumber::new(12));
    assert!("x".parse::<PrNumber>().is_err());
    assert!("".parse::<PrNumber>().is_err());
    assert_eq!(PrNumber::new(12).to_string(), "12");
    assert_eq!(serde_json::to_string(&PrNumber::new(12)).unwrap(), "12");
    assert_eq!(
        serde_json::from_str::<PrNumber>("12").unwrap(),
        PrNumber::new(12)
    );
}

#[test]
fn a_key_parses_and_builds_back_the_same() {
    for key in ["acme-orders#171", "acme/acme-orders#3"] {
        let pr: PrKey = key.parse().unwrap();
        assert_eq!(pr.to_string(), key);
    }
    let pr: PrKey = "acme-orders#171".parse().unwrap();
    assert_eq!(
        (pr.repo(), pr.number()),
        ("acme-orders", PrNumber::new(171))
    );
    assert_eq!(
        PrKey::new("acme-orders".parse().unwrap(), PrNumber::new(171)),
        pr
    );
}

#[test]
fn a_press_names_its_pr_and_one_left_out_or_of_a_wrong_kind_is_no_pr() {
    assert_eq!(
        PrKey::pressed(&json!({"repo": "acme-orders", "pr": 171})),
        PrKey::new("acme-orders".parse().unwrap(), PrNumber::new(171))
    );
    for request in [
        json!({}),
        json!({"repo": 5, "pr": "171"}),
        json!({"pr": -1}),
        json!({"pr": 171.0}),
        json!([]),
    ] {
        assert_eq!(
            PrKey::pressed(&request),
            PrKey::empty(PrNumber::new(0)),
            "{request}"
        );
    }
    assert_eq!(
        PrKey::pressed(&json!({"repo": "acme-orders", "pr": "171"})),
        PrKey::new("acme-orders".parse().unwrap(), PrNumber::new(0))
    );
}

#[test]
fn the_repo_of_a_key_is_read_without_its_number() {
    assert_eq!(PrKey::repo_of("acme-orders#171"), Some("acme-orders"));
    assert_eq!(
        PrKey::repo_of("acme/acme-orders#3"),
        Some("acme/acme-orders")
    );
    assert_eq!(PrKey::repo_of("acme-orders#"), Some("acme-orders"));
    assert_eq!(PrKey::repo_of("acme-orders"), None);
}

#[test]
fn a_key_text_that_is_no_key_still_reads_for_a_row() {
    assert_eq!(
        PrKey::parts_of("acme-orders#171"),
        ("acme-orders", PrNumber::new(171))
    );
    assert_eq!(
        PrKey::parts_of("acme-orders"),
        ("acme-orders", PrNumber::new(0))
    );
    assert_eq!(
        PrKey::parts_of("acme-orders#x"),
        ("acme-orders#x", PrNumber::new(0))
    );
}

#[test]
fn keys_are_told_apart_by_repo() {
    let acme_orders: crate::RepoName = "acme-orders".parse().unwrap();
    let orders: crate::RepoName = "orders".parse().unwrap();
    assert_eq!(
        PrKey::number_in("acme-orders#171", &acme_orders),
        Some(PrNumber::new(171))
    );
    assert_eq!(PrKey::number_in("acme-orders#171", &orders), None);
    assert_eq!(PrKey::number_in("acme-orders", &acme_orders), None);
    assert!(PrKey::same_repo("acme-orders#171", "acme-orders#3"));
    assert!(!PrKey::same_repo("acme-orders#171", "acme-web#171"));
    assert!(!PrKey::same_repo("acme-orders", "acme-orders"));
}

#[test]
fn a_key_is_shown_with_a_space_before_its_number() {
    assert_eq!(
        PrKey::new("acme-orders".parse().unwrap(), PrNumber::new(171)).shown(),
        "acme-orders #171"
    );
    assert_eq!(PrKey::shown_of("acme-orders#171"), "acme-orders #171");
    assert_eq!(PrKey::shown_of("SHOP-12"), "SHOP-12");
}

#[test]
fn a_bad_key_is_one_refusal_naming_it() {
    for key in ["acme-orders", "acme-orders#", "acme-orders#x", "#5x"] {
        let bad = key.parse::<PrKey>().unwrap_err();
        assert_eq!(bad.to_string(), format!("{key} is not a PR (repo#number)"));
        assert_eq!(Failure::from(bad).code, 1);
    }
}
