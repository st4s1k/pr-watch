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
