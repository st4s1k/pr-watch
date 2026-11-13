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
