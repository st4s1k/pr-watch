//! The chat's refusal line (`cht-sys cht-note`) draws red: where the two one-class rules would tie, `.cht-note` must
//! come after `.cht-sys`, or be written with both classes.
use std::path::Path;

fn rule_at(css: &str, selector: &str) -> Option<usize> {
    css.lines()
        .position(|l| l.trim_start().starts_with(&format!("{selector} {{")))
}

#[test]
fn the_chats_refusal_line_draws_red_not_muted() {
    let css = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../dashboard/ui/chat/chat.css"),
    )
    .unwrap();
    let sys = rule_at(&css, ".cht-sys").expect("a .cht-sys rule");
    let both = rule_at(&css, ".cht-sys.cht-note");
    let note = rule_at(&css, ".cht-note");
    let red_wins = both.is_some() || note.is_some_and(|n| n > sys);
    assert!(
        red_wins,
        "the muted .cht-sys rule comes after .cht-note, so a refusal reads like a status line"
    );
}
