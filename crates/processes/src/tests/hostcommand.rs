use super::*;

fn host<'a>(session: Option<&'a str>, state_dir: Option<&'a str>) -> HostCommand<'a> {
    HostCommand { session, state_dir }
}

#[test]
fn a_host_names_its_session_and_its_state_folder() {
    let command = "/Users/x/bin/pr-watch-session fix-1 --state-dir /Users/x/.pr-watch --job fix --ticket  --pr orders#7 -- claude --state-dir /else";
    assert_eq!(
        HostCommand::read(command),
        Some(host(Some("fix-1"), Some("/Users/x/.pr-watch")))
    );
}

#[test]
fn the_folder_of_the_program_and_the_state_folder_may_hold_spaces() {
    let command = "/Applications/PR Watch.app/Contents/Resources/bin/pr-watch-session fix-1 --state-dir /Users/x/my state/.pr-watch --job fix -- claude";
    assert_eq!(
        HostCommand::read(command),
        Some(host(Some("fix-1"), Some("/Users/x/my state/.pr-watch")))
    );
}

#[test]
fn a_windows_host_has_its_folder_without_the_quotes() {
    let command =
        r#"pr-watch-session fix-1 --state-dir "C:\Users\A B\.pr-watch" --job fix -- claude"#;
    assert_eq!(
        HostCommand::read(command),
        Some(host(Some("fix-1"), Some(r"C:\Users\A B\.pr-watch")))
    );
}

#[test]
fn a_host_without_the_word_has_no_folder_and_the_words_of_its_program_are_not_its_own() {
    assert_eq!(
        HostCommand::read("/x/pr-watch-session fix-1 --job fix -- claude --state-dir /else"),
        Some(host(Some("fix-1"), None))
    );
    assert_eq!(
        HostCommand::read("/x/pr-watch-session --state-dir /s -- claude"),
        Some(host(None, Some("/s")))
    );
}

#[test]
fn a_quoted_or_spaced_host_program_still_reads_its_session_and_state_dir() {
    let windows =
        r#""C:\Program Files\PR Watch\pr-watch-session.exe" chat-1 --state-dir C:\s -- claude"#;
    assert_eq!(
        HostCommand::read(windows),
        Some(host(Some("chat-1"), Some(r"C:\s")))
    );

    let single =
        "'/Users/x/My - Folder/pr-watch-session' chat-2 --state-dir '/Users/x/s dir' -- claude";
    assert_eq!(
        HostCommand::read(single),
        Some(host(Some("chat-2"), Some("/Users/x/s dir")))
    );

    let dashed = "/Users/x/My - Folder/bin/pr-watch-session fix-9 --state-dir /s -- agy";
    assert_eq!(
        HostCommand::read(dashed),
        Some(host(Some("fix-9"), Some("/s")))
    );
}

#[test]
fn a_command_that_only_names_the_program_is_no_host() {
    for command in [
        "/bin/zsh -c /x/pr-watch-session fix-1 --state-dir /s -- claude",
        "'/bin/zsh' -c /x/pr-watch-session fix-1 --state-dir /s -- claude",
        "grep pr-watch-session",
        "grep foo/pr-watch-session",
        "/x/pr-watch-sessions fix-1 --state-dir /s -- claude",
        "claude",
        "",
    ] {
        assert_eq!(HostCommand::read(command), None, "{command}");
    }
}
