use super::pass::Pass;
use crate::cmds::devhome::DevHome;
use crate::cmds::digadd::DigAdd;
use crate::control::SessionHost;
use crate::program::Program;
use crate::queue::Queue;
use crate::session::cmd::SessionCmd;
use crate::session::flags::Flags;
use crate::session::{End, Opts};
use crate::topics::{self, state_word};
use crate::Error;
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

pub const DIG: &str = "pr-watch-dig";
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
        if !topics::valid_slug(&self.topic) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("invalid topic slug: {}", self.topic),
            ));
        }
        let file = Self::file(queue, &self.topic);
        fs::create_dir_all(queue.join("digs"))?;
        let text = serde_json::to_string_pretty(self)?;
        fs::write(file, text + "\n")
    }
}

pub trait DigWorld {
    fn digs(&mut self) -> Vec<Dig>;
    fn topic_state(&mut self, topic: &str) -> Option<String>;
    fn dig_text(&mut self, topic: &str) -> Option<String>;
    fn run(&mut self, d: &Dig) -> End;
    fn put(&mut self, d: &Dig);
    fn drop_dig(&mut self, topic: &str, why: &str);
    fn unmark(&mut self, topic: &str);
    fn promote(&mut self, topic: &str);
    fn say(&mut self, line: &str);
}

fn wrote_dig(before: Option<&str>, after: Option<&str>) -> bool {
    after.is_some() && after != before
}

fn rank(d: &Dig, open: bool) -> (bool, String, String) {
    (!open, d.queued.clone(), d.topic.clone())
}

pub fn pick(digs: &[Dig], states: &dyn Fn(&str) -> String) -> Option<usize> {
    digs.iter()
        .enumerate()
        .filter(|(_, d)| d.state != Dig::PARKED)
        .min_by_key(|(_, d)| rank(d, state_word(&states(&d.topic)) == "open"))
        .map(|(at, _)| at)
}

pub fn in_order(digs: &[Dig], states: &dyn Fn(&str) -> String) -> Vec<Dig> {
    let mut all = digs.to_vec();
    all.sort_by_key(|d| {
        let open = state_word(&states(&d.topic)) == "open";
        (d.state == Dig::PARKED, rank(d, open))
    });
    all
}

fn end_dig(w: &mut dyn DigWorld, topic: &str, why: &str) {
    w.say(why);
    w.unmark(topic);
    w.drop_dig(topic, why);
}

fn live(w: &mut dyn DigWorld) -> Vec<(Dig, String)> {
    let mut left = Vec::new();
    for d in w.digs() {
        match w.topic_state(&d.topic) {
            None => end_dig(w, &d.topic, &format!("dig dropped: topic {} gone", d.topic)),
            Some(state) => left.push((d, state)),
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
    let before = w.dig_text(&d.topic);
    let end = w.run(&d);
    let after = w.dig_text(&d.topic);
    if wrote_dig(before.as_deref(), after.as_deref()) {
        w.promote(&d.topic);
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

    pub fn in_order(&mut self) -> Vec<Dig> {
        let digs = self.digs();
        let states: Vec<(String, String)> = digs
            .iter()
            .map(|d| {
                (
                    d.topic.clone(),
                    self.topic_state(&d.topic).unwrap_or_default(),
                )
            })
            .collect();
        let state_of = |topic: &str| {
            states
                .iter()
                .find(|(t, _)| t == topic)
                .map(|(_, s)| s.clone())
                .unwrap_or_default()
        };
        in_order(&digs, &state_of)
    }

    fn topic_file(&self, topic: &str) -> PathBuf {
        DevHome::of(&self.tools).join(format!("topics/{topic}.md"))
    }

    pub fn file_dig_text(path: &Path) -> Option<String> {
        let text = fs::read_to_string(path).ok()?;
        let mut offset = 0;
        for line in text.split_inclusive('\n') {
            if line.trim_end() == "## Dig" {
                return Some(text[offset..].to_string());
            }
            offset += line.len();
        }
        None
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

    fn dig_text(&mut self, topic: &str) -> Option<String> {
        Self::file_dig_text(&self.topic_file(topic))
    }

    fn run(&mut self, d: &Dig) -> End {
        let topic_file = self.topic_file(&d.topic);
        let before = Self::file_dig_text(&topic_file);
        let mut done = || {
            let after = Self::file_dig_text(&topic_file);
            wrote_dig(before.as_deref(), after.as_deref())
        };
        SessionCmd::start_as(
            &self.tools,
            &self.q.branch.repo,
            &self.prompt(d),
            "dig",
            Opts {
                done: Some(&mut done),
                ..Opts::default()
            },
            flags(),
        )
    }

    fn put(&mut self, d: &Dig) {
        if d.write(&self.q.pairs.root).is_ok() {
            self.q.save_locked(&format!("dig {}: {}", d.state, d.topic));
        }
    }

    fn drop_dig(&mut self, topic: &str, why: &str) {
        if fs::remove_file(Dig::file(&self.q.pairs.root, topic)).is_ok() {
            self.q.save_locked(why);
        }
    }

    fn unmark(&mut self, topic: &str) {
        DigAdd::mark(&self.topic_file(topic), false);
    }

    fn promote(&mut self, topic: &str) {
        let path = self.topic_file(topic);
        if let Err(why) = topics::promote_open(&path, None) {
            self.say(&format!("dig promote failed for {topic}: {why}"));
        }
    }

    fn say(&mut self, line: &str) {
        Pass::at(&self.tools).say(line);
    }
}

pub fn flags() -> Flags {
    Flags {
        pauses: Some(String::new()),
        ..Flags::default()
    }
}

pub fn start_with(
    tools: &Path,
    has: impl Fn(&str) -> bool,
    queued: bool,
    spawn: impl FnOnce(&str, &str) -> Result<(), Error>,
) -> Result<String, Error> {
    if has(DIG) {
        return Ok("a dig already runs".into());
    }
    if !queued {
        return Ok("no dig waits".into());
    }
    spawn(DIG, &format!("{} dig", Program::run_line(tools)))?;
    Ok(format!("dig started: {}", crate::control::attach_hint(DIG)))
}

fn start(tools: &Path) -> Result<String, Error> {
    let m = crate::control::mux(tools)?;
    let queued = Real::at(tools)
        .digs()
        .iter()
        .any(|d| d.state != Dig::PARKED);
    start_with(
        tools,
        |name| m.has(name),
        queued,
        |name, command| {
            m.start(name, command);
            m.has(name)
                .then_some(())
                .ok_or_else(|| Error::Failed("session host did not start the dig".to_string()))
        },
    )
}

pub fn main(tools: &Path, args: &[String]) -> i32 {
    match args.first().map(String::as_str) {
        None => {
            step(&mut Real::at(tools));
            0
        }
        Some("start") => match start(tools) {
            Ok(said) => {
                println!("{said}");
                0
            }
            Err(e) => {
                eprintln!("{e}");
                1
            }
        },
        Some(other) => {
            eprintln!("dig: unknown argument {other}");
            2
        }
    }
}
