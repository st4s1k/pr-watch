// `prw-dev run sonar-check <worktree>`: a build's SonarQube check before its commit (the maintainer, 2026-10-24: "would be
// nice to ship releases without sonar issues"; picked "Clean as you code"). The changed code files are scanned alone into
// a throwaway project, and an issue not open on pr-watch (main) is new. It says one line per new issue and a last line:
// "Sonar: clean", "Sonar: N new", "Sonar: skipped, <why>" or "Sonar: clean (no code)". It never fails: Docker, the server
// or the scan down is "skipped", exit 0. The check itself asks a CheckWorld (a made-up one in tests/sonarcheck.rs); `Real`
// is git, Docker, the server through the sonar CLI, and the scan (`sonar-rescan`, sonarscan.rs) under a time limit. The tests
// job's look after a run reads the server with `all_issues`, `issues_of` and `scan_error` too (testsjob/lookworld.rs).
use super::limited;
use super::sonar::{self, Up};
use super::sonarscan::{json_from, sonar_text};
use regex::Regex;
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

const CODE: [&str; 6] = ["py", "js", "mjs", "ts", "tsx", "html"]; // the files a scan reads
const MOST_KEY: usize = 200;
const SCAN_LIMIT: Duration = Duration::from_secs(180); // a scan that takes longer is skipped
const PAGE: u64 = 500; // the issues API's largest page
const MOST_PAGES: u64 = 20; // 10 000 issues: the API's limit

/// One open issue of a project. `quality`: its first reliability or security impact (an issue may have several), "" when none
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

/// How the scan ended
#[derive(Debug, PartialEq)]
pub enum Scan {
    Done,
    TimedOut,
    Failed(String),
}

/// What the check asks of git, Docker and the server
pub trait CheckWorld {
    fn changed(&mut self) -> Result<Vec<String>, String>; // the files the branch changed, deleted ones left out
    fn branch(&mut self) -> Result<String, String>;
    fn docker_up(&mut self) -> bool;
    fn server_up(&mut self) -> bool;
    fn create(&mut self, key: &str) -> Result<(), String>; // the throwaway project
    fn drop(&mut self, key: &str) -> Result<(), String>;
    fn scan(&mut self, key: &str, files: &[String]) -> Scan;
    fn issues(&mut self, key: &str) -> Result<Vec<Issue>, String>; // open in the throwaway project
    fn main_issues(&mut self) -> Result<Vec<Issue>, String>; // open on pr-watch
    fn say(&mut self, line: &str);
}

/// The text with each run of other characters than letters, digits, `_`, `.` and `-` as one `-`
pub(super) fn dashes(text: &str) -> String {
    Regex::new("[^A-Za-z0-9_.-]+").expect("a fixed pattern").replace_all(text, "-").to_string()
}

/// The throwaway project of a branch
pub fn project_key(branch: &str) -> String {
    format!("pr-watch-build-{}", dashes(branch).chars().take(MOST_KEY).collect::<String>())
}

fn first_line(text: &str) -> &str {
    text.lines().next().unwrap_or("")
}

fn is_code(file: &str) -> bool {
    file.rsplit_once('.').is_some_and(|(_, end)| CODE.contains(&end))
}

/// The check: says its lines and returns the last
pub fn sonar_check(w: &mut dyn CheckWorld) -> String {
    let last = checked(w).unwrap_or_else(|why| format!("Sonar: skipped, {}", first_line(&why)));
    w.say(&last);
    last
}

/// The last line, the throwaway project gone on every way out
fn checked(w: &mut dyn CheckWorld) -> Result<String, String> {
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
    let _ = w.drop(&key); // a leftover of a killed check: none is fine
    let last = scanned(w, &key, &code);
    let _ = w.drop(&key); // the next check drops it first
    last
}

/// The scan of the code files into the project `key`, each new issue said: the last line
fn scanned(w: &mut dyn CheckWorld, key: &str, code: &[String]) -> Result<String, String> {
    w.create(key)?;
    match w.scan(key, code) {
        Scan::Done => {}
        Scan::TimedOut => return Ok("Sonar: skipped, timed out".into()),
        Scan::Failed(why) => return Ok(format!("Sonar: skipped, scan failed: {}", first_line(&why))),
    }
    let same = |i: &Issue| (i.rule.clone(), i.file.clone(), i.hash.clone()); // an issue moved to another line is still the same one
    let seen: HashSet<_> = w.main_issues()?.iter().map(same).collect();
    let fresh: Vec<Issue> = w.issues(key)?.into_iter().filter(|i| code.contains(&i.file) && !seen.contains(&same(i))).collect();
    for i in &fresh {
        w.say(&format!("{} {}:{} {}", i.rule, i.file, i.line, i.message));
    }
    Ok(if fresh.is_empty() { "Sonar: clean".into() } else { format!("Sonar: {} new", fresh.len()) })
}

