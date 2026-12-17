use crate::cmds::files;
use crate::ship::lane::Lane;
use crate::ship::process::Process;
use crate::ship::world::Real as Ship;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread::JoinHandle;
use std::time::Duration;

const AGAIN: u64 = 120;

#[derive(Clone)]
pub struct How {
    pub program: PathBuf,
    pub words: Vec<String>,
    pub again: u64,
    pub lane: String,
}

impl How {
    pub fn own(ship: &Ship) -> How {
        let part = ship.own_part(&[]);
        How {
            program: part.get_program().into(),
            words: part
                .get_args()
                .map(|word| word.to_string_lossy().to_string())
                .collect(),
            again: AGAIN,
            lane: Lane::state_of(&ship.lane.env).to_string(),
        }
    }

    fn first_error(text: &str) -> String {
        let named = |line: &&str| {
            line.starts_with("usage")
                || line
                    .split_once("Error")
                    .is_some_and(|(before, _)| before.chars().all(|c| c.is_ascii_alphabetic()))
        };
        let line = text
            .lines()
            .find(named)
            .or_else(|| text.lines().find(|line| !line.trim().is_empty()))
            .unwrap_or("");
        line.chars().take(200).collect()
    }

    pub fn ship_beside(&self, say: &dyn Fn(&str), sha: &str, title: &str, past: bool) -> String {
        let dir = Process::temp_dir("ship");
        let (end, errs) = (dir.join("answer"), dir.join("err"));
        let mut said = String::new();
        let answer = loop {
            let mut part = Command::new(&self.program);
            part.args(&self.words)
                .args(["ship", sha])
                .arg(&end)
                .arg(title)
                .env("LANE", &self.lane)
                .stdin(Stdio::inherit());
            if let Ok(err) = fs::File::create(&errs) {
                part.stderr(err);
            }
            if past {
                part.env("LIFTED", "1");
            }
            let ran = part.status();
            let code = ran.as_ref().ok().map(|status| status.code().unwrap_or(1));
            let answer = fs::read_to_string(&end)
                .unwrap_or_default()
                .lines()
                .next()
                .unwrap_or("")
                .to_string();
            if matches!(code, Some(0 | 2)) || !answer.is_empty() {
                break answer;
            }
            let trouble = match code {
                None | Some(127) => {
                    format!("ship: no program at {} any more", self.program.display())
                }
                Some(code) => format!(
                    "ship failed ({code}): {}",
                    Self::first_error(&fs::read_to_string(&errs).unwrap_or_default())
                ),
            };
            if trouble != said {
                say(&format!("  {trouble}"));
            }
            if matches!(code, None | Some(127)) {
                break String::new();
            }
            said = trouble;
            std::thread::sleep(Duration::from_secs(self.again));
        };
        let _ = fs::remove_dir_all(&dir);
        answer
    }

    pub fn start(&self, ship: &Ship, sha: &str, title: &str, past: bool) -> JoinHandle<String> {
        let (tools, tag, loud) = (ship.q.tools.clone(), ship.lane.tag.clone(), ship.loud);
        let (how, sha, title) = (self.clone(), sha.to_string(), title.to_string());
        std::thread::spawn(move || {
            let say = |line: &str| {
                files::say(&tools, &format!("{tag}{line}"));
                if loud {
                    println!("{} {tag}{line}", crate::queue::Queue::now());
                }
            };
            how.ship_beside(&say, &sha, &title, past)
        })
    }
}
