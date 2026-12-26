use super::artifact::Artifact;
use super::branchrun::{watched, BranchCalls, BranchCloud, BranchRun, BranchWorld, Start, Watched};
use super::devhome::DevHome;
use super::files::alive;
use super::githubrelease::expected_assets;
use crate::actionsapi::{EndedRun, HOST};
use crate::error::IoAt;
use crate::github::Github;
use crate::githubrun::COPY;
use crate::ship::pictures::DocsPictures;
use crate::ship::symbols::Symbols;
use crate::signals::Signals;
use crate::Error;
use serde_json::json;
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

pub const ARGS: &str = "<version> --out <folder> [--trial]";
pub const HELP: &str = "the files of a release built by GitHub from this checkout's HEAD: HEAD goes to the branch release-build/cut (through the pre-push strings check), release-build.yml is dispatched on it with the version, and the run's files are fetched into <folder>, each checked against its .sha256. The window app's symbol table of that build takes the place of the one in this checkout's target/; without it none is left there, and the files still count. The branch is always removed; a stop, or 90 minutes, cancels the run. Only while the repo variable RELEASE_BUILDS is on; --trial runs without that switch, on the branch release-build/trial. It publishes nothing.\nLast line: what was fetched, or why not. Exit 0 the files are there, 3 nothing was sent (the switch), 1 GitHub did not build them and <folder> holds none, 128 and the signal's number after a stop.";
pub const BRANCH_PREFIX: &str = "release-build/";
pub const WORKFLOW: &str = "release-build.yml";
const FILES: &str = "release-files";
const APP_SYMBOLS: &str = "app-symbols";
pub const SWITCH: &str = "RELEASE_BUILDS";
pub const CLOUD_MARKER: &str = ".release-cloud";
const PART: &str = ".release-files.part";
const LIMIT_MINUTES: u64 = 90;

pub struct CloudMark {
    path: PathBuf,
}

impl CloudMark {
    pub fn hold(state: &Path) -> Option<Self> {
        if fs::create_dir_all(state).is_err() {
            return None;
        }
        let path = state.join(CLOUD_MARKER);
        fs::write(&path, std::process::id().to_string())
            .ok()
            .map(|()| Self { path })
    }

    pub fn active(state: &Path) -> bool {
        let path = state.join(CLOUD_MARKER);
        fs::read_to_string(&path)
            .ok()
            .and_then(|text| text.trim().parse::<i32>().ok())
            .is_some_and(|pid| pid > 0 && alive(pid))
    }
}

impl Drop for CloudMark {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Cut,
    Trial,
}

impl Purpose {
    pub fn branch(self) -> String {
        let name = match self {
            Self::Cut => "cut",
            Self::Trial => "trial",
        };
        format!("{BRANCH_PREFIX}{name}")
    }
}

pub struct Order {
    pub version: String,
    pub checkout: PathBuf,
    pub folder: PathBuf,
    pub purpose: Purpose,
}

impl Order {
    fn parse(args: &[String]) -> Result<Self, Error> {
        let usage = || Error::Usage(format!("usage: prw-dev run release-build {ARGS}"));
        let mut version = None;
        let mut folder = None;
        let mut purpose = Purpose::Cut;
        let mut rest = args.iter();
        while let Some(arg) = rest.next() {
            match arg.as_str() {
                "--out" => folder = Some(PathBuf::from(rest.next().ok_or_else(usage)?)),
                "--trial" => purpose = Purpose::Trial,
                word if word.starts_with('-') || version.is_some() => return Err(usage()),
                word => version = Some(word.to_string()),
            }
        }
        Ok(Self {
            version: version.ok_or_else(usage)?,
            checkout: PathBuf::from("."),
            folder: folder.ok_or_else(usage)?,
            purpose,
        })
    }
}

#[derive(Debug, PartialEq, Eq)]
pub enum Outcome {
    Fetched(String),
    Unsent(String),
    Failed(String),
}

impl Outcome {
    pub fn exit_code(&self) -> i32 {
        match self {
            Self::Fetched(_) => 0,
            Self::Failed(_) => 1,
            Self::Unsent(_) => 3,
        }
    }

    pub fn line(&self) -> &str {
        match self {
            Self::Fetched(line) | Self::Unsent(line) | Self::Failed(line) => line,
        }
    }
}

pub trait ReleaseWorld: BranchWorld {
    fn switch(&mut self) -> Result<Option<String>, Error>;
    fn fetch(&mut self, run: &str, artifact: &str, folder: &Path) -> Result<(), Error>;
    fn mark_cloud(&mut self) -> Option<CloudMark> {
        None
    }
}

pub fn release_build(w: &mut dyn ReleaseWorld, order: &Order) -> Outcome {
    let _mark = if order.purpose == Purpose::Cut {
        if let Some(why) = switched_off(w) {
            return Outcome::Unsent(why);
        }
        w.mark_cloud()
    } else {
        None
    };
    match built(w, order) {
        Ok(line) => Outcome::Fetched(line),
        Err(why) => Outcome::Failed(why.to_string()),
    }
}

fn switched_off(w: &mut dyn ReleaseWorld) -> Option<String> {
    match w.switch() {
        Ok(Some(value)) if value == "on" => None,
        Ok(Some(value)) => Some(format!("the repo variable {SWITCH} is {value}, not on")),
        Ok(None) => Some(format!("the repo variable {SWITCH} is not set")),
        Err(why) => Some(format!(
            "the repo variable {SWITCH} could not be read: {why}"
        )),
    }
}

