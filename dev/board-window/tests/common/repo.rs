use super::Tools;
use std::path::Path;

pub fn ago(minutes: i64) -> String {
    let t = jiff::Zoned::now() - jiff::SignedDuration::from_mins(minutes);
    t.strftime("%Y-%m-%dT%H:%M:%S%:z").to_string()
}

pub fn git(dir: &Path, when: &str, args: &[&str]) -> String {
    let out = std::process::Command::new("git")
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
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

pub fn tagged_repo(t: &Tools, first: (&str, &str), later: &[(&str, &str)]) -> Vec<String> {
    let dir = t.path().parent().unwrap();
    let commit = |(file, message): &(&str, &str)| {
        std::fs::write(dir.join(file), message).unwrap();
        git(dir, &ago(0), &["add", file]);
        git(dir, &ago(0), &["commit", "-q", "-m", message]);
        git(dir, &ago(0), &["rev-parse", "HEAD"])
    };
    let one = commit(&first);
    git(dir, &ago(0), &["tag", "v1.2.3"]);
    std::iter::once(one)
        .chain(later.iter().map(commit))
        .collect()
}

pub fn commit_files(t: &Tools, subject: &str, files: &[(&str, &str)]) -> String {
    commit_at(t, &ago(0), subject, files)
}

pub fn commit_at(t: &Tools, when: &str, subject: &str, files: &[(&str, &str)]) -> String {
    let dir = t.path().parent().unwrap();
    for (name, text) in files {
        std::fs::create_dir_all(dir.join(name).parent().unwrap()).unwrap();
        std::fs::write(dir.join(name), text).unwrap();
        git(dir, when, &["add", name]);
    }
    git(dir, when, &["commit", "-q", "-m", subject]);
    git(dir, when, &["rev-parse", "HEAD"])
}

pub fn tag_head(t: &Tools, tag: &str) {
    let dir = t.path().parent().unwrap();
    git(dir, &ago(0), &["tag", tag]);
}

pub fn commit_by(t: &Tools, author: &str, committer: &str, subject: &str) -> String {
    let dir = t.path().parent().unwrap();
    git(
        dir,
        committer,
        &[
            "commit",
            "-q",
            "--allow-empty",
            "--date",
            author,
            "-m",
            subject,
        ],
    );
    git(dir, committer, &["rev-parse", "HEAD"])
}
