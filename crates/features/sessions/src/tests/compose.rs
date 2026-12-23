use super::*;
use prw_answers::instructions::InstructionAdd;
use prw_types::fresh_dir;
use serde_json::json;

fn row(kind: &str, place: &str, value: impl Into<String>) -> InstructionAdd {
    InstructionAdd {
        kind: kind.into(),
        place: place.into(),
        value: value.into(),
        ..InstructionAdd::default()
    }
}

struct Home {
    path: PathBuf,
    state_dir: StateDir,
}

impl Home {
    #[allow(clippy::disallowed_methods)]
    fn new(name: &str) -> Home {
        let path = fresh_dir(&format!("prw-compose-{name}"));
        std::env::set_var("HOME", &path);
        let state_dir = StateDir::new(path.join("state"));
        std::fs::create_dir_all(path.join("state")).unwrap();
        std::fs::write(
            state_dir.config(),
            json!({"me": "me", "repos": [{"repo": "acme/api", "name": "api"}]}).to_string(),
        )
        .unwrap();
        Home { path, state_dir }
    }

    fn plant(folder: &Path, name: &str, body: &str) {
        let folder = folder.join(name);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(
            folder.join("SKILL.md"),
            format!("---\nname: {name}\n---\n{body}\n"),
        )
        .unwrap();
    }

    fn shipped(&self, name: &str, body: &str) {
        Self::plant(&self.state_dir.join("skills"), name, body);
    }

    fn yours(&self, name: &str, body: &str) {
        Self::plant(&self.path.join(".claude/skills"), name, body);
    }

