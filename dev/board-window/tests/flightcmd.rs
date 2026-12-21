use prw_dev::cmds::toolsflight::{self, Found};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};

fn world(name: &str) -> (PathBuf, PathBuf) {
    let tools = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("flightcmd-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tools);
    fs::create_dir_all(tools.join("queue/tools")).unwrap();
    for (id, title, size, kind) in [
        ("item-built", "The item being built.", "M", "feature"),
        ("a-small-one", "A small one.", "S", "polish"),
    ] {
        let item = json!({"id": id, "title": title, "size": size, "kind": kind, "lane": "tools", "content": [format!("items/{id}.md")]});
        fs::write(
            tools.join(format!("queue/tools/{id}.json")),
            item.to_string(),
        )
        .unwrap();
    }
    let file = tools.join("state/standing-tools.json");
    (tools, file)
}

fn run(tools: &Path, file: &Path, words: &[&str]) -> i32 {
    let mut args: Vec<String> = words.iter().map(std::string::ToString::to_string).collect();
    args.extend(["--to".to_string(), file.display().to_string()]);
    toolsflight::main(tools, &args)
}

fn record(file: &Path) -> Option<Value> {
    fs::read_to_string(file)
        .ok()
        .map(|t| serde_json::from_str(&t).unwrap())
}

#[test]
fn an_item_named_by_its_start_takes_title_size_and_kind() {
    let (tools, file) = world("start");
    assert_eq!(run(&tools, &file, &["build", "--item", "A small"]), 0);
    let r = record(&file).unwrap();
    assert_eq!(
        (
            r["item"].as_str(),
            r["tools"]["size"].as_str(),
            r["tools"]["kind"].as_str()
        ),
        (Some("A small one."), Some("S"), Some("polish"))
    );
    assert_eq!(
        run(
            &tools,
            &file,
            &["build", "--item", "The item being built..."]
        ),
        0
    );
    assert_eq!(record(&file).unwrap()["tools"]["size"], "M");
    assert_eq!(run(&tools, &file, &["build", "--item", "Not there"]), 0);
    let r = record(&file).unwrap();
    assert_eq!(
        (r["item"].as_str(), r["tools"]["size"].as_str()),
        (Some("Not there"), Some(""))
    );
    let found = toolsflight::find_item(
        "A small one.",
        &[
            Found {
                title: "A small one. Part 2.".into(),
                size: "L".into(),
                kind: "bug".into(),
            },
            Found {
                title: "A small one.".into(),
                size: "S".into(),
                kind: "polish".into(),
            },
        ],
    );
    assert_eq!(
        found,
        Found {
            title: "A small one.".into(),
            size: "S".into(),
            kind: "polish".into()
        }
    );
}

#[test]
fn each_stage_keeps_when_it_began_and_no_temp_file_stays() {
    let (tools, file) = world("stages");
    assert_eq!(run(&tools, &file, &["check"]), 1);
    assert_eq!(
        run(
            &tools,
            &file,
            &["build", "--item", "Something new", "--branch", "b1"]
        ),
        0
    );
    let first = record(&file).unwrap();
    assert_eq!(
        (
            &first["item"],
            &first["stage"],
            &first["tools"]["branch"],
            &first["tools"]["by"]
        ),
        (
            &json!("Something new"),
            &json!("build"),
            &json!("b1"),
            &json!("runner")
        )
    );
    assert!(first["since"].as_i64().is_some_and(|s| s > 0));
    run(&tools, &file, &["check", "--note", "tests"]);
    run(&tools, &file, &["check", "--note", "the type check"]);
    let second = record(&file).unwrap();
    let mut stages: Vec<&String> = second["tools"]["at_stages"]
        .as_object()
        .unwrap()
        .keys()
        .collect();
    stages.sort();
    assert_eq!(stages, ["build", "check"]);
    assert_eq!(
        (&second["tools"]["note"], &second["tools"]["branch"]),
        (&json!("the type check"), &json!("b1"))
    );
    let names: Vec<_> = fs::read_dir(file.parent().unwrap())
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(names, ["standing-tools.json"]);
    run(&tools, &file, &["build", "--item", "Another one"]);
    assert_eq!(
        record(&file).unwrap()["tools"]["at_stages"]
            .as_object()
            .unwrap()
            .len(),
        1
    );
    assert_eq!(run(&tools, &file, &["nope"]), 1);
}

fn after(old: &Value, words: &[&str], when: &str) -> Value {
    let args: Vec<String> = words.iter().map(std::string::ToString::to_string).collect();
    let find = |start: &str| Found {
        title: start.to_string(),
        size: String::new(),
        kind: String::new(),
    };
    match toolsflight::moved(
        old.as_object().cloned().unwrap_or_default(),
        &args,
        &find,
        when,
    ) {
        toolsflight::Moved::Record(r) => Value::Object(r),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_move_to_build_clears_the_times_and_the_pauses_of_the_part_before() {
    let live = json!({"item": "The oak", "stage": "live", "since": "2026-10-30T09:48:00+02:00", "by": "runner", "held": {"build": 600, "check": 60},
        "at": {"build": "2026-10-30T09:00:00+02:00", "check": "2026-10-30T09:40:00+02:00", "merge": "2026-10-30T09:48:00+02:00", "live": "2026-10-30T09:48:00+02:00", "done": "2026-10-29T20:00:00+02:00"}});
    let r = after(
        &live,
        &["build", "--item", "The oak", "--branch", "tools/the-oak"],
        "2026-10-30T09:49:00+02:00",
    );
    assert_eq!(
        r["at"],
        json!({"build": "2026-10-30T09:49:00+02:00"}),
        "the check, merge, live and done times go"
    );
    assert_eq!(
        (&r["since"], r.get("held")),
        (&json!("2026-10-30T09:49:00+02:00"), None)
    );
    let check = after(&r, &["check"], "2026-10-30T10:10:00+02:00");
    assert_eq!(
        check["at"],
        json!({"build": "2026-10-30T09:49:00+02:00", "check": "2026-10-30T10:10:00+02:00"})
    );
}

#[test]
fn build_counts_from_the_start_of_its_build_session() {
    let (t49, t50, t54, t58) = (
        "2026-10-30T09:49:00+02:00",
        "2026-10-30T09:50:00+02:00",
        "2026-10-30T09:54:00+02:00",
        "2026-10-30T09:58:00+02:00",
    );
    let part = after(&json!({}), &["build", "--item", "The oak"], t49);
    let mut plan = after(&part, &["build", "--note", "planning"], t50);
    assert_eq!(
        plan["at"]["build"], t49,
        "while its plan session runs: the part's start"
    );
    plan["held"] = json!({"build": 120});
    let build = after(&plan, &["build", "--note", "building"], t54);
    assert_eq!(
        (&build["at"]["build"], &build["since"], build.get("held")),
        (&json!(t54), &json!(t54), None),
        "the build session began: Build counts from here"
    );
    let again = after(&build, &["build", "--note", "building again"], t58);
    assert_eq!(
        again["at"]["build"], t58,
        "one more build session: its own start"
    );
    assert_eq!(
        after(&build, &["build", "--item", "The oak"], t58)["since"],
        t58
    );
}

#[test]
fn by_is_kept_if_moves_only_from_the_named_stage_clear_ends_it() {
    let (tools, file) = world("by");
    run(
        &tools,
        &file,
        &["build", "--item", "By hand", "--by", "hand"],
    );
    run(&tools, &file, &["check"]);
    assert_eq!(record(&file).unwrap()["tools"]["by"], "hand");
    run(&tools, &file, &["build", "--item", "The runner's"]);
    assert_eq!(record(&file).unwrap()["tools"]["by"], "runner");
    assert_eq!(run(&tools, &file, &["done", "--if", "live"]), 0);
    assert_eq!(record(&file).unwrap()["stage"], "build");
    run(&tools, &file, &["live"]);
    run(
        &tools,
        &file,
        &[
            "done",
            "--if",
            "live",
            "--note",
            "the runners restarted on it",
        ],
    );
    let r = record(&file).unwrap();
    assert_eq!(
        (&r["stage"], &r["tools"]["note"]),
        (&json!("idle"), &json!("the runners restarted on it"))
    );
    assert_eq!(run(&tools, &file, &["clear"]), 0);
    let cleared = record(&file).expect("clear keeps standing file as idle");
    assert_eq!(
        (&cleared["stage"], &cleared["item"], &cleared["tools"]),
        (&json!("idle"), &json!(""), &serde_json::Value::Null)
    );
    assert_eq!(run(&tools, &file, &["clear"]), 0);
}

#[test]
fn a_failed_check_stays_only_for_the_call_that_names_it() {
    let (tools, file) = world("failed");
    run(&tools, &file, &["build", "--item", "On Antigravity"]);
    assert!(record(&file).unwrap()["tools"].get("link").is_none());
    run(
        &tools,
        &file,
        &["build", "--note", "building on Antigravity"],
    );
    let r = record(&file).unwrap();
    assert_eq!(r["tools"]["note"], "building on Antigravity");
    assert!(r["tools"].get("link").is_none());
    run(
        &tools,
        &file,
        &["check", "--note", "a fix session", "--failed", "tests"],
    );
    let r = record(&file).unwrap();
    assert!(r["tools"].get("link").is_none());
    assert_eq!(r["tools"]["failed"]["what"], "tests");
    assert!(r["tools"]["failed"]["at"]
        .as_str()
        .unwrap()
        .starts_with("20"));
    run(
        &tools,
        &file,
        &["check", "--note", "the runner's own check"],
    );
    let r = record(&file).unwrap();
    assert!(r["tools"].get("failed").is_none());
    assert!(r["tools"].get("link").is_none());
}

#[test]
fn a_kept_record_with_a_link_is_still_read_and_the_next_call_drops_it() {
    let (tools, file) = world("kept-link");
    assert_eq!(run(&tools, &file, &["build", "--item", "A small"]), 0);
    let mut kept = record(&file).unwrap();
    kept["tools"]["link"] = json!("x");
    fs::write(&file, kept.to_string()).unwrap();
    assert_eq!(
        run(
            &tools,
            &file,
            &["check", "--note", "the runner's own check"]
        ),
        0
    );
    let r = record(&file).unwrap();
    assert_eq!(
        (&r["item"], &r["tools"]["size"], &r["tools"]["note"]),
        (
            &json!("A small one."),
            &json!("S"),
            &json!("the runner's own check")
        )
    );
    assert!(r["tools"].get("link").is_none());
}
