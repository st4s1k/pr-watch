use std::collections::BTreeMap;
use std::fs;

use prw_core::cli::providers::Providers;
use prw_core::githost::MockGitHost;
use prw_core::programs::MockPrograms;
use prw_core::ticketboard::MockTicketBoard;
use prw_types::statedir::StateDir;
use serde_json::json;

use super::Accounts;

fn programs() -> MockPrograms {
    let mut programs = MockPrograms::new();
    programs
        .expect_mac_name()
        .returning(|| "Ann's Mac".to_string());
    programs
}

#[test]
fn github_lists_one_row_per_repo_host() {
    let dir = std::env::temp_dir().join(format!("prw-accounts-hosts-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let empty_bin = dir.join("empty-bin");
    fs::create_dir_all(&empty_bin).unwrap();
    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    std::env::set_var("PATH", &empty_bin);
    std::env::set_var("PRW_PLACES", &empty_bin);
    Providers::clear_cache();

    let state_dir = StateDir::new(&dir);
    fs::write(
        state_dir.config(),
        json!({
            "repos": [
                {"repo": "acme/api"},
                {"repo": "acme/web", "host": "ghe.acme.test"}
            ]
        })
        .to_string(),
    )
    .unwrap();

    let mut account = MockGitHost::new();
    account.expect_quick_login().returning(|host| match host {
        "ghe.acme.test" => Ok(Some("work-octo".parse().unwrap())),
        _ => Ok(None),
    });
    account
        .expect_token_page()
        .returning(|host, note| format!("https://{host}/tokens?note={note}"));
    let mut board = MockTicketBoard::new();
    board.expect_login_info().returning(Default::default);
    board.expect_signed_in().returning(|| false);

    let sign_ins = BTreeMap::new();
    let answered =
        Accounts::of(&state_dir, None, Ok(&account), &programs(), &board).answer(&sign_ins);

    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(v) => std::env::set_var("PRW_PLACES", v),
        None => std::env::remove_var("PRW_PLACES"),
    }
    Providers::clear_cache();

    assert_eq!(
        answered["github"]["hosts"],
        json!([
            {
                "host": "ghe.acme.test",
                "signedIn": "work-octo",
                "answered": true,
                "why": "",
                "tokenPage": "https://ghe.acme.test/tokens?note=Ann's Mac"
            },
            {
                "host": "github.com",
                "signedIn": "",
                "answered": true,
                "why": "Not signed in",
                "tokenPage": "https://github.com/tokens?note=Ann's Mac"
            }
        ])
    );
    let _ = fs::remove_dir_all(&dir);
}

#[cfg(unix)]
#[test]
fn accounts_caches_claude_account_label_across_polls() {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("prw-accounts-claude-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let bin = dir.join("bin");
    let count_file = dir.join("count");
    fs::create_dir_all(&bin).unwrap();
    let fake_claude = bin.join("claude");
    fs::write(
        &fake_claude,
        format!(
            "#!/bin/sh\necho x >> '{}'\necho '{{\"loggedIn\":true,\"email\":\"lena@acme.test\",\"subscriptionType\":\"pro\"}}'\n",
            count_file.display()
        ),
    )
    .unwrap();
    fs::set_permissions(&fake_claude, fs::Permissions::from_mode(0o755)).unwrap();

    let prev_path = std::env::var_os("PATH");
    let prev_places = std::env::var_os("PRW_PLACES");
    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    Providers::clear_cache();

    let state_dir = StateDir::new(&dir);
    fs::write(state_dir.config(), "{}").unwrap();
    let mut account = MockGitHost::new();
    account
        .expect_quick_login()
        .returning(|_| Ok(Some("octo".parse().unwrap())));
    account.expect_token_page().returning(|_, _| String::new());
    let mut board = MockTicketBoard::new();
    board.expect_login_info().returning(Default::default);
    board.expect_signed_in().returning(|| false);

    let sign_ins = BTreeMap::new();
    let first = Accounts::of(&state_dir, None, Ok(&account), &programs(), &board).answer(&sign_ins);
    let second =
        Accounts::of(&state_dir, None, Ok(&account), &programs(), &board).answer(&sign_ins);
    let runs = fs::read_to_string(&count_file).unwrap().lines().count();

    match prev_path {
        Some(v) => std::env::set_var("PATH", v),
        None => std::env::remove_var("PATH"),
    }
    match prev_places {
        Some(v) => std::env::set_var("PRW_PLACES", v),
        None => std::env::remove_var("PRW_PLACES"),
    }
    Providers::clear_cache();
    let _ = fs::remove_dir_all(&dir);

    assert_eq!(
        first["provider"]["claude"]["account"],
        "lena@acme.test · Pro plan"
    );
    assert_eq!(
        second["provider"]["claude"]["account"],
        "lena@acme.test · Pro plan"
    );
    assert_eq!(runs, 1);
}
