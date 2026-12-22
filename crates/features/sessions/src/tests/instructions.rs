use super::*;
use prw_answers::instructions::{InstructionAdd, InstructionEdit, InstructionPlace};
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

#[test]
#[allow(clippy::disallowed_methods)]
fn an_instruction_added_where_its_folder_cannot_be_made_says_it_is_not_saved() {
    let path = std::env::temp_dir().join(format!("prw-instr-folder-{}", std::process::id()));
    std::fs::create_dir_all(&path).unwrap();
    std::fs::write(path.join("instructions"), "a file where the folder goes").unwrap();
    let state_dir = StateDir::new(&path);
    let error = Instructions {
        state_dir: &state_dir,
    }
    .add_typed(&row("text", "", "Be brief"))
    .unwrap_err();
    std::fs::remove_dir_all(&path).unwrap();
    assert!(
        error
            .to_string()
            .starts_with("your instructions are not saved: "),
        "{error}"
    );
}

#[allow(clippy::disallowed_methods)]
fn folder(name: &str) -> (std::path::PathBuf, StateDir) {
    let path = fresh_dir(&format!("prw-instr-{name}"));
    let state_dir = StateDir::new(&path);
    (path, state_dir)
}

#[test]
fn each_instruction_is_listed_with_the_words_the_window_shows() {
    let (path, state_dir) = folder("words");
    let rules = path.join("rules.md");
    std::fs::write(&rules, "be kind").unwrap();
    std::fs::write(
        state_dir.config(),
        json!({"me": "me", "repos": [{"repo": "acme/api", "name": "api"}]}).to_string(),
    )
    .unwrap();
    let instructions = Instructions {
        state_dir: &state_dir,
    };
    instructions
        .add_typed(&row("text", "", "\n  Be brief\nand kind"))
        .unwrap();
    instructions
        .add_typed(&row("file", "api", rules.display().to_string()))
        .unwrap();
    let listed = instructions.listed_typed();
    std::fs::remove_dir_all(&path).unwrap();
    let words: Vec<(String, String, String)> = listed
        .items
        .iter()
        .map(|one| {
            let w = &one.words;
            (w.place.clone(), w.kind.clone(), w.shown.clone())
        })
        .collect();
    assert_eq!(
        words,
        [
            ("Every repo".into(), "Text".into(), "Be brief".into()),
            ("api".into(), "File".into(), rules.display().to_string()),
        ]
    );
    assert_eq!(
        listed.items[0].words.places,
        [place("", "Every repo"), place("api", "api")]
    );
}

#[test]
fn a_place_no_longer_watched_is_a_choice_of_its_own_marked_so() {
    let places = InstructionsTyped::places("old", &["api".to_string()]);
    assert_eq!(
        places,
        [
            place("", "Every repo"),
            place("api", "api"),
            place("old", "old · not watched")
        ]
    );
}

fn place(v: &str, l: &str) -> InstructionPlace {
    InstructionPlace {
        v: v.into(),
        l: l.into(),
    }
}

#[test]
fn the_pick_of_start_in_my_session_lists_none_first_and_a_skill_that_is_gone_says_so() {
    let (path, state_dir) = folder("mine");
    let instructions = Instructions {
        state_dir: &state_dir,
    };
    std::fs::create_dir_all(instructions.folder()).unwrap();
    std::fs::write(
        instructions.mine_file(),
        json!({"skill": "old-skill"}).to_string(),
    )
    .unwrap();
    let shown = InstructionsTyped(&instructions).mine_shown();
    std::fs::remove_dir_all(&path).unwrap();
    assert_eq!(shown.choices[0], ["", "None"]);
    assert_eq!(
        shown.choices.last().unwrap(),
        &["old-skill".to_string(), "old-skill · gone".to_string()]
    );
    assert_ne!(shown.gone, "");
    assert!(shown.said.starts_with(|c: char| c.is_uppercase()));
}

