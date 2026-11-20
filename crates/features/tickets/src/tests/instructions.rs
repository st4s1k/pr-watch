use super::*;
use serde_json::json;

#[test]
#[allow(clippy::disallowed_methods)] // a temporary state folder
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
