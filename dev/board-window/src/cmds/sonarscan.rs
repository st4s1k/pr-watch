use crate::error::IoAt;
use crate::node::Node;
use crate::Error;
use std::fs::File;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

static KILLED: AtomicBool = AtomicBool::new(false);

extern "C" fn killed(_: libc::c_int) {
    KILLED.store(true, Ordering::SeqCst);
}

#[derive(Debug, Default, PartialEq)]
struct Flags {
    quiet: bool,
    project: String,
    dir: Option<String>,
    only: Vec<String>,
}

fn flags(args: &[String]) -> Flags {
    let mut f = Flags {
        project: "pr-watch".into(),
        ..Flags::default()
    };
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--quiet" => f.quiet = true,
            "--project" => f.project = it.next().cloned().unwrap_or_default(),
            "--dir" => f.dir = it.next().cloned(),
            "--only" => {
                f.only = it
                    .next()
                    .map(|o| {
                        o.split(',')
                            .filter(|s| !s.is_empty())
                            .map(String::from)
                            .collect()
                    })
                    .unwrap_or_default();
            }
            _ => {}
        }
    }
    f
}

pub(super) fn json_from(text: &str) -> Option<serde_json::Value> {
    let from = text.find('{')?;
    serde_json::Deserializer::from_str(&text[from..])
        .into_iter::<serde_json::Value>()
        .next()?
        .ok()
}

fn failure_lines(log: &str) -> Vec<String> {
    let lines: Vec<&str> = log.lines().collect();
    let tail = |n: usize| {
        lines[lines.len().saturating_sub(n)..]
            .iter()
            .map(std::string::ToString::to_string)
    };
    match lines.iter().find(|l| l.contains("ERROR")) {
        Some(first) => std::iter::once(first.to_string()).chain(tail(5)).collect(),
        None => tail(20).collect(),
    }
}

pub(crate) fn sonar_cli() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
        .join(".local/share/sonarqube-cli/bin/sonar")
}

pub(crate) fn sonar_text(
    sonar: &Path,
    verb: &str,
    path: &str,
    data: Option<&str>,
) -> Result<String, Error> {
    super::sonar::used_now();
    let mut cmd = Command::new(sonar);
    cmd.args(["api", verb, path]);
    if let Some(data) = data {
        cmd.args(["--data", data]);
    }
    let out = cmd.stdin(Stdio::null()).output().at("sonar")?;
    let text = String::from_utf8_lossy(&out.stdout);
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let why = err
            .lines()
            .chain(text.lines())
            .find(|l| !l.trim().is_empty())
            .unwrap_or("");
        return Err(Error::Failed(format!(
            "sonar api {verb} {path} failed: {why}"
        )));
    }
    Ok(text.to_string())
}

pub(crate) fn sonar_api(
    sonar: &Path,
    verb: &str,
    path: &str,
    data: Option<&str>,
) -> Result<serde_json::Value, Error> {
    json_from(&sonar_text(sonar, verb, path, data)?)
        .ok_or_else(|| Error::Failed(format!("sonar api {verb} {path}: no JSON in its answer")))
}

struct Cleanup {
    sonar: PathBuf,
    name: String,
    copy: PathBuf,
    log: PathBuf,
    scan: Option<i32>,
}

impl Drop for Cleanup {
    fn drop(&mut self) {
        if let Some(pid) = self.scan {
            unsafe { libc::kill(-pid, libc::SIGTERM) };
        }
        let revoke = format!("{{\"name\":\"{}\"}}", self.name);
        let _ = Command::new(&self.sonar)
            .args(["api", "post", "/api/user_tokens/revoke", "--data", &revoke])
            .stdin(Stdio::null())
            .output();
        let _ = std::fs::remove_dir_all(&self.copy);
        let _ = std::fs::remove_file(&self.log);
    }
}

