use prw_dev::loops::workers::Worker;
use serde_json::json;

#[test]
fn a_start_clears_the_claims_of_workers_over_the_count() {
    let file = std::env::temp_dir().join(format!("prw-workers-{}.json", std::process::id()));
    std::fs::write(&file, r#"{"1":["Own."],"2":["Two."],"3":["C one."]}"#).unwrap();
    let _ = Worker::new(Some((file.clone(), "1".into())), 2);
    let record: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&file).unwrap()).unwrap();
    let _ = std::fs::remove_file(&file);
    assert_eq!(record, json!({"1": [], "2": ["Two."]}));
}

#[test]
fn the_other_worker_holds_an_item_by_any_of_its_pieces() {
    let record = json!({"1": ["First one.", "A pair · Its part"], "2": ["Second one"]});
    let record = record.as_object().unwrap();
    assert!(
        Worker::taken_by(record, "2", "First one") && !Worker::taken_by(record, "1", "First one.")
    );
    assert!(
        Worker::taken_by(record, "2", "Its part.")
            && Worker::taken_by(record, "1", "Second one. · Other")
    );
    assert!(
        !Worker::taken_by(record, "2", "Third one.")
            && !Worker::taken_by(json!({"1": "no list"}).as_object().unwrap(), "2", "no list")
    );
}

#[test]
fn taken_by_other_ignores_own_shipping() {
    let file = std::env::temp_dir().join(format!("prw-workers-other-{}.json", std::process::id()));
    std::fs::write(&file, r#"{"1":["Mine."],"2":["Other."]}"#).unwrap();
    let worker = Worker::new(Some((file.clone(), "1".into())), 2);
    assert!(!worker.taken_by_other("Mine."));
    assert!(worker.taken_by_other("Other."));
    assert!(!worker.taken_by_other("Free."));
    let _ = std::fs::remove_file(&file);
}

#[test]
fn shrinking_workers_keeps_claims_of_draining_workers_with_active_flight() {
    let dir = std::env::temp_dir().join(format!("prw-workers-drain-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let claims = dir.join("workers-tools.json");
    std::fs::write(&claims, r#"{"1":[],"2":[],"3":["Draining item."]}"#).unwrap();
    std::fs::write(
        dir.join("standing-tools3.json"),
        r#"{"version":1,"lane":"tools","worker":"tools3","item":"Draining item.","stage":"build","since":1,"pid":0,"at":1}"#,
    )
    .unwrap();

    let mut worker_one = Worker::new(Some((claims.clone(), "1".into())), 1);
    let mut worker_two = Worker::new(Some((claims.clone(), "2".into())), 1);

    assert!(worker_one.taken_by_other("Draining item."));
    assert!(!worker_one.claim("Draining item.").unwrap());
    assert!(worker_two.taken_by_other("Draining item."));
    assert!(!worker_two.claim("Draining item.").unwrap());

    let record: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&claims).unwrap()).unwrap();
    assert_eq!(record["3"], json!(["Draining item."]));

    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_claim_that_could_not_be_saved_is_refused() {
    let dir = std::env::temp_dir().join(format!("prw-workers-unsaved-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let plain = dir.join("plain");
    std::fs::write(&plain, "not a folder").unwrap();
    let claims = plain.join("state/workers-tools.json");
    let mut worker = Worker::new(Some((claims.clone(), "1".into())), 2);
    let claimed = worker.claim("Item one.");
    let _ = std::fs::remove_dir_all(&dir);
    let why = claimed.unwrap_err().to_string();
    assert!(
        why.contains(&plain.join("state").display().to_string()),
        "error should name path: {why}"
    );
}

#[test]
fn a_saved_claim_is_seen_by_the_other_worker() {
    let dir = std::env::temp_dir().join(format!("prw-workers-saved-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let claims = dir.join("workers-tools.json");
    let mut worker_one = Worker::new(Some((claims.clone(), "1".into())), 2);
    let worker_two = Worker::new(Some((claims, "2".into())), 2);
    let claimed = worker_one.claim("Item one.").unwrap();
    let seen = worker_two.taken_by_other("Item one.");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(claimed);
    assert!(seen);
}

#[test]
fn an_unsaved_release_still_clears_building() {
    let dir = std::env::temp_dir().join(format!("prw-workers-release-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let state = dir.join("state");
    std::fs::create_dir_all(&state).unwrap();
    let claims = state.join("workers-tools.json");
    let mut worker = Worker::new(Some((claims.clone(), "1".into())), 2);
    assert!(worker.claim("Item one.").unwrap());

    std::fs::remove_dir_all(&state).unwrap();
    std::fs::write(&state, "not a folder").unwrap();
    assert!(worker.claim("").is_err());

    std::fs::remove_file(&state).unwrap();
    std::fs::create_dir_all(&state).unwrap();
    let done = std::thread::spawn(String::new);
    worker.ship("Item two.".into(), done);
    let saved = std::fs::read_to_string(&claims).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        !saved.contains("Item one."),
        "finished item stayed in claims: {saved}"
    );
}