/// What a failed scan said: its first ERROR line, else its first plain line (no stack, WARN or INFO line), else none
pub fn scan_error(text: &str) -> String {
    let fixed = |pattern: &str| Regex::new(pattern).expect("a fixed pattern");
    let (error, stack, note) = (fixed(r"(^|\s|\[)ERROR(\s|\])"), fixed(r"^at\s"), fixed(r"^(\S+\s+)?\[?(WARN|INFO)\b"));
    let all: Vec<&str> = text.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
    let plain = || all.iter().find(|l| !stack.is_match(l) && !note.is_match(l));
    all.iter().find(|l| error.is_match(l)).or_else(plain).or(all.first()).map_or(String::new(), |l| l.to_string())
}

/// How a scan that ended went: the limit or a death by signal is timed out, any other end but 0 failed with its error line
fn scan_of(ended: &limited::Ended) -> Scan {
    match ended.status {
        _ if ended.timed_out => Scan::TimedOut,
        0 => Scan::Done,
        signal if signal < 0 => Scan::TimedOut,
        _ => Scan::Failed(Some(scan_error(&ended.log)).filter(|said| !said.is_empty()).unwrap_or("no word".into())),
    }
}

/// The issues of the pages of /api/issues/search; the CLI prints a line before the JSON
pub fn issues_of(pages: &[String]) -> Vec<Issue> {
    let text = |i: &serde_json::Value, key: &str| i[key].as_str().unwrap_or("").to_string();
    let issue = |i: &serde_json::Value| {
        let component = text(i, "component");
        let file = component.split_once(':').map_or(component.as_str(), |(_, file)| file).to_string(); // "<project>:<file>"
        let impacts = i["impacts"].as_array().map(Vec::as_slice).unwrap_or_default().iter().filter_map(|impact| impact["softwareQuality"].as_str());
        let quality = impacts.into_iter().find(|q| matches!(*q, "RELIABILITY" | "SECURITY")).unwrap_or("").to_string();
        Issue { key: text(i, "key"), quality, rule: text(i, "rule"), file, line: i["line"].as_u64().unwrap_or(0), message: text(i, "message"), hash: text(i, "hash") }
    };
    let page = |page: &String| json_from(page).and_then(|json| Some(json["issues"].as_array()?.iter().map(issue).collect::<Vec<_>>()));
    pages.iter().filter_map(page).flatten().collect()
}

/// git in `dir`: the lines it printed; a folder that is no repo is an error (git's first line), never a false "clean"
fn git(dir: &Path, args: &[&str]) -> Result<Vec<String>, String> {
    let out = Command::new("git").arg("-C").arg(dir).args(args).stdin(Stdio::null()).output().map_err(|e| format!("git: {e}"))?;
    let lines = |text: &[u8]| String::from_utf8_lossy(text).lines().filter(|l| !l.is_empty()).map(String::from).collect::<Vec<_>>();
    if !out.status.success() {
        return Err(lines(&out.stderr).into_iter().next().unwrap_or("git failed".into()));
    }
    Ok(lines(&out.stdout))
}

/// The build's folder, Docker and the server for real
pub struct Real {
    tools: PathBuf,
    root: PathBuf, // the repo's root, whatever folder was named
    sonar: PathBuf,
}

impl Real {
    /// The world of the repo that holds `folder`
    pub fn at(tools: &Path, folder: &Path) -> Result<Real, String> {
        let root = git(folder, &["rev-parse", "--show-toplevel"])?.into_iter().next().ok_or("git failed")?;
        let sonar = PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share/sonarqube-cli/bin/sonar");
        Ok(Real { tools: tools.to_path_buf(), root: PathBuf::from(root), sonar })
    }

    /// /api/projects/create or delete (the delete answers with no body)
    fn project(&self, path: &str, key: &str) -> Result<(), String> {
        let data = serde_json::json!({ "project": key, "name": key }).to_string();
        sonar_text(&self.sonar, "post", path, Some(&data)).map(|_| ())
    }

}

/// Every open issue of `project`, asked through the sonar CLI at `sonar`: the API's pages of 500, 20 at most. `more`: one more
/// query ("&impactSoftwareQualities=RELIABILITY,SECURITY"), "" for none
pub(crate) fn all_issues(sonar: &Path, project: &str, more: &str) -> Result<Vec<Issue>, String> {
    let mut pages = vec![];
    for p in 1..=MOST_PAGES {
        let path = format!("/api/issues/search?componentKeys={project}{more}&issueStatuses=OPEN,CONFIRMED&ps={PAGE}&p={p}");
        let text = sonar_text(sonar, "get", &path, None)?;
        let total = json_from(&text).and_then(|json| json["total"].as_u64()).ok_or("sonar api: no total in its answer")?;
        pages.push(text);
        if p * PAGE >= total {
            break;
        }
    }
    Ok(issues_of(&pages))
}

