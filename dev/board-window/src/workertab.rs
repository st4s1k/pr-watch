// `prw-dev worker take|next <tools>`: the dev chat clears a worker tab and sets its effort by message (the maintainer,
// 2026-11-10: "I want you to be able to clear those sessions and change their effor, use plugins or whatever you
// need"). A message whose first line is `worker: effort=<low|medium|high|xhigh|max>` is such a task.
//
//     worker take <tools>         the incoming message on stdin: a task is kept in state/worker-tabs/ and its name
//                                 printed; any other message prints nothing and is read as before
//     worker next <tools> <name>  prints that task as JSON (effort, text) once and drops it
//
// The settle mod (dev/settle-mod) asks both: it takes the message before Claude reads it, runs /clear and /effort,
// then sends the text. The task waits in a file, so it outlives the clear.
use crate::cmds::devhome::DevHome;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::Read;
use std::path::Path;

const KEPT: &str = "state/worker-tabs";
const LINE: &str = "worker: effort=";
const LEVELS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];
const WRAP_OPEN: &str = "<cross-session-message ";
const WRAP_CLOSE: &str = "</cross-session-message>";

/// What the tab does after its clear: the effort to set and the text to send as the fresh chat's first message
#[derive(Serialize, Deserialize, PartialEq, Debug)]
pub struct Task {
    pub effort: String,
    pub text: String,
}

/// The task a message carries: its first line (under the cross-session wrapper, when it has one) is the worker line,
/// and the rest is the text. The wrapper goes; its sender's name leads the text, so the tab knows whom to answer
pub fn task(message: &str) -> Option<Task> {
    let message = message.trim();
    let (sender, body) = match message.strip_prefix(WRAP_OPEN) {
        Some(rest) => {
            let (head, body) = rest.split_once('\n')?;
            let name = head
                .split_once("from-name=\"")
                .and_then(|(_, n)| n.split_once('"'))
                .map(|(n, _)| n);
            (
                name,
                body.trim_end().strip_suffix(WRAP_CLOSE).unwrap_or(body),
            )
        }
        None => (None, message),
    };
    let (first, rest) = body.split_once('\n')?;
    let effort = first
        .trim_end()
        .strip_prefix(LINE)
        .filter(|level| LEVELS.contains(level))?;
    let rest = rest.trim();
    if rest.is_empty() {
        return None;
    }
    let text = match sender {
        Some(name) => format!(
            "From the session {name}, as a worker task (answer it with SendMessage):\n{rest}"
        ),
        None => rest.to_string(),
    };
    Some(Task {
        effort: effort.to_string(),
        text,
    })
}

/// Keeps the task under a name of its own and returns the name; create-new, so two takes never share a file
fn take(tools: &Path, message: &str) -> Option<String> {
    let json = serde_json::to_string(&task(message)?).ok()?;
    let dir = DevHome::of(&tools).join(KEPT);
    fs::create_dir_all(&dir).ok()?;
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos();
    (0..100)
        .map(|n| format!("{}-{stamp}-{n}", std::process::id()))
        .find(|name| {
            let made = fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(dir.join(name));
            made.is_ok() && fs::write(dir.join(name), &json).is_ok()
        })
}

/// The kept task's JSON, dropped as it is read; a name is a file name, never a path
fn next(tools: &Path, name: &str) -> Option<String> {
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
        return None;
    }
    let file = DevHome::of(&tools).join(KEPT).join(name);
    let json = fs::read_to_string(&file).ok()?;
    fs::remove_file(&file).ok()?;
    Some(json)
}

pub fn main(args: &[String]) -> i32 {
    let tools = args.get(1).map(Path::new);
    let said = match (args.first().map(String::as_str), tools) {
        (Some("take"), Some(tools)) => {
            let mut message = String::new();
            let _ = std::io::stdin().read_to_string(&mut message);
            take(tools, &message)
        }
        (Some("next"), Some(tools)) => next(tools, args.get(2).map_or("", String::as_str)),
        _ => {
            eprintln!("usage: prw-dev worker take <tools> | worker next <tools> <name>");
            return 2;
        }
    };
    if let Some(line) = said {
        println!("{line}");
    }
    0
}
