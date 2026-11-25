// The pre-commit hook checks the DECISIONS.md lines a commit adds, and only those: an old line never reaches the check, and an index line is skipped. The pure part: which added lines go to the check.
use prw_dev::decisionswriting::DecisionsWriting;

#[test]
fn only_added_prose_lines_are_checked_and_index_lines_are_skipped() {
    let diff = "--- a/DECISIONS.md\n+++ b/DECISIONS.md\n@@ -3,0 +4,2 @@\n+- **[A title.](decisions/a.md)** — 2026-11-20\n+A plain new line.\n-removed\n@@ -9,0 +10 @@\n+Second hunk.\n";
    assert_eq!(
        DecisionsWriting::added_prose(diff),
        "\nA plain new line.\n\nSecond hunk.\n"
    );
}