impl CheckWorld for Real {
    /// What the build changed, before its commit: against HEAD, the build's own start (main moves under it)
    fn changed(&mut self) -> Result<Vec<String>, String> {
        let mut files = git(&self.root, &["diff", "--name-only", "--diff-filter=d", "HEAD"])?;
        files.extend(git(&self.root, &["ls-files", "--others", "--exclude-standard"])?);
        Ok(files)
    }
    fn branch(&mut self) -> Result<String, String> {
        Ok(git(&self.root, &["branch", "--show-current"])?.into_iter().next().unwrap_or("detached".into()))
    }
    fn docker_up(&mut self) -> bool {
        sonar::Real.docker_up()
    }
    fn server_up(&mut self) -> bool {
        sonar::up_now().is_ok() // starts a stopped container
    }
    fn create(&mut self, key: &str) -> Result<(), String> {
        self.project("/api/projects/create", key)
    }
    fn drop(&mut self, key: &str) -> Result<(), String> {
        self.project("/api/projects/delete", key)
    }
    /// `sonar-rescan` of the files by this program, ended with SIGTERM at the limit (it then revokes its token)
    fn scan(&mut self, key: &str, files: &[String]) -> Scan {
        let Ok(program) = std::env::current_exe() else { return Scan::Failed("no word".into()) };
        let mut cmd = Command::new(program);
        cmd.args(["run", "sonar-rescan", "--quiet", "--project", key, "--dir"]).arg(&self.root).args(["--only", &files.join(",")]);
        cmd.env("PR_WATCH_TOOLS", &self.tools).stdin(Stdio::null());
        let ended = limited::run(&mut cmd, SCAN_LIMIT, &|| false, &mut |child| {
            // SAFETY: SIGTERM to the child this call started and still waits for
            unsafe { libc::kill(child.id() as i32, libc::SIGTERM) };
        });
        scan_of(&ended)
    }
    fn issues(&mut self, key: &str) -> Result<Vec<Issue>, String> {
        all_issues(&self.sonar, key, "")
    }
    fn main_issues(&mut self) -> Result<Vec<Issue>, String> {
        all_issues(&self.sonar, "pr-watch", "")
    }
    fn say(&mut self, line: &str) {
        println!("{line}");
    }
}

/// `sonar-check <worktree>`: exit 0 whatever the check found, 2 on a wrong call
pub fn main(tools: &Path, args: &[String]) -> i32 {
    let [folder] = args else {
        eprintln!("usage: run-queue.sh sonar-check <worktree>");
        return 2;
    };
    match Real::at(tools, Path::new(folder)) {
        Ok(mut world) => {
            sonar_check(&mut world);
        }
        Err(why) => println!("Sonar: skipped, {}", first_line(&why)),
    }
    0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failed_scan_says_its_error_line() {
        assert_eq!(scan_error("INFO start\n  at x.y\n12:00 ERROR no token\nERROR later"), "12:00 ERROR no token");
        assert_eq!(scan_error("[WARN] slow\nINFO start\nat x.y\nplain words\nmore"), "plain words"); // no ERROR: the first plain line
        assert_eq!(scan_error("INFO only\n"), "INFO only");
        assert_eq!(scan_error(""), "");
    }

    #[test]
    fn a_page_is_read_after_the_cli_s_first_line() {
        let page = "logged in as x\n{\"total\":2,\"issues\":[{\"key\":\"k1\",\"rule\":\"ts:S1\",\"component\":\"pr-watch:dev/a.ts\",\"line\":7,\"message\":\"bad\",\"hash\":\"h1\",\"impacts\":[{\"softwareQuality\":\"MAINTAINABILITY\"},{\"softwareQuality\":\"SECURITY\"}]},{\"rule\":\"ts:S2\",\"component\":\"pr-watch:dev/b.ts\"}]}";
        let found = issues_of(&[page.to_string(), "no json".to_string()]);
        assert_eq!(found[0], Issue { key: "k1".into(), quality: "SECURITY".into(), rule: "ts:S1".into(), file: "dev/a.ts".into(), line: 7, message: "bad".into(), hash: "h1".into() });
        assert_eq!(found[1], Issue { rule: "ts:S2".into(), file: "dev/b.ts".into(), ..Issue::default() }); // a missing line is 0, no impact no quality
        assert_eq!(found.len(), 2);
    }

    #[test]
    fn a_scan_s_end_is_done_timed_out_or_failed() {
        let ended = |status: i32, timed_out: bool, log: &str| limited::Ended { status, timed_out, stopped: false, log: log.into() };
        assert_eq!(scan_of(&ended(0, false, "")), Scan::Done);
        assert_eq!(scan_of(&ended(143, true, "")), Scan::TimedOut); // ended at the limit
        assert_eq!(scan_of(&ended(-15, false, "")), Scan::TimedOut); // a signal ended it
        assert_eq!(scan_of(&ended(3, false, "Docker not running\n")), Scan::Failed("Docker not running".into()));
        assert_eq!(scan_of(&ended(1, false, "")), Scan::Failed("no word".into()));
    }

    #[test]
    fn the_key_s_branch_part_is_cut_at_200() {
        assert_eq!(project_key(&"a".repeat(300)).len(), "pr-watch-build-".len() + 200);
        assert!(is_code("dev/a.tsx") && is_code("x.html") && !is_code("src/a.rs") && !is_code("README.md") && !is_code("ts"));
    }
}
