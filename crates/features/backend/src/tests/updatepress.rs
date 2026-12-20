use std::time::Duration;

use crate::cards::tests::EnvGuard;

use super::UpdatePress;

#[test]
fn follow_turn_duration_scales_with_prw_time_scale() {
    let _scaled = EnvGuard::set("PRW_TIME_SCALE", std::path::Path::new("1000"));
    assert!(UpdatePress::turn_duration() < Duration::from_secs(1));
}
