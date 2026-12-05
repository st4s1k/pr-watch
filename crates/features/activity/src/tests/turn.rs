use prw_core::cli::Cli;

use super::Turn;

#[test]
fn an_agy_transcript_exports_antigravity_turns_and_commands() {
    let raw = include_str!("../../../../core/src/tests/data/agy-transcript.jsonl");
    let turns = Turn::all_for(Cli::Agy, raw);
    assert_eq!(turns.len(), 2);
    assert_eq!(turns[0].who, "pr-watch");
    assert_eq!(turns[0].text, "Review the file and edit it.");
    assert_eq!(turns[1].who, "Antigravity");
    assert!(turns[1].text.contains("**read_file** `/work/repo/a.txt`"));
    assert!(turns[1].text.contains("**Command**: Push branch"));
    assert!(turns[1].text.contains("**Result (error)**"));
    assert!(turns[1].text.contains("Done reviewing a.txt."));
}
