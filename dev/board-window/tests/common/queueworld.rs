use prw_dev::program::Program;
use prw_dev::queue::Queue;
use prw_dev::reader::items::Item;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

pub const LANDED: &str = "0baff55";
pub const LANDED_FULL: &str = "0baff5584b9fd83582050c2b348c37cfa77cef03";

pub fn git(dir: &Path, args: &[&str]) -> String {
    git_env(dir, args, &[])
}

pub fn git_env(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> String {
    let out = Command::new("git")
        .env("GIT_EDITOR", "true")
        .arg("-C")
        .arg(dir)
        .args(args)
        .envs(env.iter().copied())
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

pub fn queue_of(clone: &Path) -> Queue {
    let tools = clone.join("dev");
    fs::create_dir_all(tools.join("state")).unwrap();
    fs::write(tools.join("state/queue.log"), "").unwrap();
    Queue::new(
        &tools,
        clone.to_path_buf(),
        PathBuf::from("/usr/bin/git"),
        Duration::from_secs(60),
    )
}

pub fn identity(clone: &Path) {
    git(clone, &["config", "user.name", "t"]);
    git(clone, &["config", "user.email", "t@t"]);
}

pub struct World {
    pub tmp: PathBuf,
    pub origin: PathBuf,
    pub clone: PathBuf,
    pub q: Queue,
}

pub fn world(name: &str) -> World {
    for runner_env in ["QUEUE_BY", "LIFTED"] {
        std::env::remove_var(runner_env);
    }
    let tmp = crate::common::fresh(Path::new(env!("CARGO_TARGET_TMPDIR")), "queuedir", name);
    fs::create_dir_all(&tmp).unwrap();
    let tmp = fs::canonicalize(tmp).unwrap();
    let origin = tmp.join("origin.git");
    git(&tmp, &["init", "-q", "--bare", "-b", "main", "origin.git"]);
    let clone = tmp.join("clone");
    fs::create_dir_all(clone.join("dev")).unwrap();
    git(&clone, &["init", "-q", "-b", "main"]);
    identity(&clone);
    fs::write(clone.join("dev/work.md"), "# Tools queue\n").unwrap();
    fs::write(clone.join("dev/.gitignore"), "state/\n/queue/\n").unwrap();
    git(&clone, &["add", "-A"]);
    git_env(
        &clone,
        &["commit", "-q", "-m", "start"],
        &[
            ("GIT_AUTHOR_DATE", "2026-01-01T00:00:00+00:00"),
            ("GIT_COMMITTER_DATE", "2026-01-01T00:00:00+00:00"),
        ],
    );
    git(
        &clone,
        &["remote", "add", "origin", origin.to_str().unwrap()],
    );
    git(&clone, &["push", "-q", "-u", "origin", "main"]);
    let q = queue_of(&clone);
    World {
        tmp,
        origin,
        clone,
        q,
    }
}

pub fn ready(name: &str) -> World {
    let w = world(name);
    assert!(w.q.branch.ensure());
    w
}

fn live_program(clone: &Path) -> PathBuf {
    let program = Program::of(&clone.join("dev"));
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    let not_committed = "/dev/board-window/target/\n/dev/sessions/\n";
    fs::write(clone.join(".git/info/exclude"), not_committed).unwrap();
    program
}

pub fn searches_for(w: &World, word: &str) {
    let program = live_program(&w.clone);
    let _ = fs::remove_file(&program);
    std::os::unix::fs::symlink(env!("CARGO_BIN_EXE_prw-dev"), &program).unwrap();
    let words = w.tmp.join("strings.txt");
    fs::write(&words, format!("{word}\n")).unwrap();
    std::env::set_var("PRW_STRINGS_FILE", &words);
    std::env::set_var("HOME", w.tmp.join("home"));
}

pub fn passes_dev_checks(clone: &Path) {
    let program = live_program(clone);
    fs::write(&program, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
}

pub fn second(w: &World) -> Queue {
    let other = w.tmp.join("other");
    git(
        &w.tmp,
        &["clone", "-q", w.origin.to_str().unwrap(), "other"],
    );
    identity(&other);
    queue_of(&other)
}

pub fn put(q: &Queue, state: &str, lane: &str, id: &str, title: &str, extra: Value, commit: bool) {
    let mut json = json!({"id": id, "title": title, "size": "S", "kind": "bug", "lane": lane, "queued": "2026-11-08 10:00"});
    let Value::Object(map) = extra else {
        panic!("extra is not an object");
    };
    for (key, value) in map {
        json[key] = value;
    }
    let item: Item = serde_json::from_value(json).unwrap();
    q.pairs.write(state, &item).unwrap();
    fs::create_dir_all(q.pairs.root.join("items")).unwrap();
    fs::write(
        q.pairs.root.join(format!("items/{id}.md")),
        format!("Words of {title}\n"),
    )
    .unwrap();
    if commit {
        assert!(q.branch.save(&format!("added: {id}")));
    }
}

pub fn last(w: &World) -> String {
    git(&w.origin, &["log", "-1", "--format=%s", "queue"])
}

pub fn on_origin(w: &World) -> Vec<String> {
    git(&w.origin, &["ls-tree", "-r", "--name-only", "queue"])
        .lines()
        .map(String::from)
        .collect()
}

pub fn files(q: &Queue, sub: &str) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(q.pairs.root.join(sub))
        .map(|d| {
            d.filter_map(|e| e.ok()?.file_name().into_string().ok())
                .collect()
        })
        .unwrap_or_default();
    names.sort();
    names
}

pub fn json_of(q: &Queue, rel: &str) -> Value {
    serde_json::from_str(&fs::read_to_string(q.pairs.root.join(rel)).unwrap()).unwrap()
}

pub fn log(q: &Queue) -> String {
    fs::read_to_string(q.tools.join("state/queue.log")).unwrap()
}
