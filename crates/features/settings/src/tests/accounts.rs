use std::collections::BTreeMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;

use prw_core::account::MockAccount;
use prw_core::cli::providers::Providers;
use prw_core::githost::Unread;
use prw_core::reach::Reach;
use prw_core::ticketboard::MockTicketBoard;
use prw_types::statedir::StateDir;
use serde_json::json;

use super::Accounts;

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

    let mut account = MockAccount::new();
    account.expect_login().returning(|host| match host {
        "ghe.acme.test" => Ok("work-octo".parse().unwrap()),
        "github.com" => Err(Unread {
            why: "not logged in".into(),
            reach: Reach::Answered,
        }),
        other => Err(Unread {
            why: format!("unexpected {other}"),
            reach: Reach::Answered,
        }),
    });
    let mut board = MockTicketBoard::new();
    board.expect_login_info().returning(Default::default);
    board.expect_signed_in().returning(|| false);

    let sign_ins = BTreeMap::from([
        (
            "gh:ghe.acme.test".to_string(),
            json!({"target": "gh:ghe.acme.test", "done": true, "ok": false, "error": "stale"}),
        ),
        (
            "gh:github.com".to_string(),
            json!({"target": "gh:github.com", "code": "ABCD-1234"}),
        ),
    ]);
    let answered = Accounts::of(&state_dir, None, Ok(&account), &board).answer(&sign_ins);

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
                "signIn": null
            },
            {
                "host": "github.com",
                "signedIn": "",
                "answered": true,
                "why": "not logged in",
                "signIn": {"target": "gh:github.com", "code": "ABCD-1234"}
            }
        ])
    );
    let _ = fs::remove_dir_all(&dir);
}

#[test]
fn accounts_caches_claude_account_label_across_polls() {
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
    let mut account = MockAccount::new();
    account
        .expect_login()
        .returning(|_| Ok("octo".parse().unwrap()));
    let mut board = MockTicketBoard::new();
    board.expect_login_info().returning(Default::default);
    board.expect_signed_in().returning(|| false);

    let sign_ins = BTreeMap::new();
    let first = Accounts::of(&state_dir, None, Ok(&account), &board).answer(&sign_ins);
    let second = Accounts::of(&state_dir, None, Ok(&account), &board).answer(&sign_ins);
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
