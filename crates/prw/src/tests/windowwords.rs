use super::*;

#[test]
fn check_now_answers_why_it_could_not_when_no_serve_runs() {
    let folder = std::env::temp_dir().join(format!("prw-window-words-{}", std::process::id()));
    let said = Served(StateDir::new(folder.clone()))
        .check_now()
        .recv()
        .unwrap();
    assert_eq!(said, "prw serve is not running");
    std::fs::remove_dir_all(&folder).unwrap();
}
