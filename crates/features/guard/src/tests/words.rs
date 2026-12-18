use prw_action::wire::Args;
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::kinds;
use crate::world::KINDS;
use crate::KindWords;

fn words(kind: &str) -> Value {
    KindWords(kinds::parse(kind).unwrap()).table()
}

#[test]
fn a_session_that_reads_a_ticket_is_told_which_call_prints_its_description() {
    for (kind, bin) in [("review", "pr-watch"), ("fix", "ticket-workflow")] {
        let block = words(kind)["block"].as_str().expect("block").to_string();
        let line = block
            .lines()
            .find(|line| line.starts_with(&format!("- `{bin} jira description`:")))
            .expect("the description word");
        assert!(
            line.contains(&format!(
                "`{bin} jira text <KEY>...` prints the description and comments"
            )),
            "{kind}: {line}"
        );
        assert!(
            line.contains("`description <KEY> get <file>`"),
            "{kind}: {line}"
        );
    }
}

#[test]
fn a_session_only_skill_is_allowed_by_its_plugin_name() {
    for (kind, skill) in [
        ("fix", "prw-pr-fix"),
        ("conflict", "prw-pr-conflict"),
        ("check", "prw-pr-check"),
        ("plan", "prw-pr-implement"),
        ("build", "prw-pr-implement"),
    ] {
        let table = words(kind);
        let rules = table["permissions"].to_string();
        assert!(
            rules.contains(&format!("Skill(prw:{skill})")),
            "{kind}: {rules}"
        );
        assert!(
            !rules.contains(&format!("Skill({skill})")),
            "{kind}: {rules}"
        );
        assert!(rules.contains("Skill(prw-writing-std)"), "{kind}: {rules}");
    }
}

#[test]
fn a_shipped_skill_is_allowed_by_its_prw_name_and_by_your_small_skill_of_the_plain_name() {
    let review = words("review")["skills"].to_string();
    for name in ["prw-pr-review", "pr-review", "prw-tests", "tests"] {
        assert!(review.contains(&format!("\"{name}\"")), "{review}");
    }
    let fix = words("fix");
    let skills = fix["skills"].to_string();
    assert!(skills.contains("\"prw:prw-pr-fix\""), "{skills}");
    assert!(!skills.contains("\"pr-fix\"") && !skills.contains("\"prw-pr-fix\""));
    let rules = fix["permissions"].to_string();
    assert!(
        rules.contains("Skill(tests)") && rules.contains("Skill(prw-tests)"),
        "{rules}"
    );
}

