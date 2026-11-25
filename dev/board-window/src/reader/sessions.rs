// The Sessions card as typed values (the read in Rust, part 4): the runners' sessions, each with what it cost so far, where
// it runs and on which model; yours and the other Claude sessions on this Mac, and what Clean up ends (claudes.rs); a
// record that does not parse or a ps that cannot run is a red line, a cost or a source it cannot read is an error drawn
// red and counted in the header, never a 0 or nothing. It was devboard/hooks/reader/sessions.ts.
use super::claudes::Claudes;
use super::laststep;
use super::models::{self, ModelRow};
use super::procs::{self, Proc};
use super::transcripts;
use super::when::When;
use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::control::builder::LaneBuilder;
use crate::Error;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

/// The folders the read looks in: the tools, Claude Code's config folder, the home shown as "~", the clone and the work folders
pub struct Dirs {
    pub tools: PathBuf,
    pub claude: PathBuf,
    pub home: PathBuf,
    pub clone: PathBuf,
    pub work: PathBuf,
}

/// The work folders: PR_WATCH_WORK, else pr-watch-work beside the clone (the tools' parent)
pub fn work_of(tools: &Path) -> PathBuf {
    let clone = tools.parent().unwrap_or(tools);
    std::env::var_os("PR_WATCH_WORK")
        .map(PathBuf::from)
        .unwrap_or_else(|| clone.parent().unwrap_or(clone).join("pr-watch-work"))
}

impl Dirs {
    /// This Mac's: the clone is the tools' parent, the work folders are PR_WATCH_WORK or pr-watch-work beside the clone
    pub fn of(tools: &Path, claude: &Path) -> Dirs {
        let clone = tools.parent().unwrap_or(tools).to_path_buf();
        let work = work_of(tools);
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        Dirs {
            tools: tools.to_path_buf(),
            claude: claude.to_path_buf(),
            home,
            clone,
            work,
        }
    }
}

/// What a session runs on
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum On {
    Claude,
    Antigravity,
}

/// Where a runner's session runs and on which model, as the runner wrote it beside the session's answer (<answer>.source)
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct RunsOn {
    pub on: On,
    /// The model in words: "Sonnet 5.5"
    pub model: String,
    /// "high"; "" when the session runs on Claude Code's own
    pub effort: String,
    /// When Antigravity's refusal wait ends (seconds since 1970), for a Claude session that took over from it
    pub out_till: Option<i64>,
    /// The review after this build: its model in words and its effort; none for a session with no review after it
    #[serde(default)]
    pub review: Option<(String, String)>,
}

impl RunsOn {
    /// "Antigravity · Sonnet 5.5 high"; a build with a review after it adds " · review Opus 5.5 high" (before the Antigravity
    /// note); a Claude session while Antigravity is out adds " (Antigravity out till 04:41)", or the date and time when that is
    /// not today ("Fri 6 Nov 18:41"), as the Settings foot says a wait's end
    pub fn words(&self, now: Timestamp, zone: &TimeZone) -> String {
        let source = if self.on == On::Antigravity {
            "Antigravity"
        } else {
            "Claude"
        };
        let effort = if self.effort.is_empty() {
            String::new()
        } else {
            format!(" {}", self.effort)
        };
        let review = self
            .review
            .as_ref()
            .map_or(String::new(), |(model, effort)| {
                format!(" · review {model} {effort}")
            });
        let out = self
            .out_till
            .filter(|_| self.on == On::Claude)
            .and_then(|t| When::back(t, now, zone, ""));
        let out = out.map_or(String::new(), |till| {
            format!(" (Antigravity out till {till})")
        });
        format!("{source} · {}{effort}{review}{out}", self.model)
    }
}

/// What a session cost so far: Claude's in M units, Antigravity's in tokens
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum Cost {
    Units(f64),
    Tokens(u64),
    /// A Claude session with no record or log line yet: not a miss, it has said nothing so far
    NoReply,
}

