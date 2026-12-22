use crate::common::Tools;
use lazy_regex::regex;
use std::collections::HashSet;
use std::fs;
use std::path::Path;

fn names_in(folder: &Path) -> Vec<String> {
    let mut files: Vec<String> = fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter_map(|n| n.strip_suffix(".md").map(String::from))
        .collect();
    files.sort();
    files
}

#[derive(Clone, Copy, PartialEq)]
enum Standing {
    InForce,
    Retired,
}

impl Standing {
    const MARK: &str = "(Retired ";

    fn of_section(heading: &str) -> Self {
        if heading == "Retired" {
            Self::Retired
        } else {
            Self::InForce
        }
    }

    fn of_title(title: &str) -> Self {
        if title.starts_with(Self::MARK) {
            Self::Retired
        } else {
            Self::InForce
        }
    }

    fn state(self) -> &'static str {
        match self {
            Self::InForce => "in force",
            Self::Retired => "retired",
        }
    }
}

fn decisions_problems(repo: &Path) -> Vec<String> {
    let index = fs::read_to_string(repo.join("DECISIONS.md")).unwrap_or_default();
    let (mut out, mut listed) = (vec![], HashSet::new());
    let mut section = Standing::InForce;
    for l in index.lines() {
        if let Some(heading) = l.strip_prefix("## ") {
            section = Standing::of_section(heading);
        }
        if !l.starts_with("- **") {
            continue;
        }
        let Some(c) = regex!(r"^- \*\*\[(.+)\]\(decisions/([^/)]+)\.md\)\*\*").captures(l) else {
            out.push(format!(
                "DECISIONS.md: a line that links to no decisions/ file: {}",
                l.chars().take(80).collect::<String>()
            ));
            continue;
        };
        let (title, name) = (c[1].to_string(), c[2].to_string());
        listed.insert(name.clone());
        let marked = Standing::of_title(&title);
        if marked != section {
            out.push(format!(
                "DECISIONS.md: {name}: its title says {}, its section says {}",
                marked.state(),
                section.state()
            ));
        }
        match fs::read_to_string(repo.join("decisions").join(format!("{name}.md"))) {
            Err(_) => out.push(format!("DECISIONS.md: {name}: no file decisions/{name}.md")),
            Ok(file) => {
                let heading = file
                    .lines()
                    .find_map(|l| l.strip_prefix("# "))
                    .unwrap_or_default();
                if heading.split_whitespace().collect::<Vec<_>>()
                    != title.split_whitespace().collect::<Vec<_>>()
                {
                    out.push(format!(
                        "decisions/{name}.md: its title differs from the line in DECISIONS.md"
                    ));
                }
                let state = file
                    .lines()
                    .find_map(|l| l.strip_prefix("state: "))
                    .unwrap_or("missing");
                if state != section.state() {
                    out.push(format!(
                        "decisions/{name}.md: its state is {state}, its section in DECISIONS.md says {}",
                        section.state()
                    ));
                }
            }
        }
    }
    out.extend(
        names_in(&repo.join("decisions"))
            .into_iter()
            .filter(|n| !listed.contains(n))
            .map(|n| format!("decisions/{n}.md: no line in DECISIONS.md")),
    );
    out
}

fn changelog_problems(repo: &Path) -> Vec<String> {
    let index = fs::read_to_string(repo.join("CHANGELOG.md")).unwrap_or_default();
    let (mut out, mut listed) = (vec![], HashSet::new());
    for l in index.lines().filter(|l| l.starts_with("- [")) {
        let Some(c) =
            regex!(r"^- \[([^\]]+)\]\(changelog/([^)]+)\.md\) · (\d{4}-\d\d-\d\d)(?: · (.*))?$")
                .captures(l)
        else {
            out.push(format!(
                "CHANGELOG.md: a line that links to no changelog/ file: {}",
                l.chars().take(80).collect::<String>()
            ));
            continue;
        };
        let (name, date) = (c[2].to_string(), c[3].to_string());
        listed.insert(name.clone());
        match fs::read_to_string(repo.join("changelog").join(format!("{name}.md"))) {
            Err(_) => out.push(format!("CHANGELOG.md: {name}: no file changelog/{name}.md")),
            Ok(file) => {
                let heading = file.lines().next().unwrap_or_default();
                let said = regex!(r"^## (v\d+\.\d+\.\d+) · (\d{4}-\d\d-\d\d)$")
                    .captures(heading)
                    .map(|h| (h[1].to_string(), h[2].to_string()))
                    .or_else(|| {
                        regex!(r"^## (\d{4}-\d\d-\d\d) · (.*)$")
                            .captures(heading)
                            .map(|h| (h[1].to_string(), h[1].to_string()))
                    });
                if said != Some((name.clone(), date)) {
                    out.push(format!(
                        "changelog/{name}.md: its first heading differs from its line in CHANGELOG.md"
                    ));
                }
            }
        }
    }
    out.extend(
        names_in(&repo.join("changelog"))
            .into_iter()
            .filter(|n| !listed.contains(n))
            .map(|n| format!("changelog/{n}.md: no line in CHANGELOG.md")),
    );
    out
}

