use super::claudes::Claudes;
use super::cloudcompare::Compare;
use super::laststep;
use super::log::PastLog;
use super::models::{self, ModelRow};
use super::procs::{self, Proc};
use super::transcripts;
use super::when::When;
use super::Kept;
use crate::cmds::devhome::DevHome;
use crate::control::worker::LaneWorker;
use crate::Error;
use jiff::tz::TimeZone;
use jiff::Timestamp;
use num_traits::ToPrimitive;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

pub struct Dirs {
    pub tools: PathBuf,
    pub claude: PathBuf,
    pub home: PathBuf,
    pub clone: PathBuf,
    pub work: PathBuf,
}

pub fn work_of(tools: &Path) -> PathBuf {
    let clone = tools.parent().unwrap_or(tools);
    std::env::var_os("PR_WATCH_WORK").map_or_else(
        || clone.parent().unwrap_or(clone).join("pr-watch-work"),
        PathBuf::from,
    )
}

impl Dirs {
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

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub enum On {
    Claude,
    Antigravity,
    Cloud,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct RunsOn {
    pub on: On,
    pub model: String,
    pub effort: String,
    pub out_till: Option<i64>,
    #[serde(default)]
    pub review: Option<(String, String)>,
    #[serde(default)]
    pub link: Option<String>,
    #[serde(default)]
    pub step: Option<String>,
    #[serde(default)]
    pub skip_why: Option<String>,
}

impl RunsOn {
    pub fn words(&self, now: Timestamp, zone: &TimeZone) -> String {
        let source = match self.on {
            On::Antigravity => self
                .step
                .as_deref()
                .and_then(super::sources::Step::parse)
                .map_or("Antigravity", |s| s.short_name()),
            On::Cloud => "Cloud",
            On::Claude => match self.step.as_deref() {
                Some("subscription") => "Claude subscription",
                Some("api") => "Claude API credit",
                _ => "Claude",
            },
        };
        let model = if self.model.is_empty() {
            "default model"
        } else {
            self.model.as_str()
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
        format!("{source} · {model}{effort}{review}{out}")
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub enum Cost {
    Units(f64),
    Tokens(u64),
    NoReply,
    Estimate(Option<f64>),
}

impl Cost {
    pub fn words(&self) -> String {
        match self {
            Cost::Units(u) => format!("{u:.2} M units so far"),
            Cost::Tokens(t) if *t < 1000 => format!("{t} tokens so far"),
            Cost::Tokens(t) => format!(
                "{:.1}k tokens so far",
                t.to_f64().unwrap_or_default() / 1000.0
            ),
            Cost::NoReply => "no reply yet".to_string(),
            Cost::Estimate(u) => Compare::about(*u),
        }
    }
}

pub const SWEEP_LANE: &str = "sweep";

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct RunnerSession {
    pub label: String,
    pub pid: String,
    pub minutes: u64,
    pub lane: String,
    pub cost: Result<Cost, String>,
    pub runs_on: Result<RunsOn, String>,
    #[serde(default)]
    pub step: String,
    #[serde(default)]
    pub step_words: String,
    #[serde(default)]
    pub step_at: Option<i64>,
    #[serde(default)]
    pub live: PathBuf,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
#[serde(default)]
pub struct Own {
    pub name: String,
    pub folder: String,
    pub state: String,
    pub pid: String,
    pub sid: String,
    pub minutes: i64,
    #[serde(rename = "byHand")]
    pub by_hand: bool,
}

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
    pub ps: Option<String>,
}

impl Sessions {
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
    if let Some(link) = s.runs_on.as_ref().ok().and_then(|on| on.link.as_ref()) {
        hover = format!("{hover}\n{link}");
    }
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

pub fn read(
    kept: &mut Kept,
    dirs: &Dirs,
    table: &Result<Vec<Proc>, Error>,
    models: &[ModelRow],
    now: Timestamp,
) -> Sessions {
    read_in(
        kept,
        dirs,
        table,
        &procs::panes().unwrap_or_default(),
        models,
        now,
    )
}

pub fn read_in(
    kept: &mut Kept,
    dirs: &Dirs,
    table: &Result<Vec<Proc>, Error>,
    panes: &[(String, String)],
    models: &[ModelRow],
    now: Timestamp,
) -> Sessions {
    read_with_cwds(kept, dirs, table, panes, models, now, &procs::cwds)
}

pub fn read_with_cwds(
    kept: &mut Kept,
    dirs: &Dirs,
    table: &Result<Vec<Proc>, Error>,
    panes: &[(String, String)],
    models: &[ModelRow],
    now: Timestamp,
    cwds: &dyn Fn(&[&str]) -> BTreeMap<String, String>,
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
    let mut runner = runner_sessions(kept, dirs, table, panes, models);
    runner.extend(handover_sessions(kept, dirs, table, panes));
    runner.extend(cloud_sessions(
        dirs,
        models,
        now,
        &PastLog::of_state(&DevHome::of(&dirs.tools).join("state")),
    ));
    let runner_pids: HashSet<&str> = table
        .iter()
        .filter(|p| is_session(&p.command))
        .map(|p| p.pid.as_str())
        .chain(runner.iter().map(|s| s.pid.as_str()))
        .collect();
    let mut made = Claudes { dirs, table, now }.read(kept, &runner_pids, cwds);
    made.runner = runner;
    kept.places.save();
    made
}

fn is_session(command: &str) -> bool {
    prw_core::cli::Cli::ALL
        .iter()
        .any(|cli| command.starts_with(&format!("{} -p ", cli.word())))
}

fn runner_sessions(
    kept: &mut Kept,
    dirs: &Dirs,
    table: &[Proc],
    panes: &[(String, String)],
    models: &[ModelRow],
) -> Vec<RunnerSession> {
    let labels = procs::labels(table);
    let answers = answers(&DevHome::of(&dirs.tools).join("sessions"));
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
        ("dig", crate::loops::digs::DIG),
    ];
    for (tmux, _) in panes {
        if let Some(b) = LaneWorker::of_tmux(tmux).filter(|b| b.n >= 2) {
            let key = b.key();
            if !lanes.iter().any(|(k, _)| *k == key) {
                lanes.push((key, LaneWorker::kept(tmux.clone())));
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
            let cost = if p
                .command
                .starts_with(&format!("{} ", prw_core::cli::Cli::Agy.word()))
            {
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

fn is_handover_cmd(command: &str) -> bool {
    command.starts_with(&format!("{} -i ", prw_core::cli::Cli::Agy.word()))
        || command.starts_with(&format!("{} ", prw_core::cli::Cli::Claude.word()))
        || prw_core::cli::Cli::ALL
            .iter()
            .any(|cli| command == cli.word())
}

fn handover_sessions(
    kept: &mut Kept,
    dirs: &Dirs,
    table: &[Proc],
    panes: &[(String, String)],
) -> Vec<RunnerSession> {
    let trees = procs::trees_in(table, panes, &[crate::watchdog::handover::HANDOVER_SESSION]);
    let Some(tree) = trees.first() else {
        return vec![];
    };
    table
        .iter()
        .filter(|p| tree.contains(&p.pid) && is_handover_cmd(&p.command))
        .map(|p| {
            let is_agy = p.command.starts_with(prw_core::cli::Cli::Agy.word());
            let on = if is_agy { On::Antigravity } else { On::Claude };
            let cost = if is_agy {
                Ok(Cost::NoReply)
            } else {
                transcripts::cost_so_far(&dirs.claude, &p.pid, &mut kept.places)
                    .map(|c| c.map_or(Cost::NoReply, Cost::Units))
                    .map_err(|why| why.to_string())
            };
            RunnerSession {
                label: String::new(),
                pid: p.pid.clone(),
                minutes: p.secs / 60,
                lane: "handover".into(),
                cost,
                runs_on: Ok(RunsOn {
                    on,
                    model: String::new(),
                    effort: String::new(),
                    out_till: None,
                    review: None,
                    link: None,
                    step: None,
                    skip_why: None,
                }),
                step: String::new(),
                step_words: String::new(),
                step_at: None,
                live: PathBuf::new(),
            }
        })
        .collect()
}

fn cloud_sessions(
    dirs: &Dirs,
    models: &[ModelRow],
    now: Timestamp,
    log: &[String],
) -> Vec<RunnerSession> {
    let folder = DevHome::of(&dirs.tools).join("sessions");
    let mut names: Vec<String> = fs::read_dir(&folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|n| n.ends_with(".txt.cloud") && !n.starts_with('.'))
        .collect();
    names.sort();
    names
        .iter()
        .filter_map(|name| {
            let answer = folder.join(name.trim_end_matches(".cloud"));
            let cloud = said(&answer, ".cloud");
            let mut cloud_lines = cloud.lines();
            let started: i64 = cloud_lines.next()?.trim().parse().ok()?;
            let worker = cloud_lines.next().map_or("", str::trim);
            let label = name.trim_end_matches(".txt.cloud").rsplit('-').next()?;
            let how = said(&answer, ".how");
            let lane = if worker.is_empty() {
                how.lines().nth(1).unwrap_or("")
            } else {
                worker
            };
            let live = beside(&answer, ".live");
            let ran = how
                .lines()
                .next()
                .and_then(|l| l.split_once(" · "))
                .map_or("", |(_, r)| r);
            Some(RunnerSession {
                label: label.into(),
                pid: "cloud".into(),
                minutes: u64::try_from((now.as_second() - started) / 60).unwrap_or(0),
                lane: if lane == "runner" {
                    String::new()
                } else {
                    lane.into()
                },
                cost: Ok(Cost::Estimate(Compare::estimate(log, ran))),
                runs_on: runs_on(&answer, models).map_err(|why| why.to_string()),
                step: String::new(),
                step_words: String::new(),
                step_at: None,
                live,
            })
        })
        .collect()
}

fn answers(folder: &Path) -> HashMap<String, PathBuf> {
    let mut names: Vec<String> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.file_name().into_string().ok())
        .collect();
    names.retain(|n| Path::new(n).extension().is_some_and(|e| e == "pid") && !n.starts_with('.'));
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

fn beside(answer: &Path, ext: &str) -> PathBuf {
    PathBuf::from(format!("{}{ext}", answer.display()))
}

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

fn said(answer: &Path, ext: &str) -> String {
    fs::read_to_string(beside(answer, ext))
        .unwrap_or_default()
        .trim()
        .to_string()
}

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
        Some("cloud") => On::Cloud,
        _ => {
            return Err(unknown(format!(
                "{} names no source I know",
                file.display()
            )))
        }
    };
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
    if model.is_empty() && on != On::Cloud {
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
        link: json["link"].as_str().map(String::from),
        step: json["step"]
            .as_str()
            .filter(|s| *s == "antigravity" || super::sources::Step::parse(s).is_some())
            .map(String::from),
        skip_why: json["skip_why"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(String::from),
    })
}

fn version_words(alias: &str, models: &[ModelRow]) -> String {
    models
        .iter()
        .find(|m| m.alias == alias)
        .map_or_else(|| models::name(alias), |row| row.version.clone())
}

fn review_on(review: &Value, models: &[ModelRow]) -> Option<(String, String)> {
    let model = version_words(review["model"].as_str()?.trim(), models);
    (!model.is_empty()).then(|| {
        (
            model,
            review["effort"].as_str().unwrap_or("").trim().to_string(),
        )
    })
}

#[cfg(test)]
#[path = "tests/sessions.rs"]
mod tests;
