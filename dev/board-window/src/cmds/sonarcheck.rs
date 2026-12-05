use super::limited;
use super::sonar::{self, Up};
use super::sonarscan::{json_from, sonar_cli, sonar_text};
use crate::error::IoAt;
use crate::Error;
use regex::Regex;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

const CODE: [&str; 6] = ["py", "js", "mjs", "ts", "tsx", "html"];
const MOST_KEY: usize = 200;
const SCAN_LIMIT: Duration = Duration::from_secs(180);
const PAGE: u64 = 500;
const MOST_PAGES: u64 = 20;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Issue {
    pub key: String,
    pub quality: String,
    pub rule: String,
    pub file: String,
    pub line: u64,
    pub message: String,
    pub hash: String,
}

#[derive(Debug, PartialEq)]
pub enum Scan {
    Done,
    TimedOut,
    Failed(String),
}

pub trait CheckWorld {
    fn changed(&mut self) -> Result<Vec<String>, Error>;
    fn branch(&mut self) -> Result<String, Error>;
    fn docker_up(&mut self) -> bool;
    fn server_up(&mut self) -> bool;
    fn create(&mut self, key: &str) -> Result<(), Error>;
    fn drop(&mut self, key: &str) -> Result<(), Error>;
    fn scan(&mut self, key: &str, files: &[String]) -> Scan;
    fn issues(&mut self, key: &str) -> Result<Vec<Issue>, Error>;
    fn main_issues(&mut self) -> Result<Vec<Issue>, Error>;
    fn say(&mut self, line: &str);
}

pub(super) fn dashes(text: &str) -> String {
    Regex::new("[^A-Za-z0-9_.-]+")
        .expect("a fixed pattern")
        .replace_all(text, "-")
        .to_string()
}

pub fn project_key(branch: &str) -> String {
    format!(
        "pr-watch-build-{}",
        dashes(branch).chars().take(MOST_KEY).collect::<String>()
    )
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or("")
}

fn is_code(file: &str) -> bool {
    file.rsplit_once('.')
        .is_some_and(|(_, end)| CODE.contains(&end))
}

pub fn sonar_check(w: &mut dyn CheckWorld) -> String {
    let last = checked(w)
        .unwrap_or_else(|why| format!("Sonar: skipped, {}", first_line(&why.to_string())));
    w.say(&last);
    last
}

fn checked(w: &mut dyn CheckWorld) -> Result<String, Error> {
    let code: Vec<String> = w.changed()?.into_iter().filter(|f| is_code(f)).collect();
    if code.is_empty() {
        return Ok("Sonar: clean (no code)".into());
    }
    if !w.docker_up() {
        return Ok("Sonar: skipped, Docker not running".into());
    }
    if !w.server_up() {
        return Ok("Sonar: skipped, SonarQube not running".into());
    }
    let key = project_key(&w.branch()?);
    let _ = w.drop(&key);
    let last = scanned(w, &key, &code);
    let _ = w.drop(&key);
    last
}

fn scanned(w: &mut dyn CheckWorld, key: &str, code: &[String]) -> Result<String, Error> {
    w.create(key)?;
    match w.scan(key, code) {
        Scan::Done => {}
        Scan::TimedOut => return Ok("Sonar: skipped, timed out".into()),
        Scan::Failed(why) => {
            return Ok(format!("Sonar: skipped, scan failed: {}", first_line(&why)))
        }
    }
    let same = |i: &Issue| (i.rule.clone(), i.file.clone(), i.hash.clone());
    let seen: HashSet<_> = w.main_issues()?.iter().map(same).collect();
    let fresh: Vec<Issue> = w
        .issues(key)?
        .into_iter()
        .filter(|i| code.contains(&i.file) && !seen.contains(&same(i)))
        .collect();
    for i in &fresh {
        w.say(&format!("{} {}:{} {}", i.rule, i.file, i.line, i.message));
    }
    Ok(if fresh.is_empty() {
        "Sonar: clean".into()
    } else {
        format!("Sonar: {} new", fresh.len())
    })
}

pub fn scan_error(text: &str) -> String {
    let fixed = |pattern: &str| Regex::new(pattern).expect("a fixed pattern");
    let (error, stack, note) = (
        fixed(r"(^|\s|\[)ERROR(\s|\])"),
        fixed(r"^at\s"),
        fixed(r"^(\S+\s+)?\[?(WARN|INFO)\b"),
    );
    let all: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    let plain = || all.iter().find(|l| !stack.is_match(l) && !note.is_match(l));
    all.iter()
        .find(|l| error.is_match(l))
        .or_else(plain)
        .or(all.first())
        .map_or(String::new(), std::string::ToString::to_string)
}

fn scan_of(ended: &limited::Ended) -> Scan {
    match ended.status {
        _ if ended.timed_out => Scan::TimedOut,
        0 => Scan::Done,
        signal if signal < 0 => Scan::TimedOut,
        _ => Scan::Failed(
            Some(scan_error(&ended.log))
                .filter(|said| !said.is_empty())
                .unwrap_or("no word".into()),
        ),
    }
}

