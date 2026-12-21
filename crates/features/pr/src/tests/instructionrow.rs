use super::*;
use serde_json::json;

#[test]
fn a_windows_rules_file_under_home_is_read_from_home_with_either_slash() {
    let home = Path::new("/home/you");
    assert_eq!(
        InstructionRow::home_path(System::Windows, home, "~\\rules.md"),
        home.join("rules.md")
    );
    assert_eq!(
        InstructionRow::home_path(System::Windows, home, "~/rules.md"),
        home.join("rules.md")
    );
}

#[test]
fn a_mac_path_under_home_takes_only_the_forward_slash() {
    let home = Path::new("/Users/you");
    assert_eq!(
        InstructionRow::home_path(System::Mac, home, "~/rules.md"),
        home.join("rules.md")
    );
    assert_eq!(
        InstructionRow::home_path(System::Mac, home, "~\\rules.md"),
        PathBuf::from("~\\rules.md")
    );
}

#[test]
fn a_row_with_no_step_is_in_the_build_step_only() {
    let unstepped = json!({"kind": "text", "value": "x"});
    let review = json!({"kind": "text", "value": "x", "step": "review"});
    assert!(InstructionRow::in_step(&unstepped, "build"));
    assert!(!InstructionRow::in_step(&unstepped, "review"));
    assert!(InstructionRow::in_step(&review, "review"));
    assert!(!InstructionRow::in_step(&review, "build"));
}

#[test]
fn a_row_of_an_unknown_kind_is_not_read() {
    let state_dir = StateDir::new(Path::new("/nowhere"));
    assert!(InstructionRow::of(&state_dir, &json!({"kind": "link", "value": "x"})).is_none());
}
