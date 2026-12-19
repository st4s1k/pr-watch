use std::collections::BTreeMap;
use std::fs;

#[cfg(unix)]
use prw_core::cli::providers::Providers;
use prw_core::githost::MockGitHost;
use prw_core::programs::MockPrograms;
use prw_core::ticketboard::MockTicketBoard;
use prw_core::tokens::TokenPlace;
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
    let _standins = crate::standins::StandIns::signed_out();
    let dir = std::env::temp_dir().join(format!("prw-accounts-hosts-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();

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
    account.expect_token_place().returning(|host| match host {
        "ghe.acme.test" => TokenPlace::Store,
        _ => TokenPlace::None,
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

    assert_eq!(
        answered["github"]["hosts"],
        json!([
            {
                "host": "ghe.acme.test",
                "signedIn": "work-octo",
                "answered": true,
                "why": "",
                "tokenPlace": "store",
                "tokenPage": "https://ghe.acme.test/tokens?note=Ann's Mac"
            },
            {
                "host": "github.com",
                "signedIn": "",
                "answered": true,
                "why": "Not signed in",
                "tokenPlace": "none",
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
    account
        .expect_token_place()
        .returning(|_| TokenPlace::Store);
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

#[cfg(unix)]
fn accounts_with_programs(
    name: &str,
    claude: &str,
    agy: &str,
    then: impl FnOnce(&std::path::Path),
) -> [serde_json::Value; 2] {
    use std::os::unix::fs::PermissionsExt;
    let dir = std::env::temp_dir().join(format!("prw-accounts-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).unwrap();
    for (program, body) in [("claude", claude), ("agy", agy)] {
        let path = bin.join(program);
        fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755)).unwrap();
    }
    std::env::set_var("PATH", &bin);
    std::env::set_var("PRW_PLACES", &bin);
    prw_types::clock::fix("2026-12-17T11:39:00Z");
    Providers::clear_cache();
    let state_dir = StateDir::new(&dir);
    fs::write(state_dir.config(), "{}").unwrap();
    let mut account = MockGitHost::new();
    account.expect_quick_login().returning(|_| Ok(None));
    account
        .expect_token_place()
        .returning(|_| TokenPlace::Store);
    account.expect_token_page().returning(|_, _| String::new());
    let mut board = MockTicketBoard::new();
    board.expect_login_info().returning(Default::default);
    board.expect_signed_in().returning(|| false);
    let sign_ins = BTreeMap::from([("claude".to_string(), json!({"running": false}))]);
    let ask = || {
        Accounts::of(&state_dir, None, Ok(&account), &programs(), &board).answer(&sign_ins)
            ["provider"]["claude"]
            .clone()
    };
    let first = ask();
    then(&bin);
    let second = ask();
    Providers::clear_cache();
    let _ = fs::remove_dir_all(&dir);
    [first, second]
}

#[cfg(unix)]
#[test]
fn a_program_that_gave_no_answer_and_nothing_known_is_neither_signed_in_nor_signed_out() {
    let [row, _] = accounts_with_programs("unknown", "exit 1", "exit 1", |_| {});

    assert_eq!(row["signedIn"], false);
    assert_eq!(row["why"], "");
    assert_eq!(row["signIn"], json!(null));
    assert_eq!(
        row["noAnswer"],
        json!({"since": prw_types::clock::local_time(prw_types::clock::now()), "why": "Claude Code gave no readable answer"})
    );
}

#[cfg(unix)]
#[test]
fn a_program_that_gave_no_answer_after_a_good_look_keeps_its_account() {
    let [good, after] = accounts_with_programs(
        "known",
        r#"echo '{"loggedIn":true,"email":"lena@acme.test","subscriptionType":"pro"}'"#,
        "exit 1",
        |bin| {
            std::fs::write(bin.join("claude"), "#!/bin/sh\nexit 1\n").unwrap();
            Providers::look_again();
        },
    );

    assert_eq!(good["noAnswer"], json!(null));
    assert_eq!(after["signedIn"], true);
    assert_eq!(after["account"], "lena@acme.test · Pro plan");
    assert_eq!(after["signIn"], json!(null));
    assert_eq!(
        after["noAnswer"]["why"],
        "Claude Code gave no readable answer"
    );
}

#[cfg(unix)]
#[test]
fn a_program_that_says_signed_out_keeps_its_sign_in_button() {
    let [row, _] = accounts_with_programs("out", r#"echo '{"loggedIn": false}'"#, "exit 1", |_| {});

    assert_eq!(row["signedIn"], false);
    assert_eq!(row["why"], "claude is not logged in");
    assert_eq!(row["signIn"], json!({"running": false}));
    assert_eq!(row["noAnswer"], json!(null));
}

#[test]
fn the_answer_carries_the_stamp_of_the_file_it_was_read_from() {
    let dir = std::env::temp_dir().join(format!("prw-accounts-stamp-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let state_dir = StateDir::new(&dir);
    fs::write(
        state_dir.config(),
        json!({"repos": [{"repo": "acme/orders"}]}).to_string(),
    )
    .unwrap();
    let mut account = MockGitHost::new();
    account.expect_quick_login().returning(|_| Ok(None));
    account.expect_token_place().returning(|_| TokenPlace::None);
    account
        .expect_token_page()
        .returning(|host, note| format!("https://{host}/tokens?note={note}"));
    let mut board = MockTicketBoard::new();
    board.expect_login_info().returning(Default::default);
    board.expect_signed_in().returning(|| false);
    let answered =
        Accounts::of(&state_dir, None, Ok(&account), &programs(), &board).answer(&BTreeMap::new());
    assert_eq!(
        answered["stamp"],
        json!(crate::file::ConfigFile::of(&state_dir).stamp())
    );
}
