// A part too big for one build is cut into more parts, never into slices: the plan prompt says so, and no prompt names a slice.
// Real files of this tools folder, read only.
use std::fs;
use std::path::Path;

#[test]
fn a_part_too_big_is_cut_into_more_parts() {
    let runner = Path::new(env!("CARGO_MANIFEST_DIR")).join("../runner");
    let read = |file: &str| {
        fs::read_to_string(runner.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"))
    };
    let (plan, prompt) = (read("prompt-plan.md"), read("prompt.md"));
    assert!(
        plan.contains("cut into more parts"),
        "prompt-plan.md does not tell a part too big to be cut into more parts"
    );
    assert!(
        prompt.contains("(1) … ; (2) …"),
        "prompt.md does not ask for the numbered list of parts"
    );
    let tools = read("prompt-tools.md");
    assert!(
        tools.contains("(1) … ; (2) …"),
        "prompt-tools.md does not ask for the numbered list of parts"
    );
    assert!(
        plan.contains("(1) … ; (2) …"),
        "prompt-plan.md does not ask for the numbered list of parts"
    );
    for (file, text) in [
        ("prompt-plan.md", &plan),
        ("prompt.md", &prompt),
        ("prompt-tools.md", &tools),
    ] {
        assert!(!text.contains("slice"), "{file} still names a slice");
    }
}
