use prw_window::rebaseask::{Follow, RebaseFacts, RebasePr};

fn pr(key: &str, behind: u64) -> RebasePr {
    RebasePr {
        key: key.into(),
        branch: "feature/x".into(),
        base: "main".into(),
        behind,
        ..RebasePr::default()
    }
}

#[test]
fn one_pr_asks_to_rebase_it_on_its_base_and_names_what_a_push_may_drop() {
    let mut one = pr("api#199", 3);
    one.approvals = vec!["lena".into(), "james".into()];
    let facts = RebaseFacts {
        prs: vec![one],
        refused: Vec::new(),
    };
    let (title, sub, words) = facts.question().unwrap();
    assert_eq!(title, "Rebase api #199 on main?");
    assert!(sub.starts_with("api #199 · feature/x · behind 3 · drops lena, james"));
    assert!(sub.contains("Your branch moves onto main. Nobody's commits are lost; CI runs again."));
    assert!(!sub.contains("--force-with-lease"));
    assert_eq!(words, "Rebase");
}

#[test]
fn several_prs_ask_to_rebase_all_and_say_which_are_left_alone() {
    let facts = RebaseFacts {
        prs: vec![pr("api#199", 3), pr("orders#147", 12)],
        refused: vec!["web #4: a fork".into()],
    };
    let (title, sub, words) = facts.question().unwrap();
    assert_eq!(title, "Rebase 2 PRs on main?");
    assert!(sub.ends_with("Left alone: web #4: a fork"));
    assert_eq!(words, "Rebase all");
}

#[test]
fn a_pr_with_others_built_on_it_says_they_follow() {
    let mut one = pr("api#199", 1);
    one.follow = vec![Follow {
        key: "api#200".into(),
        branch: "feature/x-2".into(),
    }];
    let facts = RebaseFacts {
        prs: vec![one],
        refused: Vec::new(),
    };
    let (_, sub, _) = facts.question().unwrap();
    assert!(sub.contains(" · api #200 follows"), "{sub}");
}

#[test]
fn nothing_to_rebase_asks_nothing() {
    assert!(RebaseFacts::default().question().is_none());
}
