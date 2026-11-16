// The clone's own notes go to main by themselves (it was runner/ts/notesworld.mjs; world.rs's `take_main` calls it): edits
// under dev/memory and dev/notes (Claude's memory files and the notes, written in the clone by hand) are committed as one plain
// commit in a worktree at main and pushed, so they never keep the clone from taking main (the maintainer, 2026-10-22: "yes").
// Only those two folders, never another path. A file main changed meanwhile is merged with the clone's edits (git merge-file,
// the base is the clone's HEAD; dev/memory/checks.md, a table of rows, keeps both sides' rows). A same line changed on both
// sides, or a deletion against a change, is not overwritten: the edits stay as they were, and that is the wait's reason.
use crate::queue::Queue;
use crate::ship::world::quiet_git;
use std::fs;
use std::path::Path;

pub const NOTES_COMMIT: &str = "Memory and notes, from the clone";
const BASE: &str = ".notes-base"; // the merge's base, in the worktree while one file is merged

/// One of the clone's edited or new files, its path from the repo's root
struct Edit {
    path: String,
    fresh: bool,
}

/// The clone's edited or new files under `dirs` (git status --porcelain, from the repo's root)
fn edited(q: &Queue, dirs: &[String]) -> Vec<Edit> {
    let args: Vec<&str> = ["status", "--porcelain", "-uall", "--"].into_iter().chain(dirs.iter().map(String::as_str)).collect();
    let lines = q.branch.run(&q.branch.repo, &args, "").stdout;
    lines.lines().filter_map(|line| Some(Edit { path: line.get(3..).filter(|path| !path.is_empty())?.to_string(), fresh: line.starts_with("??") })).collect()
}

/// The clone's edits to `e` merged into main's copy in `tree`; false on a conflict or a deletion on either side
fn merged_in(q: &Queue, tree: &Path, e: &Edit) -> bool {
    let (mine, theirs, base) = (q.branch.repo.join(&e.path), tree.join(&e.path), tree.join(BASE));
    if !mine.exists() || !theirs.exists() {
        return false;
    }
    let was = if e.fresh { String::new() } else { q.branch.run(&q.branch.repo, &["show", &format!("HEAD:{}", e.path)], "").stdout };
    let _ = fs::write(&base, was);
    let union: &[&str] = if e.path.ends_with("memory/checks.md") { &["--union"] } else { &[] };
    let files = [&theirs, &base, &mine].map(|file| file.display().to_string());
    let merged = q.branch.run(tree, &[&["merge-file"], union, &files.each_ref().map(String::as_str)[..]].concat(), "").ok();
    let _ = fs::remove_file(&base);
    merged
}

/// The clone's files copied, merged or removed in `tree`, committed there and pushed: "" or why not
fn committed(q: &Queue, dirs: &[String], main: &str, tree: &Path, files: &[Edit]) -> String {
    for e in files {
        let moved = if e.fresh { q.branch.run(&q.branch.repo, &["cat-file", "-e", &format!("{main}:{}", e.path)], "").ok() } else { !q.branch.run(&q.branch.repo, &["diff", "--quiet", "HEAD", main, "--", &e.path], "").ok() }; // main changed this file meanwhile
        let (mine, theirs) = (q.branch.repo.join(&e.path), tree.join(&e.path));
        if moved {
            if !merged_in(q, tree, e) {
                return format!("your edits to {} in the clone clash with main", e.path);
            }
        } else if mine.exists() {
            let _ = theirs.parent().map(fs::create_dir_all);
            let _ = fs::copy(&mine, &theirs);
        } else {
            let _ = fs::remove_file(&theirs);
        }
    }
    let add: Vec<&str> = ["add", "-A", "--"].into_iter().chain(dirs.iter().map(String::as_str)).collect();
    if !q.branch.run(tree, &add, "").ok() || !q.branch.run(tree, &["commit", "-q", "-m", NOTES_COMMIT], "").ok() {
        return "the clone's notes could not be committed".to_string();
    }
    if !quiet_git(q, tree, &["push", "-q", "origin", "HEAD:main"], true) {
        return "the clone's notes could not be pushed to main".to_string();
    }
    String::new()
}

/// `q`: the clone's queue (its git), `dirs`: its memory and notes folders from the repo's root, `main`: main as last fetched,
/// `tree`: a worktree's place for the commit. "" when there was nothing to commit or it is on main; else why it could not
pub fn notes_to_main(q: &Queue, dirs: &[String], main: &str, tree: &Path) -> String {
    let files = edited(q, dirs);
    if files.is_empty() {
        return String::new();
    }
    let place = tree.display().to_string();
    if tree.is_dir() {
        q.branch.run(&q.branch.repo, &["worktree", "remove", "--force", &place], "");
    }
    let _ = tree.parent().map(fs::create_dir_all);
    if !q.branch.run(&q.branch.repo, &["worktree", "add", "-q", "--detach", &place, main], "").ok() {
        return "no worktree for the clone's notes".to_string();
    }
    let why = committed(q, dirs, main, tree, &files);
    q.branch.run(&q.branch.repo, &["worktree", "remove", "--force", &place], "");
    if !why.is_empty() {
        return why;
    }
    for e in &files {
        // main has them now: the clone's copies make way for the fast-forward
        if e.fresh {
            let _ = fs::remove_file(q.branch.repo.join(&e.path));
        } else {
            q.branch.run(&q.branch.repo, &["checkout", "-q", "HEAD", "--", &e.path], "");
        }
    }
    String::new()
}
