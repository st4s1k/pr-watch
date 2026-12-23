use prw_dev::errors::world::Real;
use serde_json::json;
use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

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
                        by_scan: false,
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

#[test]
fn cut_by_pause_is_true_only_for_all_pause() {
    let state = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("errors-world-pause-{}", std::process::id()));
    let _ = fs::remove_dir_all(&state);
    fs::create_dir_all(&state).unwrap();
    assert!(!Real::cut_by_pause(&state));

    fs::write(
        state.join("holds.json"),
        json!({"paused": {"errors": "2026-12-22T01:38:00"}}).to_string(),
    )
    .unwrap();
    assert!(!Real::cut_by_pause(&state));

    fs::write(
        state.join("holds.json"),
        json!({"paused": {"all": "2026-12-22T01:38:00"}}).to_string(),
    )
    .unwrap();
    assert!(Real::cut_by_pause(&state));
}
