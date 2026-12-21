use crate::cmds::devhome::DevHome;
use crate::reader::moment::fill;
use crate::reader::{Kept, Moment};
use anyhow::{bail, Context, Result};
use serde_json::{json, Value};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

const OUTSIDE: [&str; 9] = [
    "expected.txt",
    "room.json",
    "releases.txt",
    "pushes.txt",
    "done.txt",
    "ps.txt",
    "panes.txt",
    "now.txt",
    "plan.json",
];

const STALE_AFTER: Duration = Duration::from_secs(3600);
const HOME_STALE_AFTER: Duration = Duration::from_hours(24);
const FIXTURE_PREFIX: &str = "prw-day-fixture-";
const FIXTURE_SUFFIX: &str = ".json";

fn is_fixture_file(name: &str) -> bool {
    name.starts_with(FIXTURE_PREFIX) && name.ends_with(FIXTURE_SUFFIX)
}

fn git(dir: &Path, when: &str, args: &[&str]) -> Result<String> {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .args([
            "-c",
            "commit.gpgsign=false",
            "-c",
            "core.hooksPath=/dev/null",
        ])
        .args(args)
        .env("GIT_AUTHOR_DATE", when)
        .env("GIT_COMMITTER_DATE", when)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .output()
        .with_context(|| format!("git {args:?}"))?;
    if !out.status.success() {
        bail!("git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn commit_at(dir: &Path, when: &str, subject: &str, files: &[(&str, &str)]) -> Result<()> {
    for (name, text) in files {
        let target = dir.join(name);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&target, text)?;
        git(dir, when, &["add", name])?;
    }
    git(dir, when, &["commit", "-q", "-m", subject])?;
    Ok(())
}

fn copy(from: &Path, to: &Path, top: bool) -> Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        if top && OUTSIDE.iter().any(|o| name == *o) {
            continue;
        }
        let at = to.join(&name);
        if entry.file_type()?.is_dir() {
            copy(&entry.path(), &at, false)?;
        } else {
            fs::copy(entry.path(), at)?;
        }
    }
    Ok(())
}

fn origin(source: &Path, dir: &Path, day: &str) -> Result<()> {
    let at = format!("{day}T00:00:00");
    git(
        dir,
        &at,
        &["update-ref", "refs/remotes/origin/main", "refs/heads/main"],
    )?;
    let Ok(done) = fs::read_to_string(source.join("done.txt")) else {
        return Ok(());
    };
    let main = git(dir, &at, &["symbolic-ref", "--short", "HEAD"])?;
    git(dir, &at, &["checkout", "-q", "--orphan", "queue"])?;
    git(dir, &at, &["rm", "-rf", "-q", "--ignore-unmatch", "."])?;
    for line in done.lines().filter(|l| !l.is_empty()) {
        let cells: Vec<&str> = line.split('\t').collect();
        if cells.len() < 5 {
            bail!("bad done.txt line: {line}");
        }
        let (lane, id, time, title, release) = (cells[0], cells[1], cells[2], cells[3], cells[4]);
        let sha = git(
            dir,
            &at,
            &[
                "log",
                "--format=%h",
                "--fixed-strings",
                &format!("--grep={release}"),
                &main,
            ],
        )?;
        let path = format!("done/{lane}/{id}.json");
        let target = dir.join(&path);
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(&target, "{}")?;
        let when = format!("{day}T{time}:00");
        git(dir, &when, &["add", &path])?;
        let short = sha.get(..7).unwrap_or(&sha);
        git(
            dir,
            &when,
            &["commit", "-q", "-m", &format!("done: {title} ({short})")],
        )?;
    }
    git(
        dir,
        &at,
        &[
            "update-ref",
            "refs/remotes/origin/queue",
            "refs/heads/queue",
        ],
    )?;
    git(dir, &at, &["checkout", "-q", &main])?;
    Ok(())
}

fn fill_in(source: &Path, dir: &Path) -> Result<()> {
    let tools = dir.join("dev");
    let now = Moment::made_up(&tools, source)
        .zoned
        .timestamp()
        .as_second();
    let from = |sub: &str, only: &dyn Fn(&str) -> bool| -> Vec<PathBuf> {
        let all = fs::read_dir(tools.join(sub))
            .into_iter()
            .flatten()
            .flatten();
        all.map(|e| e.path())
            .filter(|p| p.file_name().is_some_and(|n| only(&n.to_string_lossy())))
            .collect()
    };
    let files = from("home/.claude/sessions", &|_| true)
        .into_iter()
        .chain(from("state", &|n| n.starts_with("lane-")));
    for file in files {
        let text = fs::read_to_string(&file)?;
        fs::write(&file, fill(&text, dir, now))?;
    }
    Ok(())
}

