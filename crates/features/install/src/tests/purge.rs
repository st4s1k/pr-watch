use super::Entries;

#[test]
fn the_files_that_mark_a_state_folder_go_last_so_a_stopped_uninstall_can_run_again() {
    let entries = Entries {
        ours: ["config.json", "logs", "pr-watch.db", "tokens"]
            .map(String::from)
            .to_vec(),
        ..Entries::default()
    };

    assert_eq!(
        entries.ours_with_the_marks_last(),
        ["logs", "tokens", "config.json", "pr-watch.db"]
    );
}
