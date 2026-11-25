// The review is the runner's own step (loops/plan.rs), so no prompt starts a review itself or names its model: runner/prompt.md,
// prompt-tools.md and prompt-agy.md hold no review subagent, no fixed Opus call and no Antigravity Opus line. Real files of this
// tools folder, read only.
use std::fs;
use std::path::Path;

#[test]
fn the_prompts_hold_no_review_subagent() {
    let runner = Path::new(env!("CARGO_MANIFEST_DIR")).join("../runner");
    for file in ["prompt.md", "prompt-tools.md", "prompt-agy.md"] {
        let text = fs::read_to_string(runner.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
        for banned in ["review subagent", "model: \"opus\"", "claude-opus-5-5-high"] {
            assert!(!text.contains(banned), "{file} still holds {banned:?}");
        }
    }
    let review =
        fs::read_to_string(runner.join("prompt-review.md")).expect("runner/prompt-review.md");
    assert!(review.contains("READY <N> finds") && review.contains("READY 0 finds"));
}
