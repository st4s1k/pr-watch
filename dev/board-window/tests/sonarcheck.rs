// The build's SonarQube check (src/cmds/sonarcheck.rs) on a made-up world: a new issue in a changed file prints its line
// and "Sonar: 1 new", a clean scan says clean, Docker down, the server down, the time limit, a scan error and a refusing
// server say skipped, a docs-only change says clean (no code) without asking Docker, and the throwaway project is deleted
// every time. Then the real world's changed files, in a git repo of its own.
mod common;

use prw_dev::cmds::sonarcheck::{project_key, sonar_check, CheckWorld, Issue, Real, Scan};
use prw_dev::Error;
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;

fn issue(rule: &str, file: &str, hash: &str, line: u64) -> Issue {
    Issue {
        rule: rule.into(),
        file: file.into(),
        line,
        message: "bad".into(),
        hash: hash.into(),
        ..Issue::default()
    }
}

/// Git, Docker and the server as made up
struct Made {
    changed: Vec<String>,
    docker: bool,
    server: bool,
    scan: fn() -> Scan,
    found: Result<Vec<Issue>, &'static str>,
    main: Vec<Issue>,
    lines: Vec<String>,
    projects: BTreeSet<String>,
    scanned: Vec<Vec<String>>,
    asked: Vec<&'static str>,
}

fn made() -> Made {
    Made {
        changed: vec!["dev/a.ts".into(), "README.md".into()],
        docker: true,
        server: true,
        scan: || Scan::Done,
        found: Ok(vec![]),
        main: vec![],
        lines: vec![],
        projects: BTreeSet::new(),
        scanned: vec![],
        asked: vec![],
    }
}

impl CheckWorld for Made {
    fn changed(&mut self) -> Result<Vec<String>, Error> {
        Ok(self.changed.clone())
    }
    fn branch(&mut self) -> Result<String, Error> {
        Ok("tools/a b".into())
    }
    fn docker_up(&mut self) -> bool {
        self.asked.push("docker");
        self.docker
    }
    fn server_up(&mut self) -> bool {
        self.server
    }
    fn create(&mut self, key: &str) -> Result<(), Error> {
        self.projects.insert(key.into());
        Ok(())
    }
    fn drop(&mut self, key: &str) -> Result<(), Error> {
        if self.projects.remove(key) {
            Ok(())
        } else {
            Err(Error::Failed("no such project".into()))
        } // a first drop finds none: not read
    }
    fn scan(&mut self, _: &str, files: &[String]) -> Scan {
        self.scanned.push(files.to_vec());
        (self.scan)()
    }
    fn issues(&mut self, _: &str) -> Result<Vec<Issue>, Error> {
        self.found.clone().map_err(|why| Error::Failed(why.into()))
    }
    fn main_issues(&mut self) -> Result<Vec<Issue>, Error> {
        Ok(self.main.clone())
    }
    fn say(&mut self, line: &str) {
        self.lines.push(line.into());
    }
}

#[test]
fn a_new_issue_prints_its_line() {
    let found = vec![
        issue("r1", "dev/a.ts", "h1", 7),
        issue("r2", "dev/b.ts", "h1", 7),
        issue("r3", "dev/a.ts", "h9", 7),
    ];
    let mut w = Made {
        found: Ok(found),
        main: vec![issue("r3", "dev/a.ts", "h9", 3)],
        ..made()
    }; // r2: a file not changed; r3: on main at another line
    assert_eq!(sonar_check(&mut w), "Sonar: 1 new");
    assert_eq!(w.lines, ["r1 dev/a.ts:7 bad", "Sonar: 1 new"]);
    assert_eq!(w.scanned, [["dev/a.ts"]]);
    assert!(w.projects.is_empty());

    let mut clean = made();
    assert_eq!(sonar_check(&mut clean), "Sonar: clean");
    assert_eq!(clean.lines, ["Sonar: clean"]);
    assert!(clean.projects.is_empty());
}

#[test]
fn each_skip_says_why_and_leaves_no_project() {
    let mut down = Made {
        docker: false,
        ..made()
    };
    assert_eq!(sonar_check(&mut down), "Sonar: skipped, Docker not running");
    assert!(down.scanned.is_empty() && down.projects.is_empty());

    let mut no_server = Made {
        server: false,
        ..made()
    };
    assert_eq!(
        sonar_check(&mut no_server),
        "Sonar: skipped, SonarQube not running"
    );
    assert!(no_server.scanned.is_empty() && no_server.projects.is_empty());

    let mut slow = Made {
        scan: || Scan::TimedOut,
        ..made()
    };
    assert_eq!(sonar_check(&mut slow), "Sonar: skipped, timed out");
    assert!(slow.projects.is_empty());

    let mut failed = Made {
        scan: || Scan::Failed("no token\nmore".into()),
        ..made()
    };
    assert_eq!(
        sonar_check(&mut failed),
        "Sonar: skipped, scan failed: no token"
    );
    assert!(failed.projects.is_empty());

    let mut refused = Made {
        found: Err("server said no\nmore"),
        ..made()
    };
    assert_eq!(sonar_check(&mut refused), "Sonar: skipped, server said no");
    assert_eq!(refused.lines, ["Sonar: skipped, server said no"]);
    assert!(refused.projects.is_empty());
}

#[test]
fn a_docs_only_change_is_clean_and_asks_nothing() {
    let mut w = Made {
        changed: vec!["README.md".into(), "specs/x.md".into()],
        ..made()
    };
    assert_eq!(sonar_check(&mut w), "Sonar: clean (no code)");
    assert!(w.scanned.is_empty() && w.asked.is_empty());
    assert_eq!(project_key("tools/a b"), "pr-watch-build-tools-a-b");
}

#[test]
fn the_real_changed_files() {
    let root =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("sonarcheck-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(root.join("sub")).unwrap();
    let git = |args: &[&str]| common::git(&root, &common::ago(0), args);
    git(&["init", "-q"]);
    for name in ["a.ts", "b.ts", "sub/c.py"] {
        fs::write(root.join(name), "x\n").unwrap();
    }
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "one"]);
    fs::write(root.join("a.ts"), "y\n").unwrap(); // a staged edit
    fs::write(root.join("new.mjs"), "z\n").unwrap(); // a new file
    fs::remove_file(root.join("b.ts")).unwrap(); // a deleted file: left out
    git(&["add", "a.ts"]);
    let mut changed = Real::at(Path::new("."), &root.join("sub"))
        .unwrap()
        .changed()
        .unwrap(); // from any folder of the repo
    changed.sort();
    assert_eq!(changed, ["a.ts", "new.mjs"]);
    assert!(Real::at(Path::new("."), Path::new("/")).is_err()); // no repo: "skipped", never a false "clean"
    let _ = fs::remove_dir_all(&root);
}
