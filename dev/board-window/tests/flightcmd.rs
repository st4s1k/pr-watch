// The tools item in flight's writer (run-queue.sh tools-flight, cmds/toolsflight.rs): an item named by its start takes its title,
// size and kind from the queue folder's files, each stage keeps when it began, who builds it is kept, a link and a failed check
// only by the call that names them. The window's reading of it: tests/toolsflight.rs. Made-up item files in a temp folder.
use prw_dev::cmds::toolsflight;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

/// A tools folder with two tools items, and the record's file in it (not yet there)
fn world(name: &str) -> (PathBuf, PathBuf) {
    let tools = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("flightcmd-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tools);
    fs::create_dir_all(tools.join("queue/tools")).unwrap();
    for (id, title, size, kind) in [("item-built", "The item being built.", "M", "feature"), ("a-small-one", "A small one.", "S", "polish")] {
        let item = json!({"id": id, "title": title, "size": size, "kind": kind, "lane": "tools", "content": [format!("items/{id}.md")]});
        fs::write(tools.join(format!("queue/tools/{id}.json")), item.to_string()).unwrap();
    }
    let file = tools.join("state/tools-flight.json");
    (tools, file)
}

/// The call's exit status, with the record's file named by --to
fn run(tools: &Path, file: &Path, words: &[&str]) -> i32 {
    let mut args: Vec<String> = words.iter().map(|w| w.to_string()).collect();
    args.extend(["--to".to_string(), file.display().to_string()]);
    toolsflight::main(tools, &args)
}

fn record(file: &Path) -> Option<Value> {
    fs::read_to_string(file).ok().map(|t| serde_json::from_str(&t).unwrap())
}

#[test]
fn an_item_named_by_its_start_takes_title_size_and_kind() {
    let (tools, file) = world("start");
    assert_eq!(run(&tools, &file, &["build", "--item", "A small"]), 0);
    let r = record(&file).unwrap();
    assert_eq!((r["item"].as_str(), r["size"].as_str(), r["kind"].as_str()), (Some("A small one."), Some("S"), Some("polish")));
    assert_eq!(run(&tools, &file, &["build", "--item", "The item being built..."]), 0); // its closing full stops do not matter
    assert_eq!(record(&file).unwrap()["size"], "M");
    assert_eq!(run(&tools, &file, &["build", "--item", "Not there"]), 0); // no file: the start itself, no size
    let r = record(&file).unwrap();
    assert_eq!((r["item"].as_str(), r["size"].as_str()), (Some("Not there"), Some("")));
    let found = toolsflight::find_item("A small one.", &[("A small one. Part 2.".into(), "L".into(), "bug".into()), ("A small one.".into(), "S".into(), "polish".into())]);
    assert_eq!(found, ("A small one.".into(), "S".into(), "polish".into())); // the whole title first
}

#[test]
fn each_stage_keeps_when_it_began_and_no_temp_file_stays() {
    let (tools, file) = world("stages");
    assert_eq!(run(&tools, &file, &["check"]), 1); // no item yet
    assert_eq!(run(&tools, &file, &["build", "--item", "Something new", "--branch", "b1"]), 0);
    let first = record(&file).unwrap();
    assert_eq!((&first["item"], &first["stage"], &first["branch"], &first["by"]), (&json!("Something new"), &json!("build"), &json!("b1"), &json!("runner")));
    let since = first["since"].as_str().unwrap();
    assert!(since.len() == 25 && since.as_bytes()[10] == b'T' && (since.as_bytes()[19] == b'+' || since.as_bytes()[19] == b'-'), "{since}");
    run(&tools, &file, &["check", "--note", "tests"]);
    run(&tools, &file, &["check", "--note", "the type check"]); // the same stage: the same start
    let second = record(&file).unwrap();
    let mut stages: Vec<&String> = second["at"].as_object().unwrap().keys().collect();
    stages.sort();
    assert_eq!(stages, ["build", "check"]);
    assert_eq!(second["at"]["build"], first["since"]);
    assert_eq!((&second["since"], &second["note"], &second["branch"]), (&second["at"]["check"], &json!("the type check"), &json!("b1")));
    let names: Vec<_> = fs::read_dir(file.parent().unwrap()).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    assert_eq!(names, ["tools-flight.json"]); // no temp file left
    run(&tools, &file, &["build", "--item", "Another one"]); // a new item starts afresh
    assert_eq!(record(&file).unwrap()["at"].as_object().unwrap().len(), 1);
    assert_eq!(run(&tools, &file, &["nope"]), 1);
}

#[test]
fn by_is_kept_if_moves_only_from_the_named_stage_clear_ends_it() {
    let (tools, file) = world("by");
    run(&tools, &file, &["build", "--item", "By hand", "--by", "hand"]);
    run(&tools, &file, &["check"]);
    assert_eq!(record(&file).unwrap()["by"], "hand"); // kept from stage to stage
    run(&tools, &file, &["build", "--item", "The runner's"]);
    assert_eq!(record(&file).unwrap()["by"], "runner"); // a new item: the tools runner's
    assert_eq!(run(&tools, &file, &["done", "--if", "live"]), 0);
    assert_eq!(record(&file).unwrap()["stage"], "build"); // not at live: no move
    run(&tools, &file, &["live"]);
    run(&tools, &file, &["done", "--if", "live", "--note", "the runners restarted on it"]);
    let r = record(&file).unwrap();
    assert_eq!((&r["stage"], &r["note"]), (&json!("done"), &json!("the runners restarted on it")));
    assert_eq!(run(&tools, &file, &["clear"]), 0);
    assert!(record(&file).is_none());
    assert_eq!(run(&tools, &file, &["clear"]), 0); // nothing to clear: fine
}

#[test]
fn a_link_and_a_failed_check_stay_only_for_the_call_that_names_them() {
    let (tools, file) = world("link");
    run(&tools, &file, &["build", "--item", "On Antigravity"]);
    assert_eq!(record(&file).unwrap()["link"], "");
    run(&tools, &file, &["build", "--note", "building on Antigravity", "--link", "https://claude.ai/code/session_01abc"]);
    let r = record(&file).unwrap();
    assert_eq!((&r["note"], &r["link"]), (&json!("building on Antigravity"), &json!("https://claude.ai/code/session_01abc")));
    run(&tools, &file, &["check", "--note", "a fix session", "--failed", "tests"]);
    let r = record(&file).unwrap();
    assert_eq!(r["link"], ""); // the next stage: no link
    assert_eq!(r["failed"]["what"], "tests");
    assert!(r["failed"]["at"].as_str().unwrap().starts_with("20"));
    run(&tools, &file, &["check", "--note", "the runner's own check"]);
    assert!(record(&file).unwrap().get("failed").is_none()); // the fix passed: back to checking
}
