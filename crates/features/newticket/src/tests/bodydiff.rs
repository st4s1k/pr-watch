use crate::bodydiff::BodyDiff;
use serde_json::{json, Value};

const BEFORE: &str = "# Retry\nA timeout drops a request.\nIt retries on a timeout.\nIt keeps the order.\nThe retry stops after three tries.\nEach try waits longer.\nIt logs each try.\nIt never retries a refusal.\nSee the ticket.\nThat is all.";

fn kinds(rows: &Value) -> Vec<String> {
    rows.as_array()
        .unwrap()
        .iter()
        .map(|row| row["kind"].as_str().unwrap().to_string())
        .collect()
}

#[test]
fn one_line_reworded_and_four_added_say_4_added_1_changed_with_the_marked_words_and_the_folds() {
    let after = BEFORE.replace("three tries", "five tries").replace(
        "It never retries a refusal.\n",
        "It never retries a refusal.\nA retry keeps its first request id.\nIt sends no mail.\nIt shows no banner.\nIt adds no setting.\n",
    );
    let diff = BodyDiff::new(BEFORE, &after).value();
    assert_eq!(
        diff["head"],
        "Description · 4 added, 1 changed · 9 lines unchanged"
    );
    assert_eq!(
        kinds(&diff["rows"]),
        [
            "fold", "context", "removed", "added", "context", "context", "context", "added",
            "added", "added", "added", "context", "context"
        ]
    );
    assert_eq!(diff["rows"][0]["text"], "3 lines unchanged");
    assert_eq!(diff["rows"][0]["n"], 3);
    assert_eq!(
        diff["rows"][0]["lines"],
        json!([
            "# Retry",
            "A timeout drops a request.",
            "It retries on a timeout."
        ])
    );
    assert_eq!(diff["rows"][1]["text"], "It keeps the order.");
    let piece = |text: &str, marked: bool| json!({"text": text, "marked": marked});
    assert_eq!(
        diff["rows"][2]["parts"],
        json!([
            piece("The retry stops after ", false),
            piece("three", true),
            piece(" tries.", false)
        ])
    );
    assert_eq!(
        diff["rows"][3]["parts"],
        json!([
            piece("The retry stops after ", false),
            piece("five", true),
            piece(" tries.", false)
        ])
    );
    assert_eq!(
        diff["rows"][7]["parts"],
        json!([piece("A retry keeps its first request id.", false)])
    );
}

#[test]
fn a_body_with_no_change_says_no_change_and_shows_no_lines() {
    let diff = BodyDiff::new(BEFORE, &format!("{BEFORE}\n")).value();
    assert_eq!(diff["head"], "Description · no change");
    assert_eq!(diff["same"], true);
    assert_eq!(diff["rows"], json!([]));
}

#[test]
fn a_long_run_of_unchanged_lines_between_two_changes_is_one_fold_with_a_line_of_context_each_side()
{
    let before = "one\ntwo\nthree\nfour\nfive\nsix\nseven";
    let after = "one first\ntwo\nthree\nfour\nfive\nsix\nseven last";
    let diff = BodyDiff::new(before, after).value();
    assert_eq!(diff["head"], "Description · 2 changed · 5 lines unchanged");
    assert_eq!(
        kinds(&diff["rows"]),
        ["removed", "added", "context", "fold", "context", "removed", "added"]
    );
    assert_eq!(diff["rows"][3]["text"], "3 lines unchanged");
}

#[test]
fn a_removed_line_and_one_unchanged_line_count_and_a_run_of_one_line_is_shown_not_folded() {
    let diff = BodyDiff::new("keep\ngone\nsame", "keep\nsame").value();
    assert_eq!(diff["head"], "Description · 1 removed · 2 lines unchanged");
    assert_eq!(kinds(&diff["rows"]), ["context", "removed", "context"]);
    let one = BodyDiff::new("only", "only\nnew").value();
    assert_eq!(one["head"], "Description · 1 added · 1 line unchanged");
}
