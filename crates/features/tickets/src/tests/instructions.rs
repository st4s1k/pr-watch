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
