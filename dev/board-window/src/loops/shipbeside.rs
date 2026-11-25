// The ship beside the next build (it was runner/ts/buildworld.mjs's shipBeside): `prw-dev run ship <sha> <answer file> <title>`
// in a process of its own, on a thread of the loop. The board and the watchdog find a ship by `prw-dev run ship <sha>` in ps
// (reader/procs.rs). Its one-line answer once it gave one (shipped, parked, held, stopping). The part failing before an
// answer: said once, started again in 2 min; a wrong call is not started again; no program any more: "", the runner stops
// and the watchdog's doctor settles the item.
use crate::cmds::files;
use crate::ship::process::Process;
use crate::ship::world::Real as Ship;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::thread::JoinHandle;
use std::time::Duration;

const AGAIN: u64 = 120; // seconds before a ship whose part failed is started again

/// How a ship beside runs: the program, its first words (`run`) and the wait before a failed one is started again. A test
/// names a stand-in
#[derive(Clone)]
pub struct How {
    pub program: PathBuf,
    pub words: Vec<String>,
    pub again: u64,
}

impl How {
    /// This program and its `run`, as every part of its own starts
    pub fn own(ship: &Ship) -> How {
        let part = ship.own_part(&[]);
        How {
            program: part.get_program().into(),
            words: part
                .get_args()
                .map(|word| word.to_string_lossy().to_string())
                .collect(),
            again: AGAIN,
        }
    }

    /// A part's first error line in what it said on stderr, 200 characters at most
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

    /// `sha` shipped, `title` its item's title as its build started (a park finds the item by it); `past`: a VIP item, not held for
    /// Bugs (VIP=1). `say`: a queue.log line. The ship's answer, "" when it gave none and is not started again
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
                .stdin(Stdio::inherit());
            if let Ok(err) = fs::File::create(&errs) {
                part.stderr(err); // a file, not a pipe: the loop may sleep while it runs
            }
            if past {
                part.env("VIP", "1");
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

    /// That ship on a thread of its own: the loop builds the next item meanwhile. Its lines go to queue.log with the lane's tag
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
