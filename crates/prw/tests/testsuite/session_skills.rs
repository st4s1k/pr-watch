//! The session-only skills (pr-check, pr-conflict, pr-fix, pr-implement) load only in the sessions PR Watch starts: a
//! session of a kind that uses one gets the plugin folder of them on its command line, a review gets none.
use crate::common;

use common::{World, CONFIG};

fn plugin_dir(w: &World, tag: &str) -> Option<String> {
    let launched = w.launched(tag);
    let args = launched["args"].as_array().unwrap();
    args.iter()
        .position(|arg| arg == "--plugin-dir")
        .map(|at| args[at + 1].as_str().unwrap().to_string())
}

#[test]
fn a_session_of_a_kind_that_uses_a_session_only_skill_gets_the_plugin_folder() {
    let w = World::new(CONFIG);
    let folder = w.folder("orders-121");
    let at = folder.to_str().unwrap();
    let plugin = w.s.state().join("session-skills");

    // not installed yet: no flag, since Claude Code refuses a folder it cannot find
    w.start(
        "fix-none",
        "fix",
        &["--repo", "orders", "--pr", "121", "--folder", at],
    );
    assert_eq!(plugin_dir(&w, "fix-none"), None);

    std::fs::create_dir_all(&plugin).unwrap();
    for (tag, kind, id) in [("fix", "fix", "125"), ("conflict", "conflict", "122")] {
        w.start(tag, kind, &["--repo", "orders", "--pr", id, "--folder", at]);
        assert_eq!(
            plugin_dir(&w, tag).as_deref(),
            Some(plugin.to_str().unwrap()),
            "{kind}"
        );
        let args = w.launched(tag)["args"].clone();
        let prompt = args.as_array().unwrap().last().unwrap().to_string();
        assert!(
            prompt.contains(&format!("Use the prw:prw-pr-{kind} skill")),
            "{prompt}"
        );
    }
    w.start(
        "review",
        "review",
        &["--repo", "orders", "--pr", "123", "--folder", at],
    );
    assert_eq!(
        plugin_dir(&w, "review"),
        None,
        "a review uses none of the four"
    );
}
