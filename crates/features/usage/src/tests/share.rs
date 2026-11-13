use super::*;

fn pass(began: i64, ended: Option<i64>) -> (Pass, PathBuf) {
    let pass = Pass {
        kind: "review".into(),
        claude: String::new(),
        began,
        live: ended.is_none(),
        ended,
    };
    (pass, PathBuf::new())
}

#[test]
fn a_pass_takes_the_mean_of_the_ones_that_ended_since() {
    let passes = Passes(vec![
        pass(0, Some(600)),     // 10 min, too old
        pass(1000, Some(1600)), // 10 min
        pass(2000, Some(3800)), // 30 min
        pass(4000, None),       // still runs
    ]);
    assert_eq!(passes.average_minutes(1000), Some(20.0));
    assert_eq!(passes.average_minutes(9000), None);
}
