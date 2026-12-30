use prw_action::action::JiraWord;
use prw_action::wire::Args;
use prw_core::session::env::clear_agent_session_marks;
use prw_types::statedir::StateDir;

use super::Word;
use crate::docs::board;

#[test]
fn credential_is_refused_inside_agent_sessions_without_reading_board() {
    let dir = StateDir::from(std::path::PathBuf::from("/tmp/unused"));
    let args = Args::parse(&[]).unwrap();
    for (key, value) in [
        ("PR_WATCH_BACKGROUND", "session-1"),
        ("PRW_SESSION_KIND", "chat"),
        ("CLAUDECODE", "1"),
        ("CLAUDE_CODE_ENTRYPOINT", "cli"),
        ("ANTIGRAVITY_CLI_ALIAS", "agy"),
    ] {
        clear_agent_session_marks();
        std::env::set_var(key, value);
        let mut board = board();
        board.expect_credential().times(0);
        let word = Word::new(&dir, &args, &board, None, None);
        let err = word.run(Ok(JiraWord::Credential)).unwrap_err();
        assert_eq!(err.code, 1, "{key}={value}: {err:?}");
    }
    clear_agent_session_marks();
}
