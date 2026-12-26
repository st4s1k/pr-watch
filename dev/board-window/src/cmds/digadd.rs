use super::devhome::DevHome;
use crate::error::Error;
use crate::loops::digs::Dig;
use crate::queue::Queue;
use jiff::Zoned;
use std::fs;
use std::path::Path;

pub struct DigAdd;

impl DigAdd {
    pub const MARK: &str = "Dig: queued";

    pub fn mark(topic_file: &Path, on: bool) {
        let Ok(text) = fs::read_to_string(topic_file) else {
            return;
        };
        let mut out = String::new();
        let mut put = !on;
        for line in text
            .split_inclusive('\n')
            .filter(|l| l.trim_end() != Self::MARK)
        {
            out.push_str(line);
            if !put && line.contains("State:") {
                if !line.ends_with('\n') {
                    out.push('\n');
                }
                out.push_str(Self::MARK);
                out.push('\n');
                put = true;
            }
        }
        if out != text {
            let _ = fs::write(topic_file, out);
        }
    }

    pub(crate) fn add(tools: &Path, topic: &str, brief: &str) -> Result<(), Error> {
        if !crate::topics::valid_slug(topic) {
            return Err(Error::Failed(format!("invalid topic slug: {topic}")));
        }
        let topic_file = DevHome::of(tools).join(format!("topics/{topic}.md"));
        if !topic_file.is_file() {
            return Err(Error::Failed(format!(
                "no topic file: {}",
                topic_file.display()
            )));
        }
        let q = Queue::at(tools);
        if !q.branch.ensure() {
            return Err(Error::Failed(
                "the queue's folder is not there (see queue.log)".into(),
            ));
        }
        let file = Dig::file(&q.pairs.root, topic);
        if file.exists() {
            return Err(Error::Failed(format!(
                "a dig of {topic} is there already: {}",
                file.display()
            )));
        }
        let dig = Dig {
            topic: topic.to_string(),
            brief: brief.to_string(),
            queued: Zoned::now().strftime("%Y-%m-%d %H:%M").to_string(),
            tries: 0,
            state: Dig::QUEUED.to_string(),
        };
        dig.write(&q.pairs.root).map_err(|source| Error::IoAt {
            at: file.display().to_string(),
            source,
        })?;
        Self::mark(&topic_file, true);
        q.save_locked(&format!("dig queued: {topic}"));
        Ok(())
    }

    pub fn main(tools: &Path, args: &[String]) -> i32 {
        let [topic, brief] = args else {
            eprintln!("usage: prw-dev run dig-add <topic> \"<brief>\"");
            return 2;
        };
        match Self::add(tools, topic, brief) {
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
}
