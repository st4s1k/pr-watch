use prw_core::git::MockGit;
use prw_core::session::Tool;
use prw_types::statedir::StateDir;

use super::{slug_from_remote, GitHubRead};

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

#[test]
fn repo_name_reads_watched_repo_and_parses_https_and_ssh_remotes() {
    let folder = std::env::temp_dir().join(format!("prw-reads-{}-repo", std::process::id()));
    std::fs::create_dir_all(&folder).expect("a folder");
    let state_dir = StateDir::new(&folder);
    std::fs::write(
        state_dir.config(),
        r#"{"me": "me", "repos": [{"repo": "acme/orders", "name": "orders"}]}"#,
    )
    .expect("a config");
    assert_eq!(
        GitHubRead::repo_name(&state_dir, Some("orders"), Err("no git"))
            .unwrap()
            .as_str(),
        "acme/orders\n"
    );
    let _ = std::fs::remove_dir_all(&folder);
    assert_eq!(
        slug_from_remote("https://github.com/acme/orders.git").as_deref(),
        Some("acme/orders")
    );
    assert_eq!(
        slug_from_remote("git@ghe.example.com:acme/orders.git").as_deref(),
        Some("acme/orders")
    );
    let mut git = MockGit::new();
    git.expect_remote_url()
        .returning(|_| Some("https://github.com/acme/orders.git".into()));
    assert_eq!(
        GitHubRead::repo_name(&state_dir, None, Ok(&git))
            .unwrap()
            .as_str(),
        "acme/orders\n"
    );
}
