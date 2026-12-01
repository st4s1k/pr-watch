use super::pass::Pass;
use crate::cmds::devhome::DevHome;
use crate::cmds::digadd::DigAdd;
use crate::queue::Queue;
use crate::session::cmd::SessionCmd;
use crate::session::{End, Opts, Settings};
use crate::topics::{self, state_word};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const MOST_TRIES: u32 = 2;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dig {
    pub topic: String,
    pub brief: String,
    pub queued: String,
    pub tries: u32,
    pub state: String,
}

impl Dig {
    pub const QUEUED: &str = "queued";
    pub const RUNNING: &str = "running";
    pub const PARKED: &str = "parked";

    pub fn file(queue: &Path, topic: &str) -> PathBuf {
        queue.join(format!("digs/{topic}.json"))
    }

    pub fn write(&self, queue: &Path) -> io::Result<()> {
        let file = Self::file(queue, &self.topic);
        fs::create_dir_all(queue.join("digs"))?;
        let text = serde_json::to_string_pretty(self)?;
        fs::write(file, text + "\n")
    }
}

pub trait DigWorld {
    fn digs(&mut self) -> Vec<Dig>;
    fn topic_state(&mut self, topic: &str) -> Option<String>;
    fn has_dig(&mut self, topic: &str) -> bool;
    fn run(&mut self, d: &Dig) -> End;
    fn put(&mut self, d: &Dig);
    fn drop_dig(&mut self, topic: &str, why: &str);
    fn unmark(&mut self, topic: &str);
    fn say(&mut self, line: &str);
}

pub fn pick(digs: &[Dig], states: &dyn Fn(&str) -> String) -> Option<usize> {
    digs.iter()
        .enumerate()
        .filter(|(_, d)| d.state != Dig::PARKED)
        .min_by_key(|(_, d)| {
            let open = state_word(&states(&d.topic)) == "open";
            (!open, d.queued.clone(), d.topic.clone())
        })
        .map(|(at, _)| at)
}

fn end_dig(w: &mut dyn DigWorld, topic: &str, why: &str) {
    w.say(why);
    w.unmark(topic);
    w.drop_dig(topic, why);
}

fn live(w: &mut dyn DigWorld) -> Vec<(Dig, String)> {
    let mut left = Vec::new();
    for d in w.digs() {
        let state = w.topic_state(&d.topic);
        let over = match state.as_deref().map(state_word) {
            None => Some("gone"),
            Some(word @ ("settled" | "closed")) => Some(word),
            Some(_) => None,
        };
        match over {
            Some(word) => end_dig(
                w,
                &d.topic,
                &format!("dig dropped: topic {} {word}", d.topic),
            ),
            None => left.push((d, state.unwrap_or_default())),
        }
    }
    left
}

pub fn step(w: &mut dyn DigWorld) -> bool {
    let (digs, states): (Vec<Dig>, Vec<String>) = live(w).into_iter().unzip();
    let state_of = |topic: &str| {
        let at = digs.iter().position(|d| d.topic == topic);
        at.map(|at| states[at].clone()).unwrap_or_default()
    };
    let Some(at) = pick(&digs, &state_of) else {
        return false;
    };
    let mut d = digs[at].clone();
    d.state = Dig::RUNNING.into();
    w.put(&d);
    w.say(&format!("dig start: {}", d.topic));
    let end = w.run(&d);
    if w.has_dig(&d.topic) {
        end_dig(w, &d.topic, &format!("dig done: {}", d.topic));
        return true;
    }
    let cut_off = end.cut_off() || end.result == End::WAITS;
    if cut_off || end.stopped {
        d.state = Dig::QUEUED.into();
        w.put(&d);
        w.say(&format!("dig cut off: {}, again later", d.topic));
        return end.stopped;
    }
    d.tries += 1;
    let parked = d.tries >= MOST_TRIES;
    d.state = if parked { Dig::PARKED } else { Dig::QUEUED }.into();
    w.put(&d);
    if parked {
        w.say(&format!(
            "dig parked: {} (no \"## Dig\" after {MOST_TRIES} tries)",
            d.topic
        ));
    }
    true
}

pub struct Real {
    tools: PathBuf,
    q: Queue,
}

impl Real {
    pub fn at(tools: &Path) -> Real {
        Real {
            tools: tools.to_path_buf(),
            q: Queue::at(tools),
        }
    }

    fn topic_file(&self, topic: &str) -> PathBuf {
        DevHome::of(&self.tools).join(format!("topics/{topic}.md"))
    }

    fn prompt(&self, d: &Dig) -> String {
        let agent = fs::read_to_string(self.tools.join("agents/dig.md")).unwrap_or_default();
        let body = agent
            .strip_prefix("---\n")
            .and_then(|rest| rest.split_once("\n---\n"))
            .map_or(agent.as_str(), |(_, body)| body);
        format!(
            "{}\n\nTopic file: {}. What to find: {}",
            body.trim(),
            self.topic_file(&d.topic).display(),
            d.brief
        )
    }
}

impl DigWorld for Real {
    fn digs(&mut self) -> Vec<Dig> {
        let mut files: Vec<PathBuf> = fs::read_dir(self.q.pairs.root.join("digs"))
            .map(|d| d.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        files.retain(|p| p.extension().is_some_and(|e| e == "json"));
        files.sort();
        files
            .iter()
            .filter_map(|p| serde_json::from_str(&fs::read_to_string(p).ok()?).ok())
            .collect()
    }

    fn topic_state(&mut self, topic: &str) -> Option<String> {
        if !self.topic_file(topic).is_file() {
            return None;
        }
        topics::read(&self.tools, topic).map(|t| t.state)
    }

    fn has_dig(&mut self, topic: &str) -> bool {
        fs::read_to_string(self.topic_file(topic))
            .is_ok_and(|text| text.lines().any(|l| l.trim_end() == "## Dig"))
    }

    fn run(&mut self, d: &Dig) -> End {
        let settings = Settings {
            model: "sonnet".into(),
            effort: "high".into(),
            flows: String::new(),
        };
        SessionCmd::start(
            &self.tools,
            &self.q.branch.repo,
            &self.prompt(d),
            "dig",
            Opts {
                settings: Some(settings),
                ..Opts::default()
            },
        )
    }

    fn put(&mut self, d: &Dig) {
        if d.write(&self.q.pairs.root).is_ok() {
            self.q.branch.save(&format!("dig {}: {}", d.state, d.topic));
        }
    }

    fn drop_dig(&mut self, topic: &str, why: &str) {
        if fs::remove_file(Dig::file(&self.q.pairs.root, topic)).is_ok() {
            self.q.branch.save(why);
        }
    }

    fn unmark(&mut self, topic: &str) {
        DigAdd::mark(&self.topic_file(topic), false);
    }

    fn say(&mut self, line: &str) {
        Pass::at(&self.tools).say(line);
    }
}