impl Cost {
    /// "0.59 M units so far", "28.6k tokens so far"
    pub fn words(&self) -> String {
        match self {
            Cost::Units(u) => format!("{u:.2} M units so far"),
            Cost::Tokens(t) if *t < 1000 => format!("{t} tokens so far"),
            Cost::Tokens(t) => format!("{:.1}k tokens so far", *t as f64 / 1000.0),
            Cost::NoReply => "no reply yet".to_string(),
        }
    }
}

/// The lane of the groom sweep's session
pub const SWEEP_LANE: &str = "sweep";

/// One runner session: a `claude -p` or `agy -p` process whose parent has a label (build, plan, fix, rebase, triage ...)
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct RunnerSession {
    pub label: String,
    pub pid: String,
    pub minutes: u64,
    /// bugs, testfix, tools or refactor by the runner's tmux tree, errors for triage, "" for the feature runner's, sweep for the groom sweep
    pub lane: String,
    pub cost: Result<Cost, String>,
    pub runs_on: Result<RunsOn, String>,
    /// "HH:MM" of its newest step in <answer>.live ("" when it has none): a sign of life for a quiet lane
    #[serde(default)]
    pub step: String,
    /// That step's words ("read items.rs", "" when it has none) and when <answer>.live last changed, seconds since 1970
    #[serde(default)]
    pub step_words: String,
    #[serde(default)]
    pub step_at: Option<i64>,
    /// Its <answer>.live file: the steps of an Antigravity session, which has no transcript
    #[serde(default)]
    pub live: PathBuf,
}

/// A Claude session of the maintainer's, on this Mac
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Own {
    pub name: String,
    pub folder: String,
    pub state: String,
    pub pid: String,
    pub sid: String,
    pub minutes: i64,
    /// Whether you named it (/rename, --name): Clean up never ends it
    #[serde(rename = "byHand")]
    pub by_hand: bool,
}

/// The card: the runners', yours (in pr-watch's folders), the others on this Mac, what Clean up ends, and what could not be read
#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Sessions {
    pub runner: Vec<RunnerSession>,
    #[serde(rename = "other")]
    pub yours: Vec<Own>,
    #[serde(rename = "away")]
    pub others: Vec<Own>,
    pub cleanup: Vec<Own>,
    pub bad: Vec<String>,
    /// Why ps could not be read: a Session then says it, never "no session runs"
    pub ps: Option<String>,
}

impl Sessions {
    /// The lines for the header's "N not read": a record or ps that failed, and each runner's cost or source it could not read
    pub fn unread(&self) -> Vec<String> {
        let each = self.runner.iter().flat_map(|s| {
            let who = crate::runners::session_name(&s.lane, &s.label);
            let whys = [s.cost.as_ref().err(), s.runs_on.as_ref().err()];
            whys.into_iter()
                .flatten()
                .map(move |why| format!("Sessions: {who}: {why}"))
        });
        self.bad.iter().cloned().chain(each).collect()
    }
}

/// A runner session's row in words: its state, the tail after it (where it runs, on which model, what it cost), the hover
/// (its pid, then why anything is unknown) and whether any of it is unknown, to draw red
pub fn runner_words(
    s: &RunnerSession,
    now: Timestamp,
    zone: &TimeZone,
) -> (String, String, String, bool) {
    let runs = s
        .runs_on
        .as_ref()
        .map_or("source unknown".to_string(), |r| r.words(now, zone));
    let paid = s
        .cost
        .as_ref()
        .map_or("cost unknown".to_string(), Cost::words);
    let mut hover = format!("pid {}", s.pid);
    for why in [s.runs_on.as_ref().err(), s.cost.as_ref().err()]
        .into_iter()
        .flatten()
    {
        hover = format!("{hover}\n{why}");
    }
    (
        format!("busy {} min", s.minutes),
        format!("{runs} · {paid}"),
        hover,
        s.runs_on.is_err() || s.cost.is_err(),
    )
}

/// The sessions as of `now`; `table` is the process table or why there is none, `models` the model rows of Settings
pub fn read(
    kept: &mut Kept,
    dirs: &Dirs,
    table: &Result<Vec<Proc>, Error>,
    models: &[ModelRow],
    now: Timestamp,
) -> Sessions {
    read_in(kept, dirs, table, &procs::panes(), models, now)
}

