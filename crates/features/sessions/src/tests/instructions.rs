use super::*;
use serde_json::json;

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
    .add(&json!({"kind": "text", "where": "", "value": "Be brief"}))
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
    let path = std::env::temp_dir().join(format!("prw-instr-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&path);
    std::fs::create_dir_all(&path).unwrap();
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
        .add(&json!({"kind": "text", "where": "", "value": "\n  Be brief\nand kind"}))
        .unwrap();
    instructions
        .add(&json!({"kind": "file", "where": "api", "value": rules.display().to_string()}))
        .unwrap();
    let listed = instructions.listed();
    std::fs::remove_dir_all(&path).unwrap();
    let words: Vec<(String, String, String)> = listed["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|one| {
            let w = &one["words"];
            let text = |key: &str| w[key].as_str().unwrap().to_string();
            (text("place"), text("kind"), text("shown"))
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
        listed["items"][0]["words"]["places"],
        json!([{"v": "", "l": "Every repo"}, {"v": "api", "l": "api"}])
    );
}

#[test]
fn a_place_no_longer_watched_is_a_choice_of_its_own_marked_so() {
    let (path, state_dir) = folder("not-watched");
    let instructions = Instructions {
        state_dir: &state_dir,
    };
    instructions
        .add(&json!({"kind": "text", "where": "", "value": "x"}))
        .unwrap();
    let mut listed = instructions.listed();
    std::fs::remove_dir_all(&path).unwrap();
    listed["items"][0]["where"] = json!("old");
    let places = Instructions::places(&listed["items"][0], &["api".to_string()]);
    assert_eq!(
        places,
        json!([{"v": "", "l": "Every repo"}, {"v": "api", "l": "api"}, {"v": "old", "l": "old · not watched"}])
    );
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
    let shown = instructions.mine_shown();
    std::fs::remove_dir_all(&path).unwrap();
    assert_eq!(shown["choices"][0], json!(["", "None"]));
    assert_eq!(
        shown["choices"].as_array().unwrap().last().unwrap(),
        &json!(["old-skill", "old-skill · gone"])
    );
    assert!(shown["gone"].as_str().is_some_and(|why| !why.is_empty()));
    assert!(shown["said"]
        .as_str()
        .unwrap()
        .starts_with(|c: char| c.is_uppercase()));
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
    let rows = instructions.items();
    let once = std::fs::read(&list).unwrap();
    instructions.items();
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
            .add(&json!({"kind": "text", "where": "", "value": words, "step": "conflict", "mode": "main"}))
            .unwrap();
    }
    let (main, appends) = texts(&instructions.pieces(StepKind::Conflict, ""), &instructions);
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
        .add(&json!({"kind": "text", "where": "", "value": "Mine", "step": "fix", "mode": "main"}))
        .unwrap();
    let id = instructions.items()[0]["id"].clone();
    instructions.remove(&json!({"id": id})).unwrap();
    let main = instructions.pieces(StepKind::Fix, "").main;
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
            .iter()
            .map(|one| crate::seen::Piece {
                id: one["id"].clone(),
                bytes: instructions.bytes_of(one).unwrap(),
            })
            .collect();
        seen.record(step, &pieces).unwrap();
    };
    let changed = || instructions.listed()["items"][0]["changed"].clone();
    let add = |words: &str, step: &str, mode: &str| {
        instructions
            .add(&json!({"kind": "text", "where": "", "value": words, "step": step, "mode": mode}))
            .unwrap();
    };
    add("Old rule", "fix", "append");
    started(StepKind::Fix);
    let id = instructions.items()[0]["id"].clone();
    instructions.remove(&json!({"id": id})).unwrap();
    add("New rule", "fix", "append");
    let after_remove = changed();
    instructions.remove(&json!({"id": id})).unwrap();
    add("Old main", "check", "main");
    started(StepKind::Check);
    add("New main", "check", "main");
    let after_replace = changed();
    std::fs::remove_dir_all(&path).unwrap();
    assert_eq!((after_remove, after_replace), (json!(false), json!(false)));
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
                .add(&json!({"kind": "text", "where": "", "value": "x", "step": step}))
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
            .add(&json!({"kind": "text", "where": place, "value": words, "step": step}))
            .unwrap();
    }
    let (main, appends) = texts(&instructions.pieces(StepKind::Build, "api"), &instructions);
    let (_, elsewhere) = texts(&instructions.pieces(StepKind::Build, "web"), &instructions);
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
        .add(&json!({"kind": "text", "where": "", "value": "x", "step": "build"}))
        .unwrap();
    let id = instructions.items()[0]["id"].clone();
    std::fs::create_dir_all(state_dir.join("instructions").join(".seen.lock")).unwrap();

    let (done, lines) = prw_core::log::captured(|| instructions.remove(&json!({"id": id})));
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
fn typed_instruction_methods_match_json_and_bypass_value_round_trip() {
    let (path, state_dir) = with_repo("typed-instr");
    let instructions = Instructions {
        state_dir: &state_dir,
    };
    instructions
        .add_typed(&prw_answers::instructions::InstructionAdd {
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
    let from_json: prw_answers::instructions::Instructions =
        serde_json::from_value(instructions.listed()).unwrap();
    assert_eq!(listed, from_json);
    instructions
        .edit_typed(&prw_answers::instructions::InstructionEdit {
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
