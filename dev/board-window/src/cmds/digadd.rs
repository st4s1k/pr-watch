use super::devhome::DevHome;
use crate::queue::Queue;
use jiff::Zoned;
use serde_json::json;
use std::fs;
use std::path::Path;

pub const MARK: &str = "Dig: queued";

pub fn mark(topic_file: &Path, on: bool) {
    let Ok(text) = fs::read_to_string(topic_file) else {
        return;
    };
    let mut out = String::new();
    let mut put = !on;
    for line in text.split_inclusive('\n').filter(|l| l.trim_end() != MARK) {
        out.push_str(line);
        if !put && line.contains("State:") {
            if !line.ends_with('\n') {
                out.push('\n');
            }
            out.push_str(MARK);
            out.push('\n');
            put = true;
        }
    }
    if out != text {
        let _ = fs::write(topic_file, out);
    }
}

fn add(tools: &Path, topic: &str, brief: &str) -> Result<(), String> {
    let topic_file = DevHome::of(tools).join(format!("topics/{topic}.md"));
    if !topic_file.is_file() {
        return Err(format!("no topic file: {}", topic_file.display()));
    }
    let q = Queue::at(tools);
    if !q.branch.ensure() {
        return Err("the queue's folder is not there (see queue.log)".to_string());
    }
    let folder = q.pairs.root.join("digs");
    let file = folder.join(format!("{topic}.json"));
    if file.exists() {
        return Err(format!(
            "a dig of {topic} is there already: {}",
            file.display()
        ));
    }
    let queued = Zoned::now().strftime("%Y-%m-%d %H:%M").to_string();
    let dig =
        json!({"topic": topic, "brief": brief, "queued": queued, "tries": 0, "state": "queued"});
    fs::create_dir_all(&folder)
        .and_then(|()| fs::write(&file, format!("{dig:#}\n")))
        .map_err(|e| format!("{}: {e}", file.display()))?;
    mark(&topic_file, true);
    q.branch.save(&format!("dig queued: {topic}"));
    Ok(())
}

pub fn main(tools: &Path, args: &[String]) -> i32 {
    let [topic, brief] = args else {
        eprintln!("usage: prw-dev run dig-add <topic> \"<brief>\"");
        return 2;
    };
    match add(tools, topic, brief) {
        Ok(()) => {
            println!("queued the dig of {topic}");
            0
        }
        Err(why) => {
            eprintln!("{why}");
            1
        }
    }
}
