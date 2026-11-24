// A check's log read for the Check log part (reader/checklog.rs): the last 30 lines and how many are not shown, the failed
// cargo tests first, a log that is gone, and the last step that has a log. Made-up files in a temp folder.
use prw_dev::reader::checklog::read;
use prw_dev::reader::stagelog::Opens;
use std::path::Path;

// the temp folder goes when the test ends, a failed one included
struct Dir(std::path::PathBuf);
impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
impl std::ops::Deref for Dir {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

/// A tools folder with these logs under sessions/, in a temp folder of its own
fn world(name: &str, files: &[(&str, String)]) -> Dir {
    let dir = std::env::temp_dir().join(format!("checklog-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("sessions")).expect("sessions");
    for (name, text) in files {
        std::fs::write(dir.join("sessions").join(name), text).expect("a log");
    }
    Dir(dir)
}

fn logs(pairs: &[(&str, &str)]) -> Opens {
    Opens::files(
        &pairs
            .iter()
            .map(|(a, b)| (a.to_string(), format!("sessions/{b}")))
            .collect::<Vec<_>>(),
    )
}

fn numbered(n: usize) -> String {
    (1..=n).map(|i| format!("line {i}\n")).collect()
}

#[test]
fn a_long_log_shows_its_last_30_and_counts_the_rest() {
    let dir = world("long", &[("tools-check-oak.log", numbered(412))]);
    let got = read(&dir, &logs(&[("check", "tools-check-oak.log")]), None).expect("a log");
    assert_eq!((got.cut, got.log.len()), (382, 30));
    assert_eq!(
        (got.log[0].as_str(), got.log[29].as_str()),
        ("line 383", "line 412")
    );
}

#[test]
fn a_failed_cargo_log_shows_its_failures_first() {
    let text = "running 2 tests\n        FAIL [   0.2s] ( 1/2) prw tests::the_ash\n  stdout ───\n\nthread 'tests::the_ash' panicked at src/a.rs:4:5:\nassertion failed: ash\n        FAIL [   0.3s] ( 2/2) prw tests::the_elm\nthread 'tests::the_elm' panicked at src/b.rs:9:1:\nelm is not oak\n";
    let dir = world("cargo", &[("cargo-abc1234.log", text.into())]);
    let got = read(&dir, &logs(&[("cargo tests", "cargo-abc1234.log")]), None).expect("a log");
    let names: Vec<&str> = got.failed.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["prw::tests::the_ash", "prw::tests::the_elm"]);
    assert!(
        got.failed[0]
            .lines
            .iter()
            .any(|l| l.contains("assertion failed: ash")),
        "{:?}",
        got.failed[0].lines
    );
    assert!(got.failed[1]
        .lines
        .iter()
        .any(|l| l.contains("elm is not oak")));
}

#[test]
fn no_log_file_reads_as_log_removed() {
    let dir = world("none", &[]);
    assert!(read(&dir, &logs(&[("check", "tools-check-oak.log")]), None).is_none());
    assert!(read(Path::new("/nonexistent-folder"), &Opens::default(), None).is_none());
}

#[test]
fn the_last_step_that_has_a_log_is_shown() {
    let dir = world(
        "last",
        &[
            ("syntax-abc1234.log", "parsed\n".into()),
            ("cargo-abc1234.log", "fmt\n".into()),
        ],
    );
    let all = logs(&[
        ("scripts", "syntax-abc1234.log"),
        ("docs", "docs-abc1234.log"),
        ("cargo tests", "cargo-abc1234.log"),
    ]);
    let got = read(&dir, &all, None).expect("a log");
    assert_eq!(
        (got.step.as_str(), got.steps.as_slice()),
        (
            "cargo tests",
            &["scripts".to_string(), "cargo tests".to_string()][..]
        )
    );
    let picked = read(&dir, &all, Some("scripts")).expect("a log");
    assert_eq!(
        (picked.step.as_str(), picked.log.as_slice()),
        ("scripts", &["parsed".to_string()][..])
    );
}

// nextest's word for a test whose program could not start is XFAIL (the tools check of 2026-11-11: "Malformed Mach-o file")
#[test]
fn a_test_that_could_not_start_is_a_failure_too() {
    let text = "       XFAIL [   0.002s] (  77/1186) prw-dev::board an_opened_row\n  execfail ─\n    error spawning child process\n";
    let dir = world("xfail", &[("cargo-abc1234.log", text.into())]);
    let got = read(&dir, &logs(&[("cargo tests", "cargo-abc1234.log")]), None).expect("a log");
    let names: Vec<&str> = got.failed.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["prw-dev::board::an_opened_row"]);
}
