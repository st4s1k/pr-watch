use prw_dev::reader::shares::*;

#[test]
fn three_lanes_a_job_and_the_rest_add_to_100() {
    let jobs = [("doctor".to_string(), 1.0)].into_iter().collect();
    let by = ByRunner {
        runner: 0.0,
        bugs: 3.0,
        testfix: 0.0,
        tools: 5.0,
        refactor: 0.0,
        others: 1.0,
        jobs,
    };
    let sum: f64 = [
        "runner", "bugs", "testfix", "tools", "refactor", "doctor", "others",
    ]
    .iter()
    .map(|k| by.part(k))
    .sum();
    assert!((sum - 100.0).abs() < 1e-9, "{sum}");
    assert!((by.part("tools") - 50.0).abs() < 1e-9);
    assert_eq!(
        ByRunner::default().part("tools"),
        0.0,
        "no use counted: no divide by zero"
    );
}
