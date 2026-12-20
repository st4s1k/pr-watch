use prw_core::jira::adf;
use serde_json::Value;

use super::Merge;

const TABLE: &str = "| Subtask | What | Pull request | State |\n|---|---|---|---|\n";

fn nodes(markdown: &str) -> Vec<Value> {
    adf::to_adf(markdown)["content"]
        .as_array()
        .cloned()
        .unwrap_or_default()
}

#[test]
fn a_sessions_words_go_in_and_the_apps_rows_waits_and_for_qa_stay() {
    let old = nodes(&format!(
        "#### Status\n\n#### Pull requests\n\n{TABLE}| ABC-12 | Adds it | shop#7 | Merged |\n\n#### Not changed\n\nNothing.\n\n#### Waiting on\n\nMain's run of shop#7.\n\n#### For QA\n\nNo: not yet"
    ));
    let new = nodes(&format!(
        "#### Status\n\n#### Summary\n\nAdds the price.\n\n#### Pull requests\n\n{TABLE}| ABC-12 | x | shop#7 | Open |\n\n#### Not changed\n\nThe export.\n\n#### Waiting on\n\nMain's run of shop#7.\n\nThe new topic.\n\n#### For QA\n\nOpen the page."
    ));
    let merged = Merge {
        old: &old,
        new: &new,
    }
    .nodes();
    let want = nodes(&format!(
        "#### Status\n\n#### Summary\n\nAdds the price.\n\n#### Pull requests\n\n{TABLE}| ABC-12 | Adds it | shop#7 | Merged |\n\n#### Not changed\n\nThe export.\n\n#### Waiting on\n\nMain's run of shop#7.\n\nThe new topic.\n\n#### For QA\n\nNo: not yet"
    ));
    assert_eq!(merged, want);
}
