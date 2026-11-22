use super::*;

fn states(moves: &[(usize, i64)]) -> Vec<String> {
    let pass = Pass { moves, skips: &[] };
    pass.steps(&[], &Ending::Running)
        .iter()
        .map(|step| step["state"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn an_ending_pass_is_at_its_verdict_whatever_its_last_mark() {
    let marked = Runs::shown(vec![(2, 10), (3, 20), (4, 30)], Some(40));
    assert_eq!(marked.last(), Some(&(6, 40)));
    let unmarked = Runs::shown(vec![], Some(40));
    assert_eq!(unmarked, [(6, 40)]);
    for moves in [marked, unmarked] {
        assert_eq!(
            states(&moves),
            ["done", "done", "done", "done", "done", "working"]
        );
    }
}

#[test]
fn a_running_pass_keeps_its_marks() {
    assert_eq!(Runs::shown(vec![(4, 30)], None), [(4, 30)]);
    assert!(Runs::shown(vec![], None).is_empty());
    assert_eq!(Runs::shown(vec![(6, 30)], Some(40)), [(6, 30)]);
}

fn running_states(moves: &[(usize, i64)], private: bool) -> Vec<String> {
    Runs::running(moves, &[], private)
        .iter()
        .map(|step| step["state"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn a_running_private_pass_skips_lock_comments_and_verdict() {
    assert_eq!(
        running_states(&[(3, 10)], true),
        ["skipped", "done", "working", "waiting", "skipped", "skipped"]
    );
    assert_eq!(
        running_states(&[(3, 10)], false),
        ["done", "done", "working", "waiting", "waiting", "waiting"]
    );
}