/// The same with the tmux panes given (`procs::panes()`'s), so a read names its own
pub fn read_in(
    kept: &mut Kept,
    dirs: &Dirs,
    table: &Result<Vec<Proc>, Error>,
    panes: &[(String, String)],
    models: &[ModelRow],
    now: Timestamp,
) -> Sessions {
    let table = match table {
        Ok(t) => t,
        Err(why) => {
            return Sessions {
                bad: vec![format!("Sessions: {why}")],
                ps: Some(why.to_string()),
                ..Sessions::default()
            }
        }
    };
    kept.places.at(&DevHome::of(&dirs.tools)
        .join("state")
        .join(".progress-board-costs.json"));
    let runner = runner_sessions(kept, dirs, table, panes, models);
    let runner_pids: HashSet<&str> = table
        .iter()
        .filter(|p| is_session(&p.command))
        .map(|p| p.pid.as_str())
        .collect(); // an ended one too: never yours
    let mut made = Claudes { dirs, table, now }.read(kept, &runner_pids);
    made.runner = runner;
    kept.places.save();
    made
}

/// A process is a runner session: `claude -p` or `agy -p`
fn is_session(command: &str) -> bool {
    command.starts_with("claude -p ") || command.starts_with("agy -p ")
}

/// The runners' sessions in the process table
fn runner_sessions(
    kept: &mut Kept,
    dirs: &Dirs,
    table: &[Proc],
    panes: &[(String, String)],
    models: &[ModelRow],
) -> Vec<RunnerSession> {
    let labels = procs::labels(table);
    let answers = answers(&DevHome::of(&dirs.tools).join("sessions"));
    // the runner keeps <answer>.pid while a session runs: a process no file names has just ended (or is another clone's)
    let found: Vec<(&Proc, &String, &PathBuf)> = table
        .iter()
        .filter(|p| is_session(&p.command))
        .filter_map(|p| Some((p, labels.get(&p.ppid)?, answers.get(&p.pid)?)))
        .collect();
    if found.is_empty() {
        return vec![];
    }
    let mut lanes = vec![
        ("bugs", "pr-watch-bugs"),
        ("testfix", "pr-watch-testfix"),
        ("tools", "pr-watch-tools-runner"),
        ("refactor", "pr-watch-refactor"),
        (SWEEP_LANE, crate::cmds::groomcheck::SWEEP),
    ];
    for (tmux, _) in panes {
        if let Some(b) = LaneBuilder::of_tmux(tmux).filter(|b| b.n >= 2) {
            let key = b.key();
            if !lanes.iter().any(|(k, _)| *k == key) {
                lanes.push((key, LaneBuilder::kept(tmux.clone())));
            }
        }
    }
    let trees = procs::trees_in(
        table,
        panes,
        &lanes.iter().map(|(_, tmux)| *tmux).collect::<Vec<_>>(),
    );
    found
        .into_iter()
        .map(|(p, label, answer)| {
            let lane = lanes
                .iter()
                .zip(&trees)
                .find(|(_, tree)| tree.contains(&p.pid))
                .map(|((lane, _), _)| *lane);
            let lane = lane.unwrap_or(if label == "triage" { "errors" } else { "" });
            let cost = if p.command.starts_with("agy ") {
                tokens(answer).map_err(|why| why.to_string())
            } else {
                transcripts::cost_so_far(&dirs.claude, &p.pid, &mut kept.places)
                    .map(|c| c.map_or(Cost::NoReply, Cost::Units))
                    .map_err(|why| why.to_string())
            };
            let live = beside(answer, ".live");
            let (step, step_words, step_at) = laststep::read(kept, &live);
            RunnerSession {
                label: label.clone(),
                pid: p.pid.clone(),
                minutes: p.secs / 60,
                lane: lane.into(),
                cost,
                runs_on: runs_on(answer, models).map_err(|why| why.to_string()),
                step,
                step_words,
                step_at,
                live,
            }
        })
        .collect()
}

