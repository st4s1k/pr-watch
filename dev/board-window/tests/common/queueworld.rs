// A made-up queue for the tests: a clone on main with a bare origin in a temp folder, its queue made, items put in it. Nothing of this
// Mac's is read or written. Used by queuedir.rs and queueadd.rs.
#![allow(dead_code)] // each test file uses some of these

use prw_dev::queue::Queue;
use prw_dev::reader::items::Item;
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

pub fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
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

/// A clone on main with a bare origin, its dev/ pushed (the queue is not made yet)
pub fn world(name: &str) -> World {
    let tmp = Path::new(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("queuedir-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tmp);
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
    git(&clone, &["commit", "-q", "-m", "start"]);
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

/// The same with its queue made
pub fn ready(name: &str) -> World {
    let w = world(name);
    assert!(w.q.branch.ensure());
    w
}

/// Another Mac: a clone of the same origin
pub fn second(w: &World) -> Queue {
    let other = w.tmp.join("other");
    git(
        &w.tmp,
        &["clone", "-q", w.origin.to_str().unwrap(), "other"],
    );
    identity(&other);
    queue_of(&other)
}

/// An item of `lane` in `state`, its words and the commit that carries it (unless `commit` is false)
pub fn put(q: &Queue, state: &str, lane: &str, id: &str, title: &str, extra: Value, commit: bool) {
    let mut json = json!({"id": id, "title": title, "size": "S", "kind": "bug", "lane": lane, "content": [format!("items/{id}.md")], "queued": "2026-11-08 10:00"});
    for (key, value) in extra.as_object().unwrap() {
        json[key] = value.clone();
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
            d.filter_map(|e| Some(e.ok()?.file_name().into_string().ok()?))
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
