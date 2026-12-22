use super::*;

fn yours(number: u64, base: &str) -> Picture {
    Picture {
        key: format!("orders#{number}"),
        mine: true,
        base: base.into(),
        head: format!("000000{number}").parse().ok(),
        ..Picture::default()
    }
}

fn cut() -> HostError {
    HostError::Garbled {
        what: String::new(),
        why: serde_json::from_str::<u8>("").expect_err("a cut answer"),
    }
}

fn tips_result(tip: Result<Option<&str>, ()>) -> Vec<Keyed<String, CommitSha>> {
    vec![Keyed {
        key: "main".into(),
        result: tip
            .map(|sha| sha.map(|sha| sha.parse().unwrap()))
            .map_err(|()| cut()),
    }]
}

fn facts(pic: &Picture) -> (String, u32, String) {
    (
        pic.tip
            .as_ref()
            .map(CommitSha::to_string)
            .unwrap_or_default(),
        pic.behind_by,
        pic.forked
            .as_ref()
            .map(CommitSha::to_string)
            .unwrap_or_default(),
    )
}

#[test]
fn a_cut_compare_keeps_the_tip_and_leaves_the_counts_unread() {
    let mut pics = vec![yours(7, "main")];
    let (plans, logs) = BehindRule::plan_compares(
        &mut pics,
        vec![None],
        None,
        &Ok(tips_result(Ok(Some("aaaa1111234")))),
        None,
    );
    assert_eq!(logs, Vec::<String>::new());
    let cut_err = serde_json::from_str::<u8>("").expect_err("cut");
    let logs = BehindRule::apply_compared(
        &mut pics,
        &plans,
        &[Err(Error::NoJson {
            repo: "acme/orders".into(),
            why: cut_err,
        })],
    );
    assert_eq!(logs.len(), 1);
    assert_eq!(facts(&pics[0]), ("aaaa111".into(), 0, String::new()));
}

#[test]
fn a_failed_compare_keeps_the_tip_and_leaves_the_counts_unread() {
    let mut pics = vec![yours(7, "main")];
    let (plans, _) = BehindRule::plan_compares(
        &mut pics,
        vec![None],
        None,
        &Ok(tips_result(Ok(Some("aaaa1111234")))),
        None,
    );
    let logs = BehindRule::apply_compared(
        &mut pics,
        &plans,
        &[Err(Error::failed("acme/orders".into(), "timed out"))],
    );
    assert_eq!(logs, Vec::<String>::new());
    assert_eq!(facts(&pics[0]), ("aaaa111".into(), 0, String::new()));
}

#[test]
fn a_cut_tip_leaves_the_base_facts_unread() {
    let mut pics = vec![yours(7, "main")];
    let (plans, logs) =
        BehindRule::plan_compares(&mut pics, vec![None], None, &Ok(tips_result(Err(()))), None);
    assert!(plans.is_empty());
    assert_eq!(logs.len(), 1);
    assert_eq!(facts(&pics[0]), (String::new(), 0, String::new()));
}

fn names(list: &[&str]) -> Vec<String> {
    list.iter().map(ToString::to_string).collect()
}

#[test]
fn a_blocked_pr_whose_checks_are_not_known_keeps_the_missing_ones_it_had() {
    let mut blocked = yours(1, "main");
    blocked.merge_state = "BLOCKED".into();
    blocked.missing_checks = vec!["a".into()];
    let mut pictures = vec![blocked, yours(2, "main")];
    BehindRule::fill_missing(&mut pictures, &[None, Some(names(&["a", "b"]))]);
    assert_eq!(pictures[0].missing_checks, ["a"]);
}

#[test]
fn a_sibling_whose_checks_are_not_known_names_none_as_missing() {
    let mut blocked = yours(1, "main");
    blocked.merge_state = "BLOCKED".into();
    let mut pictures = vec![blocked, yours(2, "main"), yours(3, "main")];
    BehindRule::fill_missing(
        &mut pictures,
        &[Some(names(&["a"])), None, Some(names(&["a", "b"]))],
    );
    assert_eq!(pictures[0].missing_checks, ["b"]);
}

#[test]
fn a_blocked_pr_of_yours_misses_the_checks_its_open_siblings_on_its_base_ran() {
    let mut blocked = yours(1, "main");
    blocked.merge_state = "BLOCKED".into();
    let sibling = Picture {
        mine: false,
        ..yours(2, "main")
    };
    let other_base = yours(3, "release");
    let mut merged = yours(4, "main");
    merged.merged = true;
    let mut closed = yours(5, "main");
    closed.closed = true;
    let mut theirs_blocked = yours(6, "main");
    theirs_blocked.mine = false;
    theirs_blocked.merge_state = "BLOCKED".into();
    let clean = yours(7, "main");
    let mut merged_blocked = yours(8, "main");
    merged_blocked.merged = true;
    merged_blocked.merge_state = "BLOCKED".into();

    let mut pictures = vec![
        blocked,
        sibling,
        other_base,
        merged,
        closed,
        theirs_blocked,
        clean,
        merged_blocked,
    ];
    let ran = vec![
        Some(names(&["build"])),
        Some(names(&["build", "lint", "Stale main"])),
        Some(names(&["deploy"])),
        Some(names(&["e2e"])),
        Some(names(&["fuzz"])),
        Some(names(&[])),
        Some(names(&[])),
        Some(names(&[])),
    ];
    BehindRule::fill_missing(&mut pictures, &ran);
    assert_eq!(pictures[0].missing_checks, vec!["lint"]);
    for pic in &pictures[1..] {
        assert_eq!(pic.missing_checks, Vec::<String>::new(), "{}", pic.key);
    }
}

#[test]
fn a_cut_read_is_logged_with_its_pr_and_what_was_cut() {
    let mut pics = vec![yours(7, "main")];
    let (_, logs) =
        BehindRule::plan_compares(&mut pics, vec![None], None, &Ok(tips_result(Err(()))), None);
    assert!(logs[0].starts_with("orders#7: "), "{}", logs[0]);
    assert!(logs[0].contains("tip"), "{}", logs[0]);

    let mut pics = vec![yours(7, "main")];
    let (plans, _) = BehindRule::plan_compares(
        &mut pics,
        vec![None],
        None,
        &Ok(tips_result(Ok(Some("aaaa1111234")))),
        None,
    );
    let logs = BehindRule::apply_compared(
        &mut pics,
        &plans,
        &[Err(Error::NoJson {
            repo: "acme/orders".into(),
            why: serde_json::from_str::<u8>("").expect_err("cut"),
        })],
    );
    assert!(logs[0].starts_with("orders#7: "), "{}", logs[0]);
    assert!(logs[0].contains("compare"), "{}", logs[0]);
}

#[test]
fn a_cut_tip_is_logged_also_when_the_count_before_is_put_back() {
    let mut pics = vec![yours(7, "main")];
    let compare = KeptCompare {
        tip: "aaaa1111234".parse().unwrap(),
        head: pics[0].head.clone().unwrap(),
        into: "main".into(),
        behind: 3,
        base: "bbbb2222345".parse().unwrap(),
    };
    let kept = HashMap::from([(pics[0].key.clone(), compare)]);
    let (_, logs) = BehindRule::plan_compares(
        &mut pics,
        vec![None],
        None,
        &Ok(tips_result(Err(()))),
        Some(&kept),
    );
    assert_eq!(pics[0].behind_by, 3);
    assert_eq!(logs.len(), 1);
    assert!(
        logs[0].starts_with("orders#7: GitHub's tip is cut ("),
        "{}",
        logs[0]
    );
}