    fn instructions(&self) -> Instructions<'_> {
        Instructions {
            state_dir: &self.state_dir,
        }
    }

    fn add(&self, asked: &InstructionAdd) {
        self.instructions().add_typed(asked).unwrap();
    }

    fn compose(&self, kind: Kind, step: StepKind, repo: &'static str) -> Compose<'_> {
        Compose {
            state_dir: &self.state_dir,
            kind,
            step,
            repo,
        }
    }

    fn page(&self, repo: &'static str) -> String {
        self.compose(Kind::Plan, StepKind::Build, repo)
            .page(None)
            .unwrap()
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn order(page: &str, marks: &[&str]) -> Vec<usize> {
    marks
        .iter()
        .map(|mark| {
            page.find(mark)
                .unwrap_or_else(|| panic!("{mark} in {page}"))
        })
        .collect()
}

#[test]
fn the_page_holds_the_main_then_every_repos_appends_then_the_repos_own() {
    let home = Home::new("order");
    home.shipped("prw-pr-implement", "DEFAULT-MAIN");
    home.yours("team-rules", "TEAM-SKILL");
    home.add(&row("text", "api", "OWN-TEXT"));
    home.add(&row("text", "", "EVERY-TEXT"));
    home.add(&row("skill", "", "team-rules"));
    home.add(&InstructionAdd {
        step: Some("fix".into()),
        ..row("text", "", "FIX-TEXT")
    });
    let page = home.page("api");
    let at = order(
        &page,
        &[
            "# Your step's page",
            "DEFAULT-MAIN",
            "EVERY-TEXT",
            "TEAM-SKILL",
            "OWN-TEXT",
        ],
    );
    assert!(at.windows(2).all(|pair| pair[0] < pair[1]), "{page}");
    assert!(!page.contains("FIX-TEXT"), "{page}");
    assert!(page.contains("## Skill: team-rules"), "{page}");
}

#[test]
fn a_users_main_stands_where_the_default_stood_and_its_removal_returns_the_default() {
    let home = Home::new("main");
    home.shipped("prw-pr-implement", "DEFAULT-MAIN");
    home.add(&row("text", "", "AN-APPEND"));
    home.add(&InstructionAdd {
        mode: Some("main".into()),
        ..row("text", "", "YOUR-MAIN")
    });
    let replaced = home.page("api");
    let id = home
        .instructions()
        .pieces(StepKind::Build, "api")
        .unwrap()
        .main
        .unwrap()["id"]
        .as_i64()
        .unwrap();
    home.instructions().remove_typed(id).unwrap();
    let back = home.page("api");
    assert!(!replaced.contains("DEFAULT-MAIN"), "{replaced}");
    let at = order(&replaced, &["# Your step's page", "YOUR-MAIN", "AN-APPEND"]);
    assert!(at.windows(2).all(|pair| pair[0] < pair[1]), "{replaced}");
    let at = order(&back, &["DEFAULT-MAIN", "AN-APPEND"]);
    assert!(at[0] < at[1], "{back}");
    assert!(!back.contains("YOUR-MAIN"), "{back}");
}

#[test]
fn a_missing_piece_refuses_with_its_name() {
    let home = Home::new("gone");
    home.yours("team-rules", "TEAM-SKILL");
    let rules = home.path.join("rules.md");
    std::fs::write(&rules, "be kind").unwrap();
    home.add(&InstructionAdd {
        step: Some("fix".into()),
        ..row("skill", "", "team-rules")
    });
    home.add(&InstructionAdd {
        step: Some("check".into()),
        ..row("file", "", rules.display().to_string())
    });
    home.add(&InstructionAdd {
        step: Some("conflict".into()),
        ..row("text", "", "Be brief")
    });
    std::fs::remove_dir_all(home.path.join(".claude/skills/team-rules")).unwrap();
    std::fs::remove_file(&rules).unwrap();
    std::fs::remove_file(home.state_dir.join("instructions/be-brief.md")).unwrap();
    let said: Vec<String> = [
        (Kind::Fix, StepKind::Fix),
        (Kind::Check, StepKind::Check),
        (Kind::Conflict, StepKind::Conflict),
    ]
    .into_iter()
    .map(|(kind, step)| {
        home.compose(kind, step, "api")
            .write()
            .unwrap_err()
            .to_string()
    })
    .collect();
    assert_eq!(
        said,
        [
            "Could not start: your layer is gone: skill team-rules".to_string(),
            format!(
                "Could not start: your layer is gone: file {}",
                rules.display()
            ),
            "Could not start: your layer is gone: text be-brief".to_string(),
        ]
    );
    assert!(!home.state_dir.join("instructions/pages").exists());
}

#[test]
fn writing_the_page_records_what_was_seen() {
    let home = Home::new("seen");
    let rules = home.path.join("rules.md");
    std::fs::write(&rules, "be kind").unwrap();
    home.add(&row("file", "", rules.display().to_string()));
    let changed = |home: &Home| home.instructions().listed_typed().items[0].changed;
    let compose = home.compose(Kind::Build, StepKind::Build, "api");
    compose.write().unwrap();
    let after_start = changed(&home);
    std::fs::write(&rules, "be kinder").unwrap();
    let after_edit = changed(&home);
    let file = compose.write().unwrap();
    let after_next = changed(&home);
    assert_eq!((after_start, after_edit, after_next), (false, true, false));
    assert!(std::fs::read_to_string(file).unwrap().contains("be kinder"));
}

#[test]
fn a_reviews_page_holds_no_build_main_and_a_builds_page_no_review_main() {
    let home = Home::new("apart");
    home.shipped("prw-pr-implement", "BUILD-MAIN");
    home.shipped("prw-pr-review", "REVIEW-MAIN");
    home.add(&row("text", "", "BUILD-APPEND"));
    home.add(&InstructionAdd {
        step: Some("others".into()),
        ..row("text", "", "OTHERS-APPEND")
    });
    let review = home
        .compose(Kind::Review, StepKind::Others, "api")
        .page(None)
        .unwrap();
    let build = home.page("api");
    assert!(review.contains("REVIEW-MAIN") && review.contains("OTHERS-APPEND"));
    assert!(!review.contains("BUILD-MAIN") && !review.contains("BUILD-APPEND"));
    assert!(build.contains("BUILD-MAIN") && build.contains("BUILD-APPEND"));
    assert!(!build.contains("REVIEW-MAIN") && !build.contains("OTHERS-APPEND"));
}

#[test]
fn the_start_and_end_stand_with_the_default_main_and_with_a_users_main_alike() {
    let home = Home::new("frame");
    home.shipped("prw-pr-implement", "DEFAULT-MAIN");
    let default = home.page("api");
    home.add(&InstructionAdd {
        mode: Some("main".into()),
        ..row("text", "", "YOUR-MAIN")
    });
    let replaced = home.page("api");
    for page in [&default, &replaced] {
        let at = order(
            page,
            &[
                "# Your step's page",
                "## PR Watch's start and end of this step",
                "`ticket-workflow step $KEY",
            ],
        );
        assert!(at.windows(2).all(|pair| pair[0] < pair[1]), "{page}");
    }
    assert!(default.contains("DEFAULT-MAIN") && replaced.contains("YOUR-MAIN"));
}

#[test]
fn learned_rules_load_for_build_review_and_fix_only() {
    let home = Home::new("learned");
    home.shipped("prw-pr-implement", "DEFAULT-MAIN");
    home.add(&row("text", "", "MANUAL-BUILD-APPEND"));
    std::fs::create_dir_all(home.state_dir.join("instructions/learned")).unwrap();
    std::fs::write(
        crate::learned::LearnedRules::all_path(&home.state_dir),
        "- LEARNED-ALL-RULE\n",
    )
    .unwrap();
    std::fs::write(
        crate::learned::LearnedRules::repo_path(&home.state_dir, "api"),
        "- LEARNED-API-RULE\n",
    )
    .unwrap();

    for (kind, step) in [
        (Kind::Plan, StepKind::Build),
        (Kind::Build, StepKind::Build),
        (Kind::Review, StepKind::Review),
        (Kind::Fix, StepKind::Fix),
    ] {
        let page = home.compose(kind, step, "api").page(None).unwrap();
        assert!(page.contains("LEARNED-ALL-RULE"), "{kind:?}: {page}");
        assert!(page.contains("LEARNED-API-RULE"), "{kind:?}: {page}");
        if step == StepKind::Build {
            let at = order(
                &page,
                &[
                    "DEFAULT-MAIN",
                    "LEARNED-ALL-RULE",
                    "LEARNED-API-RULE",
                    "MANUAL-BUILD-APPEND",
                ],
            );
            assert!(at.windows(2).all(|pair| pair[0] < pair[1]), "{page}");
        }
    }

    for (kind, step) in [
        (Kind::Review, StepKind::Others),
        (Kind::Conflict, StepKind::Conflict),
        (Kind::Check, StepKind::Check),
        (Kind::Mine, StepKind::Build),
    ] {
        let page = home.compose(kind, step, "api").page(None).unwrap();
        assert!(!page.contains("LEARNED-ALL-RULE"), "{kind:?}: {page}");
        assert!(!page.contains("LEARNED-API-RULE"), "{kind:?}: {page}");
    }
}

#[test]
fn a_start_stops_when_the_instructions_list_cannot_be_read() {
    let home = Home::new("cut-list");
    home.shipped("prw-pr-implement", "DEFAULT-MAIN");
    home.add(&row("text", "", "Be brief"));
    let list = home.state_dir.join("instructions").join("list.json");
    let whole = std::fs::read(&list).unwrap();
    std::fs::write(&list, &whole[..whole.len() / 2]).unwrap();
    let said = home
        .compose(Kind::Plan, StepKind::Build, "api")
        .page(None)
        .map_err(|why| why.to_string())
        .unwrap_err();
    let start = format!(
        "Could not start: your instructions list cannot be read: {}: ",
        list.display()
    );
    assert!(said.starts_with(&start), "{said}");
}
