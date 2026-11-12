// The two looks after a run, for real: the SonarWorld and the VendorWorld of the tests job's `Real`. SonarQube's: origin/main's
// commit, state/sonar-seen.json, the scan (this program's `run sonar-rescan --quiet`, 30 min at most), the issues asked of the
// server through the sonar CLI, the commit messages since the last scan, an issue marked false positive on the server, the Tests
// heading's line in tests-job.json. The bundled files': the list and the files in the release's own dashboard/vendor/ (the test
// checkout), and OSV-Scanner on a lock file in a temp folder (it exits 1 when it finds holes). Twin of runner/ts/sonarworld.mjs
// and vendorworld.mjs, which are gone.
use super::sonarlook::{Scan, Seen, SonarWorld};
use super::state;
use super::vendor::{Osv, VendorWorld, Vendored};
use super::world::Real;
use crate::cmds::files::{pretty, put_beside};
use crate::cmds::limited;
use crate::cmds::sonarcheck::{all_issues, scan_error, Issue};
use crate::cmds::sonarscan::{sonar_api, sonar_text};
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::time::Duration;

const STARTED: &str = "sonar: started its stopped container"; // what the scan says when it started the server's container
const SCAN_LIMIT: Duration = Duration::from_secs(30 * 60); // a scan that takes longer is stuck (Docker hung): scan failed
const SEEN: &str = "sonar-seen.json";
const OPEN: &str = "/api/issues/search?componentKeys=pr-watch&issueStatuses=OPEN,CONFIRMED";

fn sonar() -> PathBuf {
    PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(".local/share/sonarqube-cli/bin/sonar")
}

impl SonarWorld for Real {
    fn main_commit(&mut self) -> String {
        self.ship.git(&["rev-parse", "origin/main"]).stdout.trim().to_string()
    }

    fn seen(&mut self) -> Option<Seen> {
        let kept: Value = serde_json::from_str(&fs::read_to_string(self.ship.state(SEEN)).ok()?).ok()?;
        let keys = kept["keys"].as_array()?.iter().filter_map(|key| key.as_str().map(String::from)).collect();
        let text = |key: &str| kept[key].as_str().unwrap_or("").to_string();
        Some(Seen { keys, commit: text("commit"), at: text("at") })
    }

    /// Never half a file
    fn save_seen(&mut self, seen: &Seen) {
        let _ = put_beside(&self.ship.state(SEEN), &pretty(&json!({ "keys": seen.keys, "commit": seen.commit, "at": seen.at })));
    }

    /// Exit 3 is skipped: Docker or the server is down. Ended with SIGTERM at the limit (it then revokes its token)
    fn scan(&mut self) -> Scan {
        let Ok(program) = std::env::current_exe() else { return Scan { failed: Some("no word".to_string()), ..Scan::default() } };
        let mut scan = Command::new(program);
        scan.args(["run", "sonar-rescan", "--quiet"]).env("PR_WATCH_TOOLS", &self.ship.q.tools).stdin(Stdio::null());
        let ended = limited::run(&mut scan, SCAN_LIMIT, &|| false, &mut |child| {
            // SAFETY: SIGTERM to the child this call started and still waits for
            unsafe { libc::kill(child.id() as i32, libc::SIGTERM) };
        });
        let note = ended.log.contains(STARTED).then(|| STARTED.to_string());
        let said = Some(scan_error(&ended.log)).filter(|said| !said.is_empty());
        match ended.status {
            _ if ended.timed_out => Scan { failed: Some("the scan took more than 30 min".to_string()), note, ..Scan::default() },
            0 => Scan { note, ..Scan::default() },
            3 => Scan { skipped: Some(said.unwrap_or("no word".to_string())), note, ..Scan::default() },
            _ => Scan { failed: Some(said.unwrap_or("no word".to_string())), note, ..Scan::default() },
        }
    }

    fn issues(&mut self) -> Result<Vec<Issue>, String> {
        all_issues(&sonar(), "pr-watch", "&impactSoftwareQualities=RELIABILITY,SECURITY")
    }

    fn maintainability(&mut self) -> Result<u64, String> {
        let answer = sonar_api(&sonar(), "get", &format!("{OPEN}&impactSoftwareQualities=MAINTAINABILITY&ps=1"), None)?;
        answer["total"].as_u64().ok_or("sonar api: no total in its answer".to_string())
    }

    fn messages(&mut self, from: &str, to: &str) -> Vec<String> {
        if from.is_empty() {
            return vec![];
        }
        let log = self.ship.git(&["log", "--format=%B%x00", &format!("{from}..{to}")]);
        if !log.ok() {
            return vec![]; // `from` is gone from main
        }
        log.stdout.split('\0').filter(|message| !message.trim().is_empty()).map(String::from).collect()
    }

    /// The comment first: a refused mark then leaves only a comment
    fn mark_false(&mut self, key: &str, why: &str) -> Result<(), String> {
        sonar_text(&sonar(), "post", "/api/issues/add_comment", Some(&json!({ "issue": key, "text": why }).to_string()))?;
        sonar_text(&sonar(), "post", "/api/issues/do_transition", Some(&json!({ "issue": key, "transition": "falsepositive" }).to_string())).map(|_| ())
    }

    fn sonar_line(&mut self, text: &str) {
        state::sonar_line(&self.ship.state("tests-job.json"), text);
    }
}

impl VendorWorld for Real {
    fn vendor_files(&mut self) -> Result<(Vec<Vendored>, Vec<String>), String> {
        let dir = self.test().join("dashboard/vendor");
        if !dir.exists() {
            return Ok((vec![], vec![])); // a release with no such folder: nothing to look at
        }
        let list = fs::read_to_string(dir.join("VENDORED.json")).map_err(|e| format!("dashboard/vendor/VENDORED.json: {e}"))?;
        let listed = serde_json::from_str(&list).map_err(|e| format!("dashboard/vendor/VENDORED.json: {e}"))?;
        let files = fs::read_dir(&dir).map_err(|e| format!("dashboard/vendor: {e}"))?;
        Ok((listed, files.flatten().filter_map(|entry| entry.file_name().into_string().ok()).collect()))
    }

    fn osv(&mut self, lock: &str) -> Osv {
        let work = std::env::temp_dir().join(format!("osv-{}", std::process::id()));
        let file = work.join("package-lock.json");
        if let Err(why) = fs::create_dir_all(&work).and_then(|()| fs::write(&file, lock)) {
            return Osv::Failed(format!("{}: {why}", file.display()));
        }
        let ran = Command::new("osv-scanner").args(["--format", "json", "-L"]).arg(&file).stdin(Stdio::null()).output();
        let _ = fs::remove_dir_all(&work);
        match ran {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Osv::Missing,
            Err(e) => Osv::Failed(e.to_string()),
            Ok(out) if matches!(out.status.code(), Some(0 | 1)) => Osv::Json(String::from_utf8_lossy(&out.stdout).to_string()),
            Ok(out) => {
                let said = String::from_utf8_lossy(&out.stderr);
                let exit = format!("exit {}", out.status.code().map_or("null".to_string(), |code| code.to_string()));
                Osv::Failed(said.lines().find(|line| !line.trim().is_empty()).map_or(exit, String::from))
            }
        }
    }
}
