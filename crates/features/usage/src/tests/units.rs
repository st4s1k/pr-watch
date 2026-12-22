use std::time::Duration;

use super::*;
use prw_types::fresh_dir;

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
    let models = ConversationUse::new(Cli::Agy, &log).models_in(i64::MIN, None);
    fs::remove_dir_all(&dir).unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].model, "Gemini 4 Neon");
    assert!((found[0].units - 2050.0).abs() < 0.01);
    assert_eq!(models, ["Gemini 4 Neon"]);
}

const NOON: i64 = 1_797_940_800;
const LINE: &str = r#"{"requestId":"r1","timestamp":"2026-12-19T10:00:00Z","message":{"id":"m1","model":"claude-opus-4","usage":{"output_tokens":10}}}"#;

fn set_clock(at: i64) {
    clock::fix(&clock::stamp(at));
}

fn log_written_at(dir: &Path, name: &str, at: i64) -> PathBuf {
    let log = dir.join(name);
    fs::write(&log, format!("{LINE}\n")).unwrap();
    let modified = SystemTime::UNIX_EPOCH + Duration::from_secs(u64::try_from(at).unwrap());
    fs::OpenOptions::new()
        .write(true)
        .open(&log)
        .unwrap()
        .set_modified(modified)
        .unwrap();
    log
}

fn is_kept(log: &Path) -> bool {
    ReadLogs::lock()
        .kept
        .contains_key(&(Cli::Claude.word(), log.to_path_buf()))
}

fn disk_questions_of_reading_twice(count: usize) -> usize {
    let dir = fresh_dir(&format!("prw-units-count-{count}"));
    set_clock(NOON);
    let logs: Vec<PathBuf> = (0..count)
        .map(|nth| log_written_at(&dir, &format!("{nth}.jsonl"), NOON))
        .collect();
    *ReadLogs::lock() = ReadLogs::default();
    DISK_QUESTIONS.set(0);
    for log in logs.iter().chain(&logs) {
        assert_eq!(replies(log).len(), 1);
    }
    let asked = DISK_QUESTIONS.get();
    let _ = fs::remove_dir_all(&dir);
    asked
}

#[test]
fn reading_many_logs_asks_the_disk_about_each_kept_log_at_most_once() {
    let asked = [50, 500].map(disk_questions_of_reading_twice);
    assert!(asked[0] <= 50 && asked[1] <= 500, "{asked:?}");
}

#[test]
fn gone_and_week_old_logs_leave_at_the_first_look_up_10_minutes_after_the_last_cleaning() {
    let dir = fresh_dir("prw-units-evict");
    set_clock(NOON);
    let fresh = log_written_at(&dir, "fresh.jsonl", NOON);
    let _ = replies(&fresh);
    let aging = log_written_at(&dir, "aging.jsonl", NOON - Span::Week.length());
    let gone = log_written_at(&dir, "gone.jsonl", NOON);
    let _ = replies(&aging);
    let _ = replies(&gone);
    fs::remove_file(&gone).unwrap();

    DISK_QUESTIONS.set(0);
    set_clock(NOON + 599);
    let _ = replies(&fresh);
    assert_eq!(DISK_QUESTIONS.get(), 0);
    assert!(is_kept(&aging) && is_kept(&gone) && is_kept(&fresh));

    set_clock(NOON + 600);
    let _ = replies(&fresh);
    assert!(!is_kept(&aging) && !is_kept(&gone) && is_kept(&fresh));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_clock_that_went_back_cleans_at_the_next_look_up() {
    let dir = fresh_dir("prw-units-clock-back");
    set_clock(NOON);
    let fresh = log_written_at(&dir, "fresh.jsonl", NOON);
    let gone = log_written_at(&dir, "gone.jsonl", NOON);
    let _ = replies(&fresh);
    let _ = replies(&gone);
    fs::remove_file(&gone).unwrap();

    set_clock(NOON - 1);
    let _ = replies(&fresh);
    assert!(!is_kept(&gone) && is_kept(&fresh));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_gone_log_that_is_asked_for_answers_empty_and_leaves_at_once() {
    let dir = fresh_dir("prw-units-gone");
    set_clock(NOON);
    let gone = log_written_at(&dir, "gone.jsonl", NOON);
    assert_eq!(replies(&gone).len(), 1);
    assert!(is_kept(&gone));
    fs::remove_file(&gone).unwrap();

    set_clock(NOON + 1);
    assert!(replies(&gone).is_empty());
    assert!(!is_kept(&gone));
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn a_log_that_grew_is_parsed_again_within_the_10_minutes() {
    let dir = fresh_dir("prw-units-grew");
    set_clock(NOON);
    let log = log_written_at(&dir, "grew.jsonl", NOON);
    assert_eq!(replies(&log).len(), 1);
    let second = LINE.replace("r1", "r2").replace("m1", "m2");
    fs::write(&log, format!("{LINE}\n{second}\n")).unwrap();

    set_clock(NOON + 1);
    assert_eq!(replies(&log).len(), 2);
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn reader_parsing_one_log_does_not_block_reader_of_another_log() {
    use std::sync::mpsc;
    use std::thread;

    let dir = fresh_dir("prw-units-lock");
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
