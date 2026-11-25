// `prw-dev run split-decisions` (src/cmds/splitdecisions.rs): DECISIONS.md split into decisions/<name>.md, and the index check
// that every line of DECISIONS.md has its file, every file its line, and the titles agree. The check also runs on the real repo.
mod common;
use common::Tools;
use prw_dev::cmds::splitdecisions::Split;
use std::fs;
use std::path::Path;

const THREE: &str = "# Decisions

Top text.

## Product

- **The word stays \"check\" (2026-10-20).** It is the watcher's look at GitHub.
  Why: the maintainer, 2026-10-03: \"keep it\".
- **The word stays \"check\" in the menu.** The same first words,
  as the one above. Then (2026-10-21): a second line.

## How we build

- **(Retired 2026-10-29) Bugs come last.** Replaced by \"Bugs have their own queue\".
  Why: 2026-10-01 was the first day.
";

fn repo_of(name: &str, text: &str) -> Tools {
    let t = Tools::new(name);
    fs::write(t.path().parent().unwrap().join("DECISIONS.md"), text).unwrap();
    t
}

#[test]
fn three_entries_give_three_files_with_their_names_and_bodies() {
    let split = Split::of(THREE);
    let names: Vec<&str> = split.entries.iter().map(|e| e.slug.as_str()).collect();
    assert_eq!(
        names,
        [
            "the-word-stays-check",
            "the-word-stays-check-in-the-menu",
            "bugs-come-last"
        ]
    );
    assert_eq!(split.entries[0].file(), "---\nname: the-word-stays-check\ndate: 2026-10-20\nsection: product\nstate: in force\n---\n\n# The word stays \"check\" (2026-10-20).\n\nIt is the watcher's look at GitHub.\nWhy: the maintainer, 2026-10-03: \"keep it\".\n");
    assert_eq!(
        split.entries[1].date, "2026-10-21",
        "no date in the title: the oldest the entry names"
    );
    assert!(split.entries[2].file().contains("state: retired"));
    assert!(split.entries[2].file().contains("section: how-we-build"));
}

#[test]
fn two_entries_with_the_same_first_words_get_a_second_name() {
    let text = "## Product\n\n- **Same words here.** One 2026-10-01.\n- **Same words here.** Two 2026-10-02.\n";
    let names: Vec<String> = Split::of(text)
        .entries
        .into_iter()
        .map(|e| e.slug)
        .collect();
    assert_eq!(names, ["same-words-here", "same-words-here-2"]);
}

#[test]
fn the_index_has_a_line_under_each_heading_and_the_retired_last() {
    let index = Split::of(THREE).index();
    let after = |h: &str| index.split(h).nth(1).unwrap().to_string();
    let product = after("## Product\n")
        .split("## ")
        .next()
        .unwrap()
        .to_string();
    assert_eq!(product.lines().filter(|l| l.starts_with("- **")).count(), 2);
    assert!(product.contains("- **[The word stays \"check\" (2026-10-20).](decisions/the-word-stays-check.md)** — 2026-10-20"));
    assert!(after("## How we build\n")
        .split("## ")
        .next()
        .unwrap()
        .trim()
        .is_empty());
    assert!(after("## Retired\n").contains(
        "- **[(Retired 2026-10-29) Bugs come last.](decisions/bugs-come-last.md)** — 2026-10-01"
    ));
}

#[test]
fn a_split_repo_passes_its_check_and_the_check_names_each_fault() {
    let t = repo_of("split-three", THREE);
    assert_eq!(
        Split::run(t.path(), &[]).unwrap(),
        "3 decisions written to decisions/"
    );
    let repo = t.path().parent().unwrap();
    assert_eq!(Split::problems(repo), Vec::<String>::new());
    let folder = repo.join("decisions");
    fs::remove_file(folder.join("bugs-come-last.md")).unwrap();
    assert_eq!(
        Split::problems(repo),
        ["DECISIONS.md: bugs-come-last: no file decisions/bugs-come-last.md"]
    );
    fs::write(
        folder.join("bugs-come-last.md"),
        "# (Retired 2026-10-29) Bugs come last, said differently.\n",
    )
    .unwrap();
    assert_eq!(
        Split::problems(repo),
        ["decisions/bugs-come-last.md: its title differs from the line in DECISIONS.md"]
    );
    fs::write(folder.join("lonely.md"), "# Lonely\n").unwrap();
    assert!(
        Split::problems(repo).contains(&"decisions/lonely.md: no line in DECISIONS.md".to_string())
    );
}

#[test]
fn the_repos_own_index_and_files_agree() {
    let repo = Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap();
    assert_eq!(Split::problems(repo), Vec::<String>::new());
}

#[test]
fn a_second_split_is_refused() {
    let t = repo_of("split-twice", THREE);
    Split::run(t.path(), &[]).unwrap();
    assert!(Split::run(t.path(), &[])
        .unwrap_err()
        .to_string()
        .contains("already holds files"));
}

#[test]
fn an_entry_with_no_date_gets_the_day_git_first_saw_its_line() {
    let t = Tools::new("split-undated");
    let repo = t.path().parent().unwrap();
    let text = "## Product\n\n- **Nothing dated here.** No date in it.\n- **Dated here.** Said 2026-10-05.\n";
    fs::write(
        repo.join("DECISIONS.md"),
        "## Product\n\n- **Dated here.** Said 2026-10-05.\n",
    )
    .unwrap();
    common::git(repo, "2026-10-04T10:00:00+00:00", &["add", "DECISIONS.md"]);
    common::git(
        repo,
        "2026-10-04T10:00:00+00:00",
        &["commit", "-q", "-m", "one"],
    );
    fs::write(repo.join("DECISIONS.md"), text).unwrap();
    common::git(
        repo,
        "2026-10-09T10:00:00+00:00",
        &["commit", "-q", "-am", "two"],
    );
    Split::run(t.path(), &[]).unwrap();
    assert!(
        fs::read_to_string(repo.join("decisions/nothing-dated-here.md"))
            .unwrap()
            .contains("date: 2026-10-09\n")
    );
    assert!(fs::read_to_string(repo.join("decisions/dated-here.md"))
        .unwrap()
        .contains("date: 2026-10-05\n"));
}

#[test]
fn what_cannot_be_split_stays_in_decisions_md_under_unsplit_and_the_check_flags_it() {
    let text = "## Product\n\nA stray line before any entry.\n- **Good one.** Said 2026-10-05.\n- **Never closed. No second pair of stars.\n  Its second line.\n- **Undated one.** No date at all.\n\n## Odd heading\n\nLeft here.\n";
    let t = repo_of("split-unsplit", text);
    let said = Split::run(t.path(), &[]).unwrap();
    assert!(
        said.starts_with("1 decisions written") && said.contains("8 lines could not be split"),
        "{said}"
    );
    let repo = t.path().parent().unwrap();
    let index = fs::read_to_string(repo.join("DECISIONS.md")).unwrap();
    let left = index.split("## Unsplit\n").nth(1).expect("an Unsplit part");
    for kept in [
        "A stray line before any entry.",
        "## Odd heading",
        "Left here.",
        "- **Never closed. No second pair of stars.\n  Its second line.",
        "- **Undated one.** No date at all.",
    ] {
        assert!(left.contains(kept), "{kept}: {left}");
    }
    assert!(repo.join("decisions/good-one.md").exists());
    assert!(
        !index.contains("Good one.** Said"),
        "a split entry leaves the old file"
    );
    assert_eq!(
        Split::problems(repo).len(),
        2,
        "{:?}",
        Split::problems(repo)
    );
}
