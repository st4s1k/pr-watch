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
