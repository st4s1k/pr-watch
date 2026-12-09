use prw_core::session::Tool;
use prw_types::statedir::StateDir;

use super::GitHubRead;

#[test]
fn a_repo_settings_do_not_list_is_a_usage_error_naming_the_watched_repos() {
    let folder = std::env::temp_dir().join(format!("prw-reads-{}-unlisted", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let state_dir = StateDir::new(&folder);
    std::fs::write(
        state_dir.config(),
        r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}, {"repo": "acme/ledger", "name": "ledger"}]}"#,
    )
    .expect("a config");

    let found = GitHubRead {
        state_dir: &state_dir,
        name: "billing",
        reads: Err("no gh"),
        branches: Err("no gh"),
        git: Err("no git"),
        tool: Tool::TicketWorkflow,
    }
    .repo();
    let _ = std::fs::remove_dir_all(&folder);

    let why = found
        .map(|repo| repo.name)
        .map_err(|why| (why.code, why.line));
    assert_eq!(
        why,
        Err((
            2,
            "billing is not one of your repos: orders, ledger".to_string()
        ))
    );
}