fn the_repo() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .ancestors()
        .nth(2)
        .unwrap()
}

#[test]
fn the_repos_own_decisions_index_and_files_agree() {
    assert_eq!(decisions_problems(the_repo()), Vec::<String>::new());
}

#[test]
fn the_repos_own_changelog_index_and_files_agree() {
    assert!(the_repo().join("changelog").is_dir());
    assert_eq!(changelog_problems(the_repo()), Vec::<String>::new());
}

#[test]
fn the_decisions_check_names_a_missing_file_a_differing_title_and_an_unlisted_file() {
    let t = Tools::new("index-decisions");
    let repo = t.path().parent().unwrap();
    let folder = repo.join("decisions");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        repo.join("DECISIONS.md"),
        "# Decisions\n\n## Product\n\n- **[Word stays.](decisions/word-stays.md)** — 2026-10-20\n",
    )
    .unwrap();
    fs::write(
        folder.join("word-stays.md"),
        "---\nstate: in force\n---\n\n# Word stays.\n",
    )
    .unwrap();
    assert_eq!(decisions_problems(repo), Vec::<String>::new());
    fs::remove_file(folder.join("word-stays.md")).unwrap();
    assert_eq!(
        decisions_problems(repo),
        ["DECISIONS.md: word-stays: no file decisions/word-stays.md"]
    );
    fs::write(
        folder.join("word-stays.md"),
        "---\nstate: in force\n---\n\n# Word stays, said differently.\n",
    )
    .unwrap();
    assert_eq!(
        decisions_problems(repo),
        ["decisions/word-stays.md: its title differs from the line in DECISIONS.md"]
    );
    fs::write(folder.join("lonely.md"), "# Lonely\n").unwrap();
    assert!(decisions_problems(repo)
        .contains(&"decisions/lonely.md: no line in DECISIONS.md".to_string()));
}

#[test]
fn the_decisions_check_names_a_line_whose_place_mark_and_state_disagree() {
    let t = Tools::new("index-retired");
    let repo = t.path().parent().unwrap();
    let folder = repo.join("decisions");
    fs::create_dir_all(&folder).unwrap();
    let problems = |section: &str, title: &str, state: &str| {
        fs::write(
            repo.join("DECISIONS.md"),
            format!(
                "# Decisions\n\n## {section}\n\n- **[{title}](decisions/word.md)** — 2026-10-20\n"
            ),
        )
        .unwrap();
        fs::write(
            folder.join("word.md"),
            format!("---\nstate: {state}\n---\n\n# {title}\n"),
        )
        .unwrap();
        decisions_problems(repo)
    };
    let marked = "(Retired 2026-11-08) Word stays.";
    assert_eq!(
        problems("Product", "Word stays.", "in force"),
        Vec::<String>::new()
    );
    assert_eq!(problems("Retired", marked, "retired"), Vec::<String>::new());
    assert_eq!(
        problems("Retired", "Word stays.", "retired"),
        ["DECISIONS.md: word: its title says in force, its section says retired"]
    );
    assert_eq!(
        problems("Product", marked, "in force"),
        ["DECISIONS.md: word: its title says retired, its section says in force"]
    );
    assert_eq!(
        problems("Retired", marked, "in force"),
        ["decisions/word.md: its state is in force, its section in DECISIONS.md says retired"]
    );
    assert_eq!(
        problems("Product", "Word stays.", "retired"),
        ["decisions/word.md: its state is retired, its section in DECISIONS.md says in force"]
    );
}

#[test]
fn the_changelog_check_names_a_missing_file_a_differing_heading_and_an_unlisted_file() {
    let t = Tools::new("index-changelog");
    let repo = t.path().parent().unwrap();
    let folder = repo.join("changelog");
    fs::create_dir_all(&folder).unwrap();
    fs::write(
        repo.join("CHANGELOG.md"),
        "# Changelog\n\n## 2026-10\n\n- [v1.1.0](changelog/v1.1.0.md) · 2026-10-30 · Older\n",
    )
    .unwrap();
    fs::write(folder.join("v1.1.0.md"), "## v1.1.0 · 2026-10-30\n").unwrap();
    assert_eq!(changelog_problems(repo), Vec::<String>::new());
    fs::remove_file(folder.join("v1.1.0.md")).unwrap();
    assert_eq!(
        changelog_problems(repo),
        ["CHANGELOG.md: v1.1.0: no file changelog/v1.1.0.md"]
    );
    fs::write(folder.join("v1.1.0.md"), "## v1.1.1 · 2026-10-30\n").unwrap();
    assert_eq!(
        changelog_problems(repo),
        ["changelog/v1.1.0.md: its first heading differs from its line in CHANGELOG.md"]
    );
    fs::write(folder.join("v9.9.9.md"), "## v9.9.9 · 2026-11-30\n").unwrap();
    assert!(changelog_problems(repo)
        .contains(&"changelog/v9.9.9.md: no line in CHANGELOG.md".to_string()));
}