#[test]
fn the_word_block_lists_exactly_the_kinds_table() {
    for kind in KINDS {
        let bin = if kind == "review" {
            "pr-watch"
        } else {
            "ticket-workflow"
        };
        let table = words(kind);
        let names: Vec<String> = table["words"]
            .as_array()
            .expect("words")
            .iter()
            .flat_map(|word| {
                let name = word["name"].as_str().unwrap().to_string();
                let forms = word["forms"].as_array().unwrap();
                if forms.is_empty() {
                    vec![format!("{bin} {name}")]
                } else {
                    forms
                        .iter()
                        .map(|form| match form.as_str().unwrap() {
                            "" => format!("{bin} {name}"),
                            form => format!("{bin} {name} {form}"),
                        })
                        .collect()
                }
            })
            .collect();
        assert!(!names.is_empty(), "{kind} has no words");
        let block = table["block"].as_str().expect("a block");
        let listed: Vec<&str> = block
            .lines()
            .filter_map(|line| line.strip_prefix("- `"))
            .filter_map(|line| line.split_once('`').map(|(command, _)| command))
            .collect();
        let mut asked: Vec<&str> = names.iter().map(String::as_str).collect();
        asked.sort_unstable();
        let mut seen = listed.clone();
        seen.sort_unstable();
        assert_eq!(asked, seen, "{kind}");
        assert!(
            block
                .trim_end()
                .ends_with("You may chain allowed reads and write in your own folders; no $(…), subshells, or loops."),
            "{kind}: {block}"
        );
        for skill in table["skills"].as_array().unwrap() {
            let rule = format!("Skill({})", skill.as_str().unwrap());
            assert!(
                table["permissions"].to_string().contains(&rule),
                "{kind}: {rule}"
            );
        }
        for name in &names {
            let rule = format!("Bash({name}");
            assert!(
                table["permissions"].to_string().contains(&rule),
                "{kind}: {rule}"
            );
        }
    }
    for kind in KINDS {
        let rules = words(kind)["permissions"].to_string();
        assert!(
            rules.contains("Bash(pgrep:*)")
                && rules.contains("Bash(ps:*)")
                && rules.contains("Bash(bash -n:*)")
                && rules.contains("Bash(kubectl kustomize:*)")
                && rules.contains("Bash(javap:*)")
                && rules.contains("Bash(date:*)"),
            "{kind}"
        );
    }
    assert!(words("build")["permissions"]
        .to_string()
        .contains("Bash(git update-index:*)"));
    let fix = words("fix")["block"].to_string();
    let review = words("review")["block"].to_string();
    assert!(fix.contains("ticket-workflow fixes-staged") && !review.contains("fixes-staged"));
    assert!(KindWords::kind_words(
        &StateDir::new("unused"),
        &Args::parse(&[]).unwrap(),
        "nothing"
    )
    .is_err());
}

#[test]
fn a_review_session_permissions_include_git_range_diff() {
    let permissions: Vec<String> = words("review")["permissions"]
        .as_array()
        .expect("permissions")
        .iter()
        .filter_map(|v| v.as_str().map(String::from))
        .collect();
    assert!(
        permissions.contains(&"Bash(git range-diff:*)".to_string()),
        "{permissions:?}"
    );
}

#[test]
fn each_prw_command_in_a_group_has_its_own_line() {
    for kind in KINDS {
        let bin = if kind == "review" {
            "pr-watch"
        } else {
            "ticket-workflow"
        };
        let block = words(kind)["block"].as_str().expect("block").to_string();
        let mut by_group: std::collections::BTreeMap<&str, Vec<(&str, &str)>> =
            std::collections::BTreeMap::new();
        for line in block.lines() {
            let Some(rest) = line.strip_prefix("- `") else {
                continue;
            };
            let Some((command, says)) = rest.split_once("`: ") else {
                continue;
            };
            let mut parts = command.split_whitespace();
            if parts.next() != Some(bin) {
                continue;
            }
            let Some(group) = parts.next() else {
                continue;
            };
            if parts.next().is_some() {
                by_group.entry(group).or_default().push((command, says));
            }
        }
        for (group, entries) in by_group {
            let mut seen = std::collections::BTreeMap::new();
            for (command, says) in entries {
                if let Some(other) = seen.insert(says, command) {
                    panic!(
                        "{kind} `{bin} {group}` repeats the same line for `{other}` and `{command}`: {says}"
                    );
                }
            }
        }
    }
}

#[test]
#[allow(clippy::disallowed_methods)]
fn the_frame_a_hand_started_session_reads_names_the_folder_its_skill_is_in() {
    let path = std::env::temp_dir().join(format!("prw-kind-words-{}", std::process::id()));
    let own = path.join("skills").join("prw-pr-implement");
    std::fs::create_dir_all(&own).unwrap();
    std::fs::write(own.join("SKILL.md"), "---\nname: prw-pr-implement\n---\n").unwrap();
    let said =
        KindWords::kind_words(&StateDir::new(&path), &Args::parse(&[]).unwrap(), "build").unwrap();
    std::fs::remove_dir_all(&path).unwrap();
    let wanted = format!("`{}/references/status-and-merge.md`", own.display());
    assert!(said.contains(&wanted), "{said}");
}
