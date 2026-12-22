use prw_dev::queue::Queue;
use prw_dev::ship::clash::Clash;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

const RETIRED: &str = "crates/ticket-workflow/tests/testsuite/code_shape.json";

struct Planted {
    dir: PathBuf,
}

impl Planted {
    fn new(name: &str) -> Planted {
        let dir = std::env::temp_dir().join(format!("clash-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let planted = Planted { dir };
        planted.git(&["init", "-q", "-b", "main"]);
        for pair in [
            ("user.name", "t"),
            ("user.email", "t@example.invalid"),
            ("commit.gpgsign", "false"),
            ("core.hooksPath", "/dev/null"),
        ] {
            planted.git(&["config", pair.0, pair.1]);
        }
        planted
    }

    fn git(&self, args: &[&str]) -> Option<String> {
        let out = Command::new("git")
            .arg("-C")
            .arg(&self.dir)
            .args(args)
            .env_remove("GIT_DIR")
            .env_remove("GIT_INDEX_FILE")
            .output()
            .unwrap();
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    }

    fn commit(&self, files: &[(&str, &str)], message: &str) {
        for (path, text) in files {
            let file = self.dir.join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        assert!(self.git(&["add", "-A"]).is_some());
        assert!(self.git(&["commit", "-q", "-m", message]).is_some());
    }

    fn queue(&self) -> Queue {
        Queue::new(
            &self.dir,
            self.dir.clone(),
            PathBuf::from("git"),
            Duration::from_secs(60),
        )
    }
}

impl Drop for Planted {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

#[test]
fn the_merge_drivers_are_the_programs_own_parts() {
    let pairs = Clash::drivers(Path::new("/t"));
    let lines: Vec<&String> = pairs
        .iter()
        .filter(|pair| pair.contains(".driver=/"))
        .collect();
    assert_eq!(lines, ["merge.changelog.driver=/t/board-window/target/release/prw-dev run changelog-merge %O %A %B"]);
}

#[test]
fn a_replayed_branch_that_changed_the_retired_count_file_keeps_it_deleted_and_its_other_work() {
    let planted = Planted::new("retired");
    planted.commit(&[(RETIRED, "{\"a\": 5}\n"), ("x.txt", "one\n")], "base");
    planted.git(&["checkout", "-q", "-b", "branch"]).unwrap();
    planted.commit(
        &[(RETIRED, "{\"a\": 4}\n"), ("work.txt", "mine\n")],
        "branch",
    );
    planted.git(&["checkout", "-q", "main"]).unwrap();
    assert!(planted.git(&["rm", "-q", RETIRED]).is_some());
    assert!(planted
        .git(&["commit", "-q", "-m", "main drops the file"])
        .is_some());
    planted.git(&["checkout", "-q", "branch"]).unwrap();
    assert!(
        planted.git(&["rebase", "-q", "main"]).is_none(),
        "the replay clashes"
    );
    let status = planted.git(&["status", "--porcelain"]).unwrap();
    assert!(
        status.contains("DU"),
        "deleted by us, changed by them: {status}"
    );

    assert!(Clash::pictures(&planted.queue(), &planted.dir));

    assert!(!planted.dir.join(RETIRED).exists());
    assert_eq!(
        fs::read_to_string(planted.dir.join("work.txt")).unwrap(),
        "mine\n"
    );
    assert_eq!(planted.git(&["status", "--porcelain"]).unwrap(), "");
    assert_eq!(
        planted.git(&["log", "--format=%s", "main..HEAD"]).unwrap(),
        "branch"
    );
}

#[test]
fn a_clash_on_any_other_file_is_still_left_to_a_session() {
    let planted = Planted::new("other");
    planted.commit(&[("x.txt", "one\n")], "base");
    planted.git(&["checkout", "-q", "-b", "branch"]).unwrap();
    planted.commit(&[("x.txt", "mine\n")], "branch");
    planted.git(&["checkout", "-q", "main"]).unwrap();
    planted.commit(&[("x.txt", "theirs\n")], "main");
    planted.git(&["checkout", "-q", "branch"]).unwrap();
    assert!(planted.git(&["rebase", "-q", "main"]).is_none());

    assert!(!Clash::pictures(&planted.queue(), &planted.dir));
}
