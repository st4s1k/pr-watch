use std::time::Duration;

use super::StandIn;

#[test]
fn a_limit_is_the_given_one_and_else_its_own() {
    let limit = StandIn("PRW_STAND_IN_TEST_SECS");
    assert_eq!(limit.secs_or(7), Duration::from_secs(7));
    std::env::set_var("PRW_STAND_IN_TEST_SECS", "2");
    assert_eq!(limit.secs_or(7), Duration::from_secs(2));
    std::env::set_var("PRW_STAND_IN_TEST_SECS", "soon");
    assert_eq!(limit.secs_or(7), Duration::from_secs(7));
}