fn built(w: &mut dyn ReleaseWorld, order: &Order) -> Result<String, Error> {
    let until = w.cloud().now() + LIMIT_MINUTES * 60;
    let sha = w.cloud().head()?;
    let build = BranchRun {
        workflow: WORKFLOW,
        branch: &order.purpose.branch(),
        start: Start::Dispatched(json!({ "version": order.version })),
        speaker: "",
    };
    build.with_run(w, &sha, |w, run| {
        let address = format!("https://{HOST}/{COPY}/actions/runs/{run}");
        w.say(&format!("GitHub builds {}: {address}", order.version));
        let files = green(w, run, until)
            .and_then(|()| fetched(w, run, order))
            .map_err(|why| Error::Failed(format!("{why} ({address})")))?;
        take_symbols(w, run, order);
        Ok(format!("{files} files of {} from {address}", order.version))
    })
}

fn take_symbols(w: &mut dyn ReleaseWorld, run: &str, order: &Order) {
    let taken =
        Symbols::take_from_github(&order.checkout, |folder| w.fetch(run, APP_SYMBOLS, folder));
    if let Err(why) = taken {
        w.say(&format!(
            "the window app's symbol table is not here, profiles of {} show no names: {why}",
            order.version
        ));
    }
}

fn green(w: &mut dyn ReleaseWorld, run: &str, until: u64) -> Result<(), Error> {
    let began = w.cloud().now();
    let seen = watched(w, run, until, |w, why| {
        w.say(&format!("the run could not be read, asking again: {why}"));
    });
    match seen {
        Watched::Stopped => Err(Error::Failed("stopped, the run is cancelled".to_string())),
        Watched::TimedOut { .. } => Err(Error::Failed(format!(
            "no end after {LIMIT_MINUTES} minutes, the run is cancelled"
        ))),
        Watched::Ended(ended) => {
            let minutes = (w.cloud().now() - began) / 60;
            let conclusion = &ended.conclusion;
            w.say(&format!(
                "GitHub's build ended after {minutes} min: {conclusion}"
            ));
            if conclusion == "success" {
                Ok(())
            } else {
                Err(red(&ended))
            }
        }
    }
}

fn red(ended: &EndedRun) -> Error {
    let names: Vec<&str> = ended
        .jobs
        .iter()
        .filter(|job| matches!(job.conclusion.as_str(), "failure" | "timed_out"))
        .map(|job| job.name.as_str())
        .collect();
    let what = if names.is_empty() {
        String::new()
    } else {
        format!(", red jobs: {}", names.join(", "))
    };
    Error::Failed(format!("the run ended with {}{what}", ended.conclusion))
}

fn fetched(w: &mut dyn ReleaseWorld, run: &str, order: &Order) -> Result<usize, Error> {
    let part = order.folder.join(PART);
    Symbols::drop_folder(&part)?;
    let files = w
        .fetch(run, FILES, &part)
        .and_then(|()| checked(&part, &order.version))
        .and_then(|()| moved(&part, &order.folder));
    let dropped = Symbols::drop_folder(&part);
    let files = files?;
    dropped?;
    Ok(files)
}

fn checked(folder: &Path, version: &str) -> Result<(), Error> {
    let names = expected_assets(version);
    for name in &names {
        match fs::metadata(folder.join(name)) {
            Ok(file) if file.len() > 0 => {}
            Ok(_) => return Err(Error::Failed(format!("{name} is empty"))),
            Err(why) if why.kind() == std::io::ErrorKind::NotFound => {
                return Err(Error::Failed(format!("{name} is missing")))
            }
            Err(why) => return Err(why).at(name),
        }
    }
    for sum in &names {
        let Some(name) = sum.strip_suffix(".sha256") else {
            continue;
        };
        let said = fs::read_to_string(folder.join(sum)).at(sum)?;
        let hash = DocsPictures::sha256_file(&folder.join(name))?;
        if said.split_whitespace().next() != Some(hash.as_str()) {
            return Err(Error::Failed(format!(
                "{name} has not the hash its .sha256 says"
            )));
        }
    }
    Ok(())
}

fn moved(from: &Path, to: &Path) -> Result<usize, Error> {
    let mut files = 0;
    for entry in fs::read_dir(from).at(from.display().to_string())? {
        let entry = entry?;
        fs::rename(entry.path(), to.join(entry.file_name()))
            .at(entry.path().display().to_string())?;
        files += 1;
    }
    Ok(files)
}

struct Real {
    cloud: BranchCloud,
    state: PathBuf,
}

impl BranchWorld for Real {
    fn cloud(&mut self) -> &mut dyn BranchCalls {
        &mut self.cloud
    }

    fn say(&mut self, line: &str) {
        let _ = writeln!(std::io::stderr(), "{line}");
    }
}

impl ReleaseWorld for Real {
    fn switch(&mut self) -> Result<Option<String>, Error> {
        self.cloud.api.variable(SWITCH)
    }

    fn fetch(&mut self, run: &str, artifact: &str, folder: &Path) -> Result<(), Error> {
        Artifact::of_run(run, artifact, folder)
            .run(&Github::new())
            .map(|_| ())
    }

    fn mark_cloud(&mut self) -> Option<CloudMark> {
        CloudMark::hold(&self.state)
    }
}

pub fn main(tools: &Path, args: &[String]) -> i32 {
    let order = match Order::parse(args) {
        Ok(order) => order,
        Err(why) => {
            eprintln!("{why}");
            return why.exit_code();
        }
    };
    Signals::trap();
    let cloud = BranchCloud::of(tools, &order.checkout);
    let state = DevHome::of(tools).join("state");
    let outcome = release_build(&mut Real { cloud, state }, &order);
    let _ = writeln!(std::io::stdout(), "{}", outcome.line());
    match Signals::seen() {
        0 => outcome.exit_code(),
        signal => 128 + signal,
    }
}