fn unpack(mut producer: Command, copy: &Path) -> Result<(), Error> {
    let mut first = producer.stdout(Stdio::piped()).spawn()?;
    let piped = first
        .stdout
        .take()
        .ok_or_else(|| Error::Failed("no pipe".into()))?;
    let tar = Command::new("tar")
        .arg("-x")
        .arg("-C")
        .arg(copy)
        .stdin(piped)
        .status()
        .at("tar")?;
    let made = first.wait()?;
    if tar.success() && made.success() {
        Ok(())
    } else {
        Err(Error::Failed("the copy of the files failed".into()))
    }
}

fn make_copy(repo: &Path, copy: &Path, flags: &Flags) -> Result<(), Error> {
    if let Some(dir) = &flags.dir {
        let listed = Command::new("git")
            .arg("-C")
            .arg(dir)
            .args(["ls-files", "*tsconfig*.json"])
            .output()
            .at("git")?;
        let mut tar = Command::new("tar");
        tar.arg("-C")
            .arg(dir)
            .args(["-cf", "-"])
            .args(&flags.only)
            .arg("dev/sonar-project.properties");
        tar.args(String::from_utf8_lossy(&listed.stdout).lines());
        return unpack(tar, copy);
    }
    let fetched = Command::new("git")
        .current_dir(repo)
        .env("GIT_TERMINAL_PROMPT", "0")
        .args(crate::github::Github::git_credential_args(
            &repo.join("dev"),
        ))
        .args(["fetch", "-q", "origin", "main"])
        .status()
        .at("git")?;
    if !fetched.success() {
        return Err(Error::Failed("git fetch origin main failed".into()));
    }
    let mut archive = Command::new("git");
    archive.current_dir(repo).args(["archive", "origin/main"]);
    unpack(archive, copy)
}

