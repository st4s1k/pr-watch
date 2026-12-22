use prw_dev::loops::handholds::HandHolds;
use prw_dev::loops::lanequeue::LaneQueue;
use prw_dev::queue::Queue;
use prw_dev::reader::Kept;
use prw_dev::ship::lane::Lane;
use prw_dev::ship::world::Real as Ship;
use std::fs;

#[test]
fn a_runner_skips_an_item_held_by_a_hand_build_until_its_folder_goes() {
    let tools = std::env::temp_dir().join(format!("prw-held-{}", std::process::id()));
    let ship = Ship::on(Queue::at(&tools), Lane::of("tools", "1", "", "tools"));
    let queued = ship.q.pairs.root.join("tools");
    let folder = tools.join("worktree");
    fs::create_dir_all(&queued).unwrap();
    fs::create_dir_all(&folder).unwrap();
    let item = r#"{"id":"one","title":"One","size":"M","kind":"bug","lane":"tools","content":["items/one.md"],"queued":"2026-11-30 10:00"}"#;
    fs::write(queued.join("one.json"), item).unwrap();
    let free = || LaneQueue(&ship).buildable(&mut Kept::default()).len();
    assert_eq!(free(), 1);
    let state = tools.join("state");
    assert!(HandHolds::put(&state, "one", &folder.display().to_string()));
    assert_eq!(free(), 0);
    fs::remove_dir_all(&folder).unwrap();
    assert_eq!(free(), 1);
    fs::remove_dir_all(&tools).unwrap();
}

#[test]
fn a_hold_ends_by_itself_after_twelve_hours() {
    let state = std::env::temp_dir().join(format!("prw-held-old-{}", std::process::id()));
    let folder = state.display().to_string();
    assert!(HandHolds::put(&state, "one", &folder));
    assert!(HandHolds::holds(&state, "one"));
    let file = state.join("hand-builds.json");
    let mut record: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
    let at = record["one"]["at"].as_u64().unwrap_or_default();
    record["one"]["at"] = serde_json::json!(at.saturating_sub(12 * 60 * 60));
    fs::write(&file, record.to_string()).unwrap();
    assert!(!HandHolds::holds(&state, "one"));
    fs::remove_dir_all(&state).unwrap();
}