/// The answer file of each running runner session by its pid: the runner keeps the pid in <answer>.pid while it runs;
/// when a pid was used twice (a crashed run's file is left), the newer answer's wins
fn answers(folder: &Path) -> HashMap<String, PathBuf> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    names.retain(|n| n.ends_with(".pid") && !n.starts_with('.'));
    names.sort();
    let mut by = HashMap::new();
    for name in names {
        let pid = fs::read_to_string(folder.join(&name))
            .unwrap_or_default()
            .trim()
            .to_string();
        if !pid.is_empty() {
            by.insert(pid, folder.join(&name[..name.len() - ".pid".len()]));
        }
    }
    by
}

/// A file beside the answer: <answer><ext>
fn beside(answer: &Path, ext: &str) -> PathBuf {
    PathBuf::from(format!("{}{ext}", answer.display()))
}

/// An Antigravity session's tokens so far, from <answer>.tokens that live keeps
fn tokens(answer: &Path) -> Result<Cost, Error> {
    let file = beside(answer, ".tokens");
    let text = fs::read_to_string(&file)
        .map_err(|_| Error::Unread(format!("{} is not there", file.display())))?;
    text.trim().parse().map(Cost::Tokens).map_err(|_| {
        Error::Unread(format!(
            "{} holds \"{}\", not a number",
            file.display(),
            text.trim()
        ))
    })
}

/// What a file beside the answer says, trimmed ("" when it is not there)
fn said(answer: &Path, ext: &str) -> String {
    fs::read_to_string(beside(answer, ext))
        .unwrap_or_default()
        .trim()
        .to_string()
}

/// Where the session runs and on which model: <answer>.source as the runner wrote it, the model in words (what live saw
/// Claude start on, else the alias's version, else the id in words), the effort (the runner's, else what live saw)
fn runs_on(answer: &Path, models: &[ModelRow]) -> Result<RunsOn, Error> {
    let unknown = |why: String| Error::Unread(format!("source unknown: {why}"));
    let file = beside(answer, ".source");
    let text = fs::read_to_string(&file)
        .map_err(|_| unknown(format!("{} is not there", file.display())))?;
    let json: Value = serde_json::from_str(&text)
        .map_err(|e| unknown(format!("{} is not JSON: {e}", file.display())))?;
    let on = match json["source"].as_str() {
        Some("claude") => On::Claude,
        Some("antigravity") => On::Antigravity,
        _ => {
            return Err(unknown(format!(
                "{} names no source I know",
                file.display()
            )))
        }
    };
    // what live saw Claude start on counts for a Claude run only: an Antigravity run goes on in the answer of a Claude one
    let live = if on == On::Claude {
        models::name(&said(answer, ".model"))
    } else {
        String::new()
    };
    let model = json["model"].as_str().unwrap_or("").trim();
    let model = if live.is_empty() {
        version_words(model, models)
    } else {
        models::without_big(&live).to_string()
    };
    if model.is_empty() {
        return Err(unknown(format!("{} names no model", file.display())));
    }
    let effort = json["effort"].as_str().unwrap_or("").trim();
    let effort = if effort.is_empty() && on == On::Claude {
        said(answer, ".effort")
    } else {
        effort.to_string()
    };
    let review = review_on(&json["review"], models);
    Ok(RunsOn {
        on,
        model,
        effort,
        out_till: json["out_till"].as_i64().filter(|t| *t > 0),
        review,
    })
}

/// A model's alias in words: its row's version, else the id in words
fn version_words(alias: &str, models: &[ModelRow]) -> String {
    models
        .iter()
        .find(|m| m.alias == alias)
        .map_or_else(|| models::name(alias), |row| row.version.clone())
}

/// The review after a build, from <answer>.source's "review": its model in words and its effort; none when it is not there or
/// names no model
fn review_on(review: &Value, models: &[ModelRow]) -> Option<(String, String)> {
    let model = version_words(review["model"].as_str()?.trim(), models);
    (!model.is_empty()).then(|| {
        (
            model,
            review["effort"].as_str().unwrap_or("").trim().to_string(),
        )
    })
}
