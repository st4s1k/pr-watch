// `prw-dev worker take|next`: a message whose first line is `worker: effort=<level>` is a task for a worker tab. take
// keeps it in the tools' state folder and prints its name; next hands it over once (the settle mod clears between).
use prw_dev::workertab::{task, Task};
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

const WRAPPED: &str = "<cross-session-message from=\"uds:/tmp/cc-socks/1.sock\" from-name=\"pr-watch-dev\" from-mode=\"prompting\">\nworker: effort=high\nBuild the row.\nThen push.\n</cross-session-message>";

/// A tools folder in the target's tmp folder, removed at the end
struct Tools(PathBuf);

impl Tools {
    fn new(name: &str) -> Tools {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("workertab-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Tools(dir)
    }

    /// `prw-dev worker <args> ` with `input` on stdin: its exit code and what it printed
    fn run(&self, args: &[&str], input: &str) -> (Option<i32>, String) {
        let mut child = Command::new(env!("CARGO_BIN_EXE_prw-dev"))
            .arg("worker")
            .env("PR_WATCH_TOOLS", &self.0)
            .arg(args[0])
            .arg(&self.0)
            .args(&args[1..])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
        let out = child.wait_with_output().unwrap();
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    }
}

impl Drop for Tools {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_worker_line_makes_a_task_that_names_its_sender() {
    assert_eq!(
        task(WRAPPED),
        Some(Task {
            effort: "high".into(),
            text: "From the session pr-watch-dev, as a worker task (answer it with SendMessage):\nBuild the row.\nThen push.".into(),
        })
    );
}

#[test]
fn every_level_is_taken_and_no_other_word() {
    for level in ["low", "medium", "high", "xhigh", "max"] {
        assert_eq!(
            task(&format!("worker: effort={level}\nDo it.")).map(|t| t.effort),
            Some(level.to_string())
        );
    }
    for line in [
        "worker: effort=ultra",
        "worker: effort=",
        "worker: effort=high now",
        "Worker: effort=high",
        "effort=high",
    ] {
        assert_eq!(task(&format!("{line}\nDo it.")), None, "{line}");
    }
}

#[test]
fn a_message_with_no_such_first_line_is_no_task() {
    assert_eq!(task("Build the row.\nworker: effort=high"), None);
    assert_eq!(task(&WRAPPED.replace("worker: effort=high\n", "")), None);
    assert_eq!(task("worker: effort=high"), None); // a line with no task under it
}

#[test]
fn take_keeps_the_task_and_next_hands_it_over_once() {
    let tools = Tools::new("once");
    let (code, name) = tools.run(&["take"], WRAPPED);
    let name = name.trim();
    assert_eq!(code, Some(0));
    assert!(
        tools.0.join("state/worker-tabs").join(name).is_file(),
        "{name}"
    );
    let (_, first) = tools.run(&["next", name], "");
    let got: Task = serde_json::from_str(&first).unwrap();
    assert_eq!(got, task(WRAPPED).unwrap());
    assert_eq!(tools.run(&["next", name], ""), (Some(0), String::new()));
}

#[test]
fn take_of_a_plain_message_prints_and_keeps_nothing() {
    let tools = Tools::new("plain");
    assert_eq!(
        tools.run(&["take"], "Build the row."),
        (Some(0), String::new())
    );
    assert!(!tools.0.join("state/worker-tabs").exists());
}

#[test]
fn two_takes_get_two_names() {
    let tools = Tools::new("two");
    let (_, a) = tools.run(&["take"], WRAPPED);
    let (_, b) = tools.run(&["take"], WRAPPED);
    assert_ne!(a, b);
}

#[test]
fn next_takes_no_path_for_a_name() {
    let tools = Tools::new("path");
    fs::write(tools.0.join("secret"), "{}").unwrap();
    assert_eq!(
        tools.run(&["next", "../../secret"], ""),
        (Some(0), String::new())
    );
    assert!(tools.0.join("secret").exists());
}