pub fn issues_of(pages: &[String]) -> Vec<Issue> {
    let text = |i: &serde_json::Value, key: &str| i[key].as_str().unwrap_or("").to_string();
    let issue = |i: &serde_json::Value| {
        let component = text(i, "component");
        let file = component
            .split_once(':')
            .map_or(component.as_str(), |(_, file)| file)
            .to_string();
        let impacts = i["impacts"]
            .as_array()
            .map(Vec::as_slice)
            .unwrap_or_default()
            .iter()
            .filter_map(|impact| impact["softwareQuality"].as_str());
        let quality = impacts
            .into_iter()
            .find(|q| matches!(*q, "RELIABILITY" | "SECURITY"))
            .unwrap_or("")
            .to_string();
        Issue {
            key: text(i, "key"),
            quality,
            rule: text(i, "rule"),
            file,
            line: i["line"].as_u64().unwrap_or(0),
            message: text(i, "message"),
            hash: text(i, "hash"),
        }
    };
    let page = |page: &String| {
        json_from(page).and_then(|json| {
            Some(
                json["issues"]
                    .as_array()?
                    .iter()
                    .map(issue)
                    .collect::<Vec<_>>(),
            )
        })
    };
    pages.iter().filter_map(page).flatten().collect()
}

fn git(dir: &Path, args: &[&str]) -> Result<Vec<String>, Error> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .at("git")?;
    let lines = |text: &[u8]| {
        String::from_utf8_lossy(text)
            .lines()
            .filter(|l| !l.is_empty())
            .map(String::from)
            .collect::<Vec<_>>()
    };
    if !out.status.success() {
        return Err(Error::Failed(
            lines(&out.stderr)
                .into_iter()
                .next()
                .unwrap_or("git failed".into()),
        ));
    }
    Ok(lines(&out.stdout))
}

pub struct Real {
    tools: PathBuf,
    root: PathBuf,
    sonar: PathBuf,
}

impl Real {
    pub fn at(tools: &Path, folder: &Path) -> Result<Real, Error> {
        let root = git(folder, &["rev-parse", "--show-toplevel"])?
            .into_iter()
            .next()
            .ok_or_else(|| Error::Failed("git failed".into()))?;
        Ok(Real {
            tools: tools.to_path_buf(),
            root: PathBuf::from(root),
            sonar: sonar_cli(),
        })
    }

    fn project(&self, path: &str, key: &str) -> Result<(), Error> {
        let data = serde_json::json!({ "project": key, "name": key }).to_string();
        sonar_text(&self.sonar, "post", path, Some(&data)).map(|_| ())
    }
}

pub(crate) fn all_issues(sonar: &Path, project: &str, more: &str) -> Result<Vec<Issue>, Error> {
    let mut pages = vec![];
    for p in 1..=MOST_PAGES {
        let path = format!("/api/issues/search?componentKeys={project}{more}&issueStatuses=OPEN,CONFIRMED&ps={PAGE}&p={p}");
        let text = sonar_text(sonar, "get", &path, None)?;
        let total = json_from(&text)
            .and_then(|json| json["total"].as_u64())
            .ok_or_else(|| Error::Failed("sonar api: no total in its answer".into()))?;
        pages.push(text);
        if p * PAGE >= total {
            break;
        }
    }
    Ok(issues_of(&pages))
}

impl CheckWorld for Real {
    fn changed(&mut self) -> Result<Vec<String>, Error> {
        let mut files = git(
            &self.root,
            &["diff", "--name-only", "--diff-filter=d", "HEAD"],
        )?;
        files.extend(git(
            &self.root,
            &["ls-files", "--others", "--exclude-standard"],
        )?);
        Ok(files)
    }
    fn branch(&mut self) -> Result<String, Error> {
        Ok(git(&self.root, &["branch", "--show-current"])?
            .into_iter()
            .next()
            .unwrap_or("detached".into()))
    }
    fn docker_up(&mut self) -> bool {
        sonar::Real.docker_up()
    }
    fn server_up(&mut self) -> bool {
        sonar::up_now().is_ok()
    }
    fn create(&mut self, key: &str) -> Result<(), Error> {
        self.project("/api/projects/create", key)
    }
    fn drop(&mut self, key: &str) -> Result<(), Error> {
        self.project("/api/projects/delete", key)
    }
    fn scan(&mut self, key: &str, files: &[String]) -> Scan {
        let Ok(program) = std::env::current_exe() else {
            return Scan::Failed("no word".into());
        };
        let mut cmd = Command::new(program);
        cmd.args(["run", "sonar-rescan", "--quiet", "--project", key, "--dir"])
            .arg(&self.root)
            .args(["--only", &files.join(",")]);
        cmd.env("PR_WATCH_TOOLS", &self.tools).stdin(Stdio::null());
        let ended = limited::run(&mut cmd, SCAN_LIMIT, &|| false, &mut |child| {
            unsafe { libc::kill(child.id().cast_signed(), libc::SIGTERM) };
        });
        scan_of(&ended)
    }
    fn issues(&mut self, key: &str) -> Result<Vec<Issue>, Error> {
        all_issues(&self.sonar, key, "")
    }
    fn main_issues(&mut self) -> Result<Vec<Issue>, Error> {
        all_issues(&self.sonar, "pr-watch", "")
    }
    fn say(&mut self, line: &str) {
        println!("{line}");
    }
}

pub fn main(tools: &Path, args: &[String]) -> i32 {
    let [folder] = args else {
        eprintln!("usage: prw-dev run sonar-check <worktree>");
        return 2;
    };
    match Real::at(tools, Path::new(folder)) {
        Ok(mut world) => {
            sonar_check(&mut world);
        }
        Err(why) => println!("Sonar: skipped, {}", first_line(&why.to_string())),
    }
    0
}

#[cfg(test)]
#[path = "tests/sonarcheck.rs"]
mod tests;
