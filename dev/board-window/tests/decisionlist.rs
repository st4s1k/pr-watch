use crate::common::Tools;
use prw_dev::decisionlist::DecisionList;
use std::fs;
use std::path::Path;
use std::process::Command;

fn the_repo() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
}

fn said_by(command: &str) -> Vec<String> {
    let out = Command::new("sh").args(["-c", command]).output().unwrap();
    assert!(
        out.status.success(),
        "{command}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .map(String::from)
        .collect()
}

fn git(repo: &Path, args: &[&str]) {
    let done = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .status()
        .unwrap();
    assert!(done.success(), "{args:?}");
}

fn titles_in_force(repo: &Path) -> Vec<String> {
    let mut titles: Vec<String> = fs::read_dir(repo.join("decisions"))
        .unwrap()
        .map(|entry| fs::read_to_string(entry.unwrap().path()).unwrap())
        .filter(|file| file.lines().any(|l| l == "state: in force"))
        .map(|file| {
            let heading = file.lines().find_map(|l| l.strip_prefix("# "));
            heading.unwrap().to_string()
        })
        .collect();
    titles.sort();
    titles
}

#[test]
fn the_command_lists_the_title_of_every_decision_in_force_and_no_other() {
    let mut listed = said_by(&DecisionList::titles_in(the_repo()));
    listed.sort();
    assert_eq!(listed, titles_in_force(the_repo()));
}

#[test]
fn the_words_of_a_title_find_its_file_whatever_the_file_is_called() {
    let command = DecisionList::file_of_a_title_in(the_repo()).replace(
        "<some words of the title>",
        "needs neither acli nor gh (2026-12-08)",
    );
    let file = the_repo().join("decisions/jira-goes-through-acli-like-github-through-gh.md");
    assert!(
        said_by(&command).contains(&file.display().to_string()),
        "{command}"
    );
}

#[test]
fn the_commands_on_main_read_main_and_not_the_checkout() {
    let t = Tools::new("decision-list-main");
    let repo = t.path().parent().unwrap().join("clone");
    fs::create_dir_all(repo.join("decisions")).unwrap();
    let index = "- **[Word stays.](decisions/older-name.md)** — 2026-10-20\n- **[(Retired 2026-10-29) Gone.](decisions/gone.md)** — 2026-10-20\n";
    fs::write(repo.join("DECISIONS.md"), index).unwrap();
    fs::write(repo.join("decisions/older-name.md"), "# Word stays.\n").unwrap();
    git(&repo, &["init", "-q"]);
    git(&repo, &["add", "."]);
    git(
        &repo,
        &[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.invalid",
            "commit",
            "-qm",
            "x",
        ],
    );
    git(&repo, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    fs::write(repo.join("DECISIONS.md"), "").unwrap();
    fs::write(repo.join("decisions/older-name.md"), "").unwrap();
    assert_eq!(
        said_by(&DecisionList::titles_on_main(&repo)),
        ["Word stays."]
    );
    let command = DecisionList::file_of_a_title_on_main(&repo)
        .replace("<some words of the title>", "Word stays");
    assert_eq!(said_by(&command), ["origin/main:decisions/older-name.md"]);
}

#[test]
fn every_page_a_session_starts_from_gives_the_same_commands() {
    for page in [
        "CLAUDE.md",
        "AGENTS.md",
        "DECISIONS.md",
        "dev/runner/prompt.md",
        "dev/runner/prompt-plan.md",
        "dev/specs/agy-compat.md",
    ] {
        let text = fs::read_to_string(the_repo().join(page)).unwrap();
        for command in [
            DecisionList::titles_in(Path::new("")),
            DecisionList::file_of_a_title_in(Path::new("")),
        ] {
            assert!(
                text.contains(&format!("`{command}`")),
                "{page} lacks {command}"
            );
        }
    }
}
