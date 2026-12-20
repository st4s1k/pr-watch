use super::*;

#[test]
fn a_fable_reply_weighs_twice_an_opus_one() {
    let reply = |model: &str, id: &str| {
        format!(
            r#"{{"requestId":"{id}","timestamp":"2026-11-10T10:00:00Z","message":{{"id":"{id}","model":"{model}","usage":{{"output_tokens":10}}}}}}"#
        )
    };
    let dir = std::env::temp_dir().join(format!("prw-units-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let log = dir.join("a.jsonl");
    fs::write(
        &log,
        format!(
            "{}\n{}\n",
            reply("claude-opus-5-5", "a"),
            reply("claude-fable-5-2", "b")
        ),
    )
    .unwrap();
    let found = read(&log);
    fs::remove_dir_all(&dir).unwrap();
    assert_eq!((found[0].model, found[0].units), ("Opus", 50.0));
    assert_eq!((found[1].model, found[1].units), ("Fable", 100.0));
}

#[test]
fn agy_transcript_counts_units_at_weight_one_and_names_the_model() {
    let dir = std::env::temp_dir().join(format!("prw-units-agy-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let log = dir.join("transcript_full.jsonl");
    fs::write(
        &log,
        concat!(
            r#"{"step_index":1,"source":"MODEL","type":"PLANNER_RESPONSE","status":"DONE","created_at":"2026-12-04T23:26:51Z","model":"gemini-4-neon-high","input_tokens":1000,"cache_read_tokens":500,"output_tokens":200}"#,
            "\n"
        ),
    )
    .unwrap();
    let found = replies_for(Cli::Agy, &log);
    let models = models_for(Cli::Agy, &log);
    let total = since_for(Cli::Agy, &log, 0);
    fs::remove_dir_all(&dir).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].model, "Gemini 4 Neon");
    assert!((found[0].units - 2050.0).abs() < 0.01);
    assert_eq!(models, ["Gemini 4 Neon"]);
    assert!((total - 2050.0).abs() < 0.01);
}

#[test]
fn stale_and_deleted_files_leave_read_cache_on_next_read() {
    use std::time::{Duration, SystemTime};

    let dir = std::env::temp_dir().join(format!("prw-units-evict-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let line = r#"{"requestId":"r1","timestamp":"2026-12-19T10:00:00Z","message":{"id":"m1","model":"claude-opus-4","usage":{"output_tokens":10}}}"#;

    let old_log = dir.join("old.jsonl");
    fs::write(&old_log, format!("{line}\n")).unwrap();
    let eight_days_ago = SystemTime::UNIX_EPOCH
        + Duration::from_secs(u64::try_from(clock::now() - 8 * 86_400).unwrap());
    fs::OpenOptions::new()
        .write(true)
        .open(&old_log)
        .unwrap()
        .set_modified(eight_days_ago)
        .unwrap();
    let _ = replies(&old_log);

    let gone_log = dir.join("gone.jsonl");
    fs::write(&gone_log, format!("{line}\n")).unwrap();
    let _ = replies(&gone_log);
    fs::remove_file(&gone_log).unwrap();

    let fresh_log = dir.join("fresh.jsonl");
    fs::write(&fresh_log, format!("{line}\n")).unwrap();
    let _ = replies(&fresh_log);

    let cache = READ
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner);
    assert!(!cache.contains_key(&(Cli::Claude.word(), old_log.clone())));
    assert!(!cache.contains_key(&(Cli::Claude.word(), gone_log.clone())));
    assert!(cache.contains_key(&(Cli::Claude.word(), fresh_log.clone())));
    drop(cache);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn reader_parsing_one_log_does_not_block_reader_of_another_log() {
    use std::sync::mpsc;
    use std::thread;

    let dir = std::env::temp_dir().join(format!("prw-units-lock-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let line = r#"{"requestId":"r1","timestamp":"2026-12-19T10:00:00Z","message":{"id":"m1","model":"claude-opus-4","usage":{"output_tokens":10}}}"#;

    let log_a = dir.join("a.jsonl");
    let log_b = dir.join("b.jsonl");
    fs::write(&log_a, format!("{line}\n")).unwrap();
    fs::write(&log_b, format!("{line}\n")).unwrap();

    let (entered_tx, entered_rx) = mpsc::sync_channel(1);
    let (release_tx, release_rx) = mpsc::sync_channel(1);
    let path_a = log_a.clone();
    let first = thread::spawn(move || {
        replies_for_with(Cli::Claude, &path_a, |path| {
            entered_tx.send(()).unwrap();
            release_rx.recv().unwrap();
            read(path)
        })
    });

    entered_rx.recv().unwrap();
    let second = replies_for(Cli::Claude, &log_b);
    assert_eq!(second.len(), 1);
    assert!((second[0].units - 50.0).abs() < 0.01);

    release_tx.send(()).unwrap();
    let first_found = first.join().unwrap();
    assert_eq!(first_found.len(), 1);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn written_1h_exceeding_cache_creation_tokens_does_not_lower_units() {
    let usage = serde_json::json!({
        "input_tokens": 0,
        "cache_creation_input_tokens": 100,
        "cache_creation": { "ephemeral_1h_input_tokens": 200 },
        "cache_read_input_tokens": 0,
        "output_tokens": 0
    });
    assert!((units(&usage) - 400.0).abs() < 0.01);
}
