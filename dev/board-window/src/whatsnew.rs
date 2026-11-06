// What the devboard tells after it updated (the maintainer, 2026-11-05: "would be nice to se what's chaged somewhere"). At
// start the window reads the last commit it showed from state/.board-built, writes its own, and lists the subjects of the
// program commits between them (the window files stamp.rs counts) as one note in Notifications. A commit subject is the queue
// item's title. No file before is no note, as the app's first install has no What's new.
use crate::stamp;
use std::path::Path;
use std::process::Command;

/// The commit the last window showed, kept in the tools folder's state
const FILE: &str = "state/.board-built";

/// The note's key (it is marked seen by it) and the titles, newest first
pub struct News {
    pub key: String,
    pub titles: Vec<String>,
}

/// The program commits since the commit kept before, once; the file then holds `built`. None while no commit is kept, it is
/// the same or git cannot say
pub fn read(tools: &Path, built: Option<&str>) -> Option<News> {
    let built = built?;
    let file = tools.join(FILE);
    let before = std::fs::read_to_string(&file)
        .ok()
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty());
    if before.as_deref() != Some(built) {
        let _ = std::fs::create_dir_all(tools.join("state"));
        let _ = std::fs::write(&file, built);
    }
    let before = before.filter(|b| b != built)?;
    let out = Command::new("git")
        .arg("-C")
        .arg(tools.join("board-window"))
        .args(["log", "--format=%s", &format!("{before}..{built}"), "--"])
        .args(stamp::window_from())
        .output()
        .ok()
        .filter(|o| o.status.success())?;
    let titles: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_string)
        .collect();
    (!titles.is_empty()).then(|| News {
        key: format!("built:{built}"),
        titles,
    })
}

/// The note's first line
pub fn head(n: usize) -> String {
    format!(
        "Devboard updated: {n} {}",
        if n == 1 { "change" } else { "changes" }
    )
}
