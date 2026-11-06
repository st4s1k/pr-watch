//! A session on a ticket (plan or build) gets the ticket's `$WORK` folder with `--add-dir`: Claude Code refuses a
//! command on a path outside the session's folders in don't-ask mode, and the first step lists `$WORK`. A launch with
//! no ticket gets none. A plan or build prompt also says a refused command is one command, not a shut shell.
use crate::common;

use common::{World, CONFIG};

fn add_dirs(w: &World, tag: &str) -> Vec<String> {
    let launched = w.launched(tag);
    let args = launched["args"].as_array().unwrap();
    args.iter()
        .enumerate()
        .filter(|(_, arg)| *arg == "--add-dir")
        .map(|(at, _)| args[at + 1].as_str().unwrap().to_string())
        .collect()
}

fn prompt(w: &World, tag: &str) -> String {
    let launched = w.launched(tag);
    let last = launched["args"].as_array().unwrap().last().unwrap().clone();
    last.as_str().unwrap().to_string()
}

const REFUSED: &str = "A refused shell command is one command, not a shut shell.";

#[test]
fn a_plan_or_build_session_gets_its_tickets_work_folder_and_a_review_or_a_launch_without_a_ticket_none(
) {
    let w = World::new(CONFIG);
    let folder = w.folder("job");
    let at = folder.to_str().unwrap();
    for (kind, ticket) in [("plan", "API-7"), ("build", "API-8")] {
        let work = w.s.state().join("tickets").join(ticket);
        let flags = ["--repo", "orders", "--ticket", ticket, "--folder", at];
        w.start(kind, kind, &flags);
        assert_eq!(add_dirs(&w, kind), [work.display().to_string()], "{kind}");
        assert!(work.is_dir(), "{kind}: the folder is made at launch");
        assert!(prompt(&w, kind).contains(REFUSED), "{kind}");
    }

    w.start(
        "review",
        "review",
        &["--repo", "orders", "--pr", "5", "--folder", at],
    );
    assert!(add_dirs(&w, "review").is_empty());
    assert!(!prompt(&w, "review").contains(REFUSED));

    w.start("plan-none", "plan", &["--repo", "orders", "--folder", at]);
    assert!(add_dirs(&w, "plan-none").is_empty());
}
