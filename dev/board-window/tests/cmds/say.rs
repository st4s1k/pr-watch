use prw_dev::cmds::livestream::parse_step;
use prw_dev::cmds::say::Say;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};

static TEST_NUM: AtomicU32 = AtomicU32::new(0);

struct Home(PathBuf);

impl Home {
    fn new() -> Self {
        let dir = std::env::temp_dir().join(format!(
            "prw-dev-say-{}-{}",
            std::process::id(),
            TEST_NUM.fetch_add(1, Ordering::SeqCst)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("state")).unwrap();
        Self(dir)
    }

    fn tools(&self) -> &Path {
        &self.0
    }

    fn queue_log(&self) -> String {
        fs::read_to_string(self.0.join("state/queue.log")).unwrap_or_default()
    }

    fn live_log(&self) -> String {
        fs::read_to_string(self.0.join("state/live.log")).unwrap_or_default()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn words(list: &[&str]) -> Vec<String> {
    list.iter().map(|s| (*s).to_string()).collect()
}

#[test]
fn say_bugs_with_by_writes_queue_log_and_live_log() {
    let home = Home::new();
    let code = Say::main(home.tools(), &words(&["bugs", "--by", "agy", "test red"]));
    assert_eq!(code, 0);

    let queue = home.queue_log();
    let q_lines: Vec<&str> = queue.lines().collect();
    assert_eq!(q_lines.len(), 1, "{queue}");
    assert!(q_lines[0].ends_with(" [bugs] agy: test red"), "{queue}");

    let live = home.live_log();
    let l_lines: Vec<&str> = live.lines().collect();
    assert_eq!(l_lines.len(), 1, "{live}");
    assert_eq!(
        parse_step(l_lines[0]),
        Some((&l_lines[0][..5], "say", "[bugs] agy: test red")),
        "{live}"
    );
    assert!(
        l_lines[0].ends_with(" say    [bugs] agy: test red"),
        "{live}"
    );
}

#[test]
fn say_without_by_defaults_to_agent() {
    let home = Home::new();
    let code = Say::main(home.tools(), &words(&["bugs", "built"]));
    assert_eq!(code, 0);

    let queue = home.queue_log();
    let q_lines: Vec<&str> = queue.lines().collect();
    assert_eq!(q_lines.len(), 1, "{queue}");
    assert!(q_lines[0].ends_with(" [bugs] agent: built"), "{queue}");

    let live = home.live_log();
    let l_lines: Vec<&str> = live.lines().collect();
    assert_eq!(l_lines.len(), 1, "{live}");
    assert!(
        l_lines[0].ends_with(" say    [bugs] agent: built"),
        "{live}"
    );
}

#[test]
fn say_queue_lane_has_no_tag() {
    let home = Home::new();
    let code = Say::main(home.tools(), &words(&["queue", "checks green"]));
    assert_eq!(code, 0);

    let queue = home.queue_log();
    let q_lines: Vec<&str> = queue.lines().collect();
    assert_eq!(q_lines.len(), 1, "{queue}");
    let body = q_lines[0].get(17..).unwrap_or("");
    assert_eq!(body, "agent: checks green", "{queue}");

    let live = home.live_log();
    let l_lines: Vec<&str> = live.lines().collect();
    assert_eq!(l_lines.len(), 1, "{live}");
    assert!(
        l_lines[0].ends_with(" say    agent: checks green"),
        "{live}"
    );
}

#[test]
fn say_rejects_bad_lane_blank_line_or_missing_line() {
    for bad in [
        &["app", "hi"][..],
        &["tests", "hi"],
        &["groom", "hi"],
        &["bugs"],
        &["bugs", "   "],
        &["bugs", "--by", "agy"],
        &["bugs", "--by", " ", "hi"],
        &[],
    ] {
        let home = Home::new();
        let code = Say::main(home.tools(), &words(bad));
        assert_eq!(code, 1, "expected 1 for {bad:?}");
        assert!(home.queue_log().is_empty(), "wrote queue.log for {bad:?}");
        assert!(home.live_log().is_empty(), "wrote live.log for {bad:?}");
    }
}