fn age(path: &Path, now: SystemTime) -> Option<Duration> {
    path.metadata()
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| now.duration_since(t).ok())
}

pub struct DayFixture;

impl DayFixture {
    pub fn clean_stale(out_dir: &Path) {
        let now = SystemTime::now();
        let Ok(entries) = fs::read_dir(out_dir) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            let path = entry.path();
            let Some(age) = age(&path, now) else {
                continue;
            };
            if age >= STALE_AFTER && is_fixture_file(&name) {
                let _ = fs::remove_file(&path);
            } else if (age >= STALE_AFTER && name.starts_with("prw-day-repo-"))
                || (age >= HOME_STALE_AFTER && name.starts_with("prw-dev-") && path.is_dir())
            {
                let _ = fs::remove_dir_all(&path);
            }
        }
    }

    pub fn build_case(source: &Path, dir: &Path) -> Result<()> {
        let tools = dir.join("dev");
        fs::create_dir_all(&tools)?;
        if !dir.join(".git").exists() {
            let init = Command::new("git")
                .args(["init", "-q", "-b", "main"])
                .arg(dir)
                .status()
                .context("git init")?;
            if !init.success() {
                bail!("git init failed");
            }
        }
        copy(source, &tools, true)?;
        let now_text = fs::read_to_string(source.join("now.txt"))?;
        let day = now_text
            .trim()
            .split('T')
            .next()
            .context("missing day in now.txt")?
            .to_string();
        let releases = fs::read_to_string(source.join("releases.txt"))?;
        for (n, line) in releases.lines().filter(|l| !l.is_empty()).enumerate() {
            let mut cells = line.split('\t');
            let tag = cells.next().context("missing tag in releases.txt")?;
            let time = cells.next().context("missing time in releases.txt")?;
            let when = format!("{day}T{time}:00");
            for (m, subject) in cells.enumerate() {
                commit_at(
                    dir,
                    &when,
                    subject,
                    &[(&format!("app{n}-{m}.txt"), subject)],
                )?;
            }
            git(dir, &when, &["tag", tag])?;
            let log = DevHome::of(&tools).join("state").join("queue.log");
            if let Ok(text) = fs::read_to_string(&log) {
                let sha = git(dir, &when, &["rev-parse", "--short=7", tag])?;
                fs::write(&log, text.replace(&format!("{{sha:{tag}}}"), &sha))?;
            }
        }
        for line in fs::read_to_string(source.join("pushes.txt"))
            .unwrap_or_default()
            .lines()
            .filter(|l| !l.is_empty())
        {
            let cells: Vec<&str> = line.split('\t').collect();
            if cells.len() < 4 {
                bail!("bad pushes.txt line: {line}");
            }
            commit_at(
                dir,
                &format!("{day}T{}:00", cells[0]),
                cells[1],
                &[(cells[2], cells[3])],
            )?;
        }
        origin(source, dir, &day)?;
        fill_in(source, dir)?;
        Ok(())
    }

    pub fn read_day(source: &Path, dir: &Path) -> Result<Value> {
        Self::build_case(source, dir)?;
        let at = Moment::made_up(&dir.join("dev"), source);
        let mut read = json!({});
        at.overlay(&mut Kept::default(), &mut read);
        crate::chart::Chart::fill_in(&mut read, &jiff::tz::TimeZone::get("Europe/Athens")?);
        Ok(read)
    }

    pub fn write_day(out_dir: &Path) -> Result<PathBuf> {
        fs::create_dir_all(out_dir)?;
        Self::clean_stale(out_dir);
        let pid = std::process::id();
        let repo = out_dir.join(format!("prw-day-repo-{pid}"));
        let _ = fs::remove_dir_all(&repo);
        let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/progress/day");
        let read = Self::read_day(&source, &repo);
        let _ = fs::remove_dir_all(&repo);
        let read = read?;
        let file = out_dir.join(format!("{FIXTURE_PREFIX}{pid}{FIXTURE_SUFFIX}"));
        fs::write(&file, serde_json::to_vec(&read)?)?;
        Ok(file)
    }

    pub fn remove_fixtures(out_dir: &Path) {
        let Ok(entries) = fs::read_dir(out_dir) else {
            return;
        };
        for entry in entries.flatten() {
            let name = entry.file_name();
            if is_fixture_file(&name.to_string_lossy()) {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}
