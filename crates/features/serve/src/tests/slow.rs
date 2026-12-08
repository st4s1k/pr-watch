use std::time::Duration;

use super::Slow;

#[test]
fn a_job_over_a_second_gives_one_line_with_its_name_and_time() {
    assert_eq!(
        Slow::line("DB job at x.rs:3", Duration::from_millis(1500)).as_deref(),
        Some("serve: slow DB job at x.rs:3: 1.5 s")
    );
}

#[test]
fn a_job_under_a_second_gives_none() {
    assert_eq!(
        Slow::line("DB job at x.rs:3", Duration::from_millis(999)),
        None
    );
}