pub(crate) fn copy_tree(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.file_type()?.is_dir() {
            copy_tree(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

fn plugin_types(copy: &Path) {
    let types = copy.join("dev/settle-mod/plugin-types");
    for plugin in ["dev/settle-mod", "dev/ticketboard/ticketboard"] {
        if types.is_dir() && copy.join(plugin).is_dir() {
            let _ = copy_tree(&types, &copy.join(plugin).join(".claude-plugin/types"));
        }
    }
}

fn scan_npx(node: &Path) -> Result<PathBuf, Error> {
    let dir = node.parent().unwrap_or(Path::new(""));
    let npx = dir.join("npx");
    if !npx.is_file() {
        return Err(Error::Failed(format!("no npx in {}", dir.display())));
    }
    Ok(npx)
}

fn scan(
    copy: &Path,
    log: &Path,
    node: &Path,
    project: &str,
    token: &str,
    guard: &mut Cleanup,
) -> Result<Option<bool>, Error> {
    let npx = scan_npx(node)?;
    let out = File::create(log).at(log.display().to_string())?;
    let path = format!(
        "{}:{}",
        node.parent().unwrap_or(Path::new("")).display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let mut child: Child = Command::new(&npx)
        .args([
            "--yes",
            "@sonar/scan@5.0.2",
            "-Dsonar.host.url=http://localhost:9000",
            "-Dproject.settings=dev/sonar-project.properties",
        ])
        .arg(format!("-Dsonar.projectKey={project}"))
        .args([
            "-Dsonar.scm.disabled=true",
            "-Dsonar.javascript.node.maxspace=4096",
            "-Dsonar.qualitygate.wait=true",
        ])
        .current_dir(copy)
        .env("PATH", path)
        .env("SONAR_TOKEN", token)
        .stdin(Stdio::null())
        .stdout(out.try_clone()?)
        .stderr(out)
        .process_group(0)
        .spawn()
        .at("npx")?;
    guard.scan = Some(child.id().cast_signed());
    loop {
        if let Ok(Some(status)) = child.try_wait() {
            guard.scan = None;
            return Ok(Some(status.success()));
        }
        if KILLED.load(Ordering::SeqCst) {
            unsafe { libc::kill(-child.id().cast_signed(), libc::SIGTERM) };
            let _ = child.wait();
            guard.scan = None;
            return Ok(None);
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn report(sonar: &Path) -> Vec<String> {
    let number = |quality: &str| {
        let path = format!("/api/issues/search?componentKeys=pr-watch&impactSoftwareQualities={}&issueStatuses=OPEN,CONFIRMED&ps=1", quality.to_uppercase());
        sonar_api(sonar, "get", &path, None)
            .ok()
            .and_then(|v| v["total"].as_u64())
            .map_or("unknown".to_string(), |n| n.to_string())
    };
    let mut lines: Vec<String> = ["Reliability", "Security", "Maintainability"]
        .iter()
        .map(|q| format!("{q}: {} open", number(q)))
        .collect();
    let gate = sonar_api(
        sonar,
        "get",
        "/api/qualitygates/project_status?projectKey=pr-watch",
        None,
    )
    .ok();
    lines.push(format!(
        "gate: {}",
        gate.and_then(|v| v["projectStatus"]["status"].as_str().map(String::from))
            .unwrap_or("unknown".into())
    ));
    lines
}

pub fn rescan(tools: &Path, args: &[String]) -> i32 {
    let flags = flags(args);
    if let Err(line) = super::sonar::up_now() {
        println!("{line}");
        return 3;
    }
    let Some(node) = Node::find() else {
        println!("no node 22.18 or newer");
        return 1;
    };
    let repo = tools.join("..");
    let sonar = sonar_cli();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let name = format!("pr-watch-rescan-{now}-{}", std::process::id());
    let copy = std::env::temp_dir().join(&name);
    let log = std::env::temp_dir().join(format!("{name}.log"));
    unsafe {
        libc::signal(
            libc::SIGTERM,
            killed as extern "C" fn(libc::c_int) as libc::sighandler_t,
        );
        libc::signal(
            libc::SIGINT,
            killed as extern "C" fn(libc::c_int) as libc::sighandler_t,
        );
    }
    let mut guard = Cleanup {
        sonar: sonar.clone(),
        name: name.clone(),
        copy: copy.clone(),
        log: log.clone(),
        scan: None,
    };
    if let Err(e) = std::fs::create_dir_all(&copy)
        .map_err(Error::from)
        .and_then(|()| make_copy(&repo, &copy, &flags))
    {
        eprintln!("sonar-rescan: {e}");
        return 1;
    }
    if KILLED.load(Ordering::SeqCst) {
        return 143;
    }
    plugin_types(&copy);
    let data = format!(
        "{{\"name\":\"{name}\",\"type\":\"PROJECT_ANALYSIS_TOKEN\",\"projectKey\":\"{}\"}}",
        flags.project
    );
    let token = match sonar_api(&sonar, "post", "/api/user_tokens/generate", Some(&data)) {
        Ok(answer) => answer["token"].as_str().unwrap_or("").to_string(),
        Err(e) => {
            eprintln!("sonar-rescan: {e}");
            return 1;
        }
    };
    if !flags.quiet {
        let what = flags.dir.clone().unwrap_or_else(|| {
            let sha = Command::new("git")
                .current_dir(&repo)
                .args(["rev-parse", "--short", "origin/main"])
                .output()
                .ok();
            format!(
                "origin/main ({})",
                sha.map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
                    .unwrap_or_default()
            )
        });
        println!("scanning {what} …");
    }
    let passed = match scan(&copy, &log, &node, &flags.project, &token, &mut guard) {
        Ok(Some(passed)) => passed,
        Ok(None) => return 143,
        Err(e) => {
            eprintln!("sonar-rescan: {e}");
            return 1;
        }
    };
    let text = std::fs::read_to_string(&log).unwrap_or_default();
    if !passed && !text.contains("QUALITY GATE STATUS") {
        for l in failure_lines(&text) {
            println!("{l}");
        }
        return 1;
    }
    if !flags.quiet {
        for l in report(&sonar) {
            println!("{l}");
        }
    }
    0
}

#[cfg(test)]
#[path = "tests/sonarscan.rs"]
mod tests;
