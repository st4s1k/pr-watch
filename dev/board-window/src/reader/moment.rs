// The moment a read is made at (the item "/progress is a Rust command", part 14): the clock, the process table, the tmux
// panes and the places of the files a check of a state may name (--log, --gate, --tests-job). Every read of the overlay takes
// them from here, so a test reads a made-up world at a made-up time. The real ones come from `Moment::now`; three variables
// stand in for them, for a test of the binary: PRW_NOW (a local time, "2026-10-31T16:08"), PRW_PS (a file of ps lines, as
// `ps -ax -o pid=,ppid=,etime=,command=` prints them) and PRW_PANES (a file of "session pid" lines, as tmux's panes). Where
// a suite of the tests job works (lsof) is still asked of this Mac.
use crate::error::IoAt;
use crate::Error;
use super::procs::{self, Proc};
use jiff::tz::TimeZone;
use jiff::Zoned;
use std::path::{Path, PathBuf};

pub struct Moment {
    /// This Mac's time now
    pub zoned: Zoned,
    /// Every process now, or why ps could not say (an empty table would read as "nothing runs")
    pub table: Result<Vec<Proc>, Error>,
    /// Every tmux pane now: (its session's name, the pid of its first process)
    pub panes: Vec<(String, String)>,
    /// Where the model rows' cache (.claude.json) is
    pub home: PathBuf,
    /// Where Claude Code's session records and logs are
    pub claude: PathBuf,
    /// queue.log, gate.json and tests-job.json: state/'s, unless a check of a state names others
    pub log: PathBuf,
    pub gate: PathBuf,
    pub tests_job: PathBuf,
    /// The newest release tag, when the read wants it (/progress says the one the tests job has not tested yet; the window
    /// does not, and a read asks git for nothing it does not draw)
    pub latest: Option<String>,
}

/// A local time as the tests and the runners write it ("2026-10-31T16:08", with seconds or a space), in this Mac's zone
pub fn local(text: &str) -> Option<Zoned> {
    let text = text.trim().replace(' ', "T");
    let text = if text.len() == 16 { format!("{text}:00") } else { text };
    text.parse::<jiff::civil::DateTime>().ok()?.to_zoned(TimeZone::system()).ok()
}

/// The panes a file lists, one "session pid" a line
fn panes_of(text: &str) -> Vec<(String, String)> {
    text.lines().filter_map(|l| l.split_once(' ')).map(|(session, pid)| (session.to_string(), pid.trim().to_string())).collect()
}

/// A saved file's text with its tokens filled, for the files of a made-up world that name a folder or a time: `{clone}` is
/// the clone's folder, `{ago:316}` the time 316 minutes before `now` (seconds since 1970) in milliseconds and `{agos:240}` the
/// same in seconds
pub fn fill(text: &str, clone: &Path, now: i64) -> String {
    let mut out = text.replace("{clone}", &clone.to_string_lossy());
    for (token, unit) in [("{ago:", 1000), ("{agos:", 1)] {
        while let Some(at) = out.find(token) {
            let Some(len) = out[at..].find('}') else { break };
            let end = at + len;
            let minutes: i64 = out[at + token.len()..end].parse().unwrap_or(0);
            out.replace_range(at..=end, &((now - minutes * 60) * unit).to_string());
        }
    }
    out
}

impl Moment {
    /// This moment, for the tools folder `tools`: the real clock, ps and tmux, or the files PRW_NOW, PRW_PS and PRW_PANES name
    pub fn now(tools: &Path) -> Moment {
        let env = |name| std::env::var_os(name).map(PathBuf::from);
        let user = env("HOME").unwrap_or_default();
        let config = env("CLAUDE_CONFIG_DIR");
        let state = tools.join("state");
        let table = match env("PRW_PS") {
            Some(file) => std::fs::read_to_string(&file).at(format!("PRW_PS {}", file.display())).map(|t| procs::ps_lines(&t)),
            None => procs::ps(),
        };
        let panes = match env("PRW_PANES") {
            Some(file) => panes_of(&std::fs::read_to_string(file).unwrap_or_default()),
            None => procs::panes(),
        };
        Moment {
            zoned: std::env::var("PRW_NOW").ok().and_then(|t| local(&t)).unwrap_or_else(Zoned::now),
            table,
            panes,
            home: config.clone().unwrap_or_else(|| user.clone()),
            claude: config.unwrap_or_else(|| user.join(".claude")),
            log: state.join("queue.log"),
            gate: state.join("gate.json"),
            tests_job: state.join("tests-job.json"),
            latest: None,
        }
    }

    /// A made-up moment for a test of the window, without a variable (tests run side by side): the clock, the processes and the
    /// panes from `case`'s now.txt, ps.txt and panes.txt, Claude's records under `tools`/home
    pub fn made_up(tools: &Path, case: &Path) -> Moment {
        let state = tools.join("state");
        let said = |name: &str| std::fs::read_to_string(case.join(name)).unwrap_or_default();
        let home = tools.join("home");
        Moment {
            zoned: local(&said("now.txt")).unwrap_or_else(Zoned::now),
            table: Ok(procs::ps_lines(&said("ps.txt"))),
            panes: panes_of(&said("panes.txt")),
            claude: home.join(".claude"),
            home,
            log: state.join("queue.log"),
            gate: state.join("gate.json"),
            tests_job: state.join("tests-job.json"),
            latest: None,
        }
    }
}