#[test]
fn skill_instruction_words_follow_the_sessions_resolved_cli_not_global_picked() {
    let (path, state_dir) = folder("skill-cli");
    std::fs::write(state_dir.config(), r#"{"sessions":{"cli":"claude"}}"#).unwrap();
    let instructions = Instructions {
        state_dir: &state_dir,
    };
    let item = json!({"kind": "skill", "where": "", "value": "code-style-rules"});
    assert_eq!(
        instructions.words_of(&item, Cli::Agy),
        "- Read the skill code-style-rules's file: its rules apply."
    );
    std::fs::write(state_dir.config(), r#"{"sessions":{"cli":"agy"}}"#).unwrap();
    assert_eq!(
        instructions.words_of(&item, Cli::Claude),
        "- Open the skill code-style-rules with the Skill tool: its rules apply."
    );
    let _ = std::fs::remove_dir_all(&path);
}

fn with_repo(name: &str) -> (std::path::PathBuf, StateDir) {
    let (path, state_dir) = folder(name);
    std::fs::write(
        state_dir.config(),
        json!({"me": "me", "repos": [{"repo": "acme/api", "name": "api"}]}).to_string(),
    )
    .unwrap();
    (path, state_dir)
}

fn texts(pieces: &Pieces, instructions: &Instructions) -> (Option<String>, Vec<String>) {
    let words = |one: &Value| instructions.words_of(one, Cli::Claude).trim().to_string();
    (
        pieces.main.as_ref().map(words),
        pieces.appends.iter().map(words).collect(),
    )
}

#[test]
fn rows_without_a_step_become_build_appends_and_the_old_file_is_kept() {
    let (path, state_dir) = folder("migrate");
    let instructions = Instructions {
        state_dir: &state_dir,
    };
    std::fs::create_dir_all(instructions.folder()).unwrap();
    let old = json!({"items": [
        {"id": 1, "where": "", "kind": "skill", "value": "ticket-workflow"},
        {"id": 2, "where": "", "kind": "text", "value": "be-brief"},
        {"id": 3, "where": "", "kind": "text", "value": "be-kind"},
        {"id": 4, "where": "", "kind": "text", "value": "no-mocks"},
    ]})
    .to_string();
    let list = instructions.list_file();
    std::fs::write(&list, &old).unwrap();
    let rows = instructions.items().unwrap();
    let once = std::fs::read(&list).unwrap();
    instructions.items().unwrap();
    let twice = std::fs::read(&list).unwrap();
    let before = std::fs::read_to_string(list.with_extension("json.before-steps")).unwrap();
    std::fs::remove_dir_all(&path).unwrap();
    let slots: Vec<(&str, &str)> = rows
        .iter()
        .map(|one| (one["step"].as_str().unwrap(), one["mode"].as_str().unwrap()))
        .collect();
    assert_eq!(slots, [("build", "append"); 4]);
    assert_eq!(rows[1]["value"], "be-brief");
    assert_eq!(before, old);
    assert_eq!(once, twice);
}

#[test]
fn a_second_main_replaces_the_first() {
    let (path, state_dir) = folder("second-main");
    let instructions = Instructions {
        state_dir: &state_dir,
    };
    for words in ["First main", "Second main"] {
        instructions
            .add_typed(&InstructionAdd {
                step: Some("conflict".into()),
                mode: Some("main".into()),
                ..row("text", "", words)
            })
            .unwrap();
    }
    let (main, appends) = texts(
        &instructions.pieces(StepKind::Conflict, "").unwrap(),
        &instructions,
    );
    let first_kept = instructions.text_path("first-main").exists();
    std::fs::remove_dir_all(&path).unwrap();
    assert_eq!(main.as_deref(), Some("Second main"));
    assert_eq!(appends, Vec::<String>::new());
    assert!(!first_kept);
}

#[test]
fn removing_the_main_leaves_none() {
    let (path, state_dir) = folder("remove-main");
    let instructions = Instructions {
        state_dir: &state_dir,
    };
    instructions
        .add_typed(&InstructionAdd {
            step: Some("fix".into()),
            mode: Some("main".into()),
            ..row("text", "", "Mine")
        })
        .unwrap();
    let id = instructions.items().unwrap()[0]["id"].as_i64().unwrap();
    instructions.remove_typed(id).unwrap();
    let main = instructions.pieces(StepKind::Fix, "").unwrap().main;
    std::fs::remove_dir_all(&path).unwrap();
    assert!(main.is_none());
}

#[test]
fn a_row_that_takes_the_id_of_one_gone_is_never_changed_before_its_first_start() {
    let (path, state_dir) = folder("id-again");
    let instructions = Instructions {
        state_dir: &state_dir,
    };
    let seen = Seen {
        state_dir: &state_dir,
    };
    let started = |step: StepKind| {
        let pieces: Vec<crate::seen::Piece> = instructions
            .items()
            .unwrap()
            .iter()
            .map(|one| crate::seen::Piece {
                id: one["id"].clone(),
                bytes: instructions.bytes_of(one).unwrap(),
            })
            .collect();
        seen.record(step, &pieces).unwrap();
    };
    let changed = || instructions.listed_typed().items[0].changed;
    let add = |words: &str, step: &str, mode: &str| {
        instructions
            .add_typed(&InstructionAdd {
                step: Some(step.into()),
                mode: Some(mode.into()),
                ..row("text", "", words)
            })
            .unwrap();
    };
    add("Old rule", "fix", "append");
    started(StepKind::Fix);
    let id = instructions.items().unwrap()[0]["id"].as_i64().unwrap();
    instructions.remove_typed(id).unwrap();
    add("New rule", "fix", "append");
    let after_remove = changed();
    instructions.remove_typed(id).unwrap();
    add("Old main", "check", "main");
    started(StepKind::Check);
    add("New main", "check", "main");
    let after_replace = changed();
    std::fs::remove_dir_all(&path).unwrap();
    assert_eq!((after_remove, after_replace), (false, false));
}

#[test]
fn a_row_for_push_pr_merge_or_jira_is_refused() {
    let (path, state_dir) = folder("guarded");
    let instructions = Instructions {
        state_dir: &state_dir,
    };
    let said: Vec<String> = ["push", "pr", "merge", "jira"]
        .into_iter()
        .map(|step| {
            instructions
                .add_typed(&InstructionAdd {
                    step: Some(step.into()),
                    ..row("text", "", "x")
                })
                .unwrap_err()
                .to_string()
        })
        .collect();
    let list = instructions.list_file().exists();
    std::fs::remove_dir_all(&path).unwrap();
    assert_eq!(
        said,
        [
            "PR Watch's guard owns push: no layer reaches it",
            "PR Watch's guard owns pr: no layer reaches it",
            "PR Watch's guard owns merge: no layer reaches it",
            "PR Watch's guard owns jira: no layer reaches it",
        ]
    );
    assert!(!list);
}

#[test]
fn pieces_come_every_repo_first_then_the_repos_own_and_hold_no_other_step() {
    let (path, state_dir) = with_repo("pieces");
    let instructions = Instructions {
        state_dir: &state_dir,
    };
    for (place, words, step) in [
        ("api", "Own one", "build"),
        ("", "Every one", "build"),
        ("", "A review rule", "review"),
        ("", "Every two", "build"),
    ] {
        instructions
            .add_typed(&InstructionAdd {
                step: Some(step.into()),
                ..row("text", place, words)
            })
            .unwrap();
    }
    let (main, appends) = texts(
        &instructions.pieces(StepKind::Build, "api").unwrap(),
        &instructions,
    );
    let (_, elsewhere) = texts(
        &instructions.pieces(StepKind::Build, "web").unwrap(),
        &instructions,
    );
    std::fs::remove_dir_all(&path).unwrap();
    assert_eq!(main, None);
    assert_eq!(appends, ["Every one", "Every two", "Own one"]);
    assert_eq!(elsewhere, ["Every one", "Every two"]);
}

#[test]
fn remove_logs_when_forgetting_seen_fails() {
    let (path, state_dir) = with_repo("forget-seen-fails");
    let instructions = Instructions {
        state_dir: &state_dir,
    };
    instructions
        .add_typed(&InstructionAdd {
            step: Some("build".into()),
            ..row("text", "", "x")
        })
        .unwrap();
    let id = instructions.items().unwrap()[0]["id"].as_i64().unwrap();
    std::fs::create_dir_all(state_dir.join("instructions").join(".seen.lock")).unwrap();

    let (done, lines) = prw_core::log::captured(|| instructions.remove_typed(id));
    let _ = std::fs::remove_dir_all(&path);

    assert!(done.is_ok(), "{done:?}");
    assert!(
        lines
            .iter()
            .any(|l| l.contains("save failed (forget seen instruction)")),
        "{lines:?}"
    );
}

#[test]
fn typed_instruction_methods_add_edit_and_remove_a_row() {
    let (path, state_dir) = with_repo("typed-instr");
    let instructions = Instructions {
        state_dir: &state_dir,
    };
    instructions
        .add_typed(&InstructionAdd {
            kind: "text".into(),
            place: String::new(),
            value: "Be concise".into(),
            step: Some("build".into()),
            mode: Some("append".into()),
        })
        .unwrap();
    let listed = instructions.listed_typed();
    assert_eq!(listed.items.len(), 1);
    assert_eq!(listed.items[0].words.shown, "Be concise");
    instructions
        .edit_typed(&InstructionEdit {
            id: listed.items[0].id,
            place: "api".into(),
            value: "Stay short".into(),
        })
        .unwrap();
    assert_eq!(
        instructions.listed_typed().items[0].words.shown,
        "Stay short"
    );
    instructions.choose_mine_typed("").unwrap();
    instructions.remove_typed(listed.items[0].id).unwrap();
    assert_eq!(instructions.listed_typed().items, Vec::new());
    std::fs::remove_dir_all(&path).unwrap();
}

#[test]
fn a_row_with_no_step_is_read_by_the_review_in_the_step_a_build_moves_it_to() {
    assert_eq!(
        prw_pr::instructionrow::InstructionRow::BUILD,
        StepKind::Build.key()
    );
}

fn cut(instructions: &Instructions) -> Vec<u8> {
    let list = instructions.list_file();
    let whole = std::fs::read(&list).unwrap();
    let half = whole[..whole.len() / 2].to_vec();
    std::fs::write(&list, &half).unwrap();
    half
}

#[test]
fn a_change_to_a_list_that_cannot_be_read_is_refused_and_leaves_the_file_alone() {
    let (path, state_dir) = folder("cut-change");
    let instructions = Instructions {
        state_dir: &state_dir,
    };
    for words in ["Be brief", "Be kind"] {
        instructions.add_typed(&row("text", "", words)).unwrap();
    }
    let half = cut(&instructions);
    let list = instructions.list_file();
    let said = instructions
        .add_typed(&row("text", "", "No mocks"))
        .map_err(|why| why.to_string());
    let after = std::fs::read(&list).unwrap();
    std::fs::remove_dir_all(&path).unwrap();
    assert_eq!(
        String::from_utf8(after).unwrap(),
        String::from_utf8(half).unwrap()
    );
    let said = said.unwrap_err();
    let start = format!(
        "your instructions list cannot be read: {}: ",
        list.display()
    );
    assert!(said.starts_with(&start), "{said}");
}

#[test]
fn a_list_that_cannot_be_read_gives_no_pieces_and_no_triage_rules() {
    let (path, state_dir) = folder("cut-read");
    let instructions = Instructions {
        state_dir: &state_dir,
    };
    instructions
        .add_typed(&row("text", "", "Be brief"))
        .unwrap();
    cut(&instructions);
    let pieces = instructions.pieces(StepKind::Build, "api").is_err();
    let triage = instructions.for_triage(Cli::Claude).is_err();
    std::fs::remove_dir_all(&path).unwrap();
    assert_eq!((pieces, triage), (true, true));
}

#[test]
fn json_that_holds_no_list_of_items_cannot_be_read() {
    let (path, state_dir) = folder("no-items");
    let instructions = Instructions {
        state_dir: &state_dir,
    };
    std::fs::create_dir_all(instructions.folder()).unwrap();
    let refused = [r#"{"items": 3}"#, "[]"].map(|text| {
        std::fs::write(instructions.list_file(), text).unwrap();
        instructions.items().is_err()
    });
    std::fs::remove_dir_all(&path).unwrap();
    assert_eq!(refused, [true, true]);
}

#[test]
fn with_no_list_file_there_are_no_instructions_and_the_first_is_added() {
    let (path, state_dir) = folder("no-list");
    let instructions = Instructions {
        state_dir: &state_dir,
    };
    let items = instructions.items().unwrap();
    let pieces = instructions.pieces(StepKind::Build, "api").unwrap();
    instructions
        .add_typed(&row("text", "", "Be brief"))
        .unwrap();
    let added = instructions.items().unwrap().len();
    std::fs::remove_dir_all(&path).unwrap();
    assert_eq!(items, Vec::<Value>::new());
    assert_eq!(pieces.main, None);
    assert_eq!(pieces.appends, Vec::<Value>::new());
    assert_eq!(added, 1);
}

#[test]
fn the_settings_list_says_and_logs_that_it_cannot_be_read() {
    let (path, state_dir) = folder("cut-listed");
    let instructions = Instructions {
        state_dir: &state_dir,
    };
    instructions
        .add_typed(&row("text", "", "Be brief"))
        .unwrap();
    cut(&instructions);
    let (listed, logged) = log::captured(|| instructions.listed_typed());
    std::fs::remove_dir_all(&path).unwrap();
    let unread = listed.items_unread.unwrap();
    assert!(
        unread.starts_with("your instructions list cannot be read: "),
        "{unread}"
    );
    assert!(
        logged
            .iter()
            .any(|line| line.contains("your instructions list cannot be read: ")),
        "{logged:?}"
    );
}

#[test]
fn learned_rules_that_cannot_be_read_are_said_beside_a_list_that_was_read() {
    let (path, state_dir) = folder("learned-unread");
    let instructions = Instructions {
        state_dir: &state_dir,
    };
    let fresh = instructions.listed_typed();
    instructions
        .add_typed(&row("text", "", "Be brief"))
        .unwrap();
    std::fs::write(state_dir.db(), "not a database, only words ".repeat(200)).unwrap();
    let (broken, _) = log::captured(|| instructions.listed_typed());
    std::fs::remove_dir_all(&path).unwrap();
    assert_eq!((fresh.items_unread, fresh.learned_unread), (None, None));
    assert_eq!((broken.items.len(), broken.items_unread), (1, None));
    let unread = broken.learned_unread.unwrap();
    assert!(
        unread.starts_with("your learned rules cannot be read: "),
        "{unread}"
    );
}
