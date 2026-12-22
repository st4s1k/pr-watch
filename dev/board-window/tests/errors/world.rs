use prw_dev::errors::world::Real;
use std::collections::BTreeMap;

#[test]
fn the_triage_is_held_by_the_top_pause_or_its_own() {
    let paused = |ids: &[&str]| {
        ids.iter()
            .map(|id| {
                (
                    id.to_string(),
                    prw_dev::control::holds::Pause {
                        at: "2026-11-12T10:00:00".to_string(),
                        why: String::new(),
                    },
                )
            })
            .collect::<BTreeMap<_, _>>()
    };
    assert!(Real::held_by_you(&paused(&["all"])));
    assert!(Real::held_by_you(&paused(&["errors"])));
    assert!(
        !Real::held_by_you(&paused(&["bugs", "groom", "suite"])),
        "another runner's or job's Pause does not hold the triage"
    );
    assert!(!Real::held_by_you(&paused(&[])));
}
