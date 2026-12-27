use std::collections::BTreeMap;
use std::fs;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;

use prw_answers::accounts::{GithubHost, HostLogin};
use prw_core::cli::loginstatus::LoginStatus;
use prw_core::cli::providers::Providers;
use prw_core::cli::Cli;
use prw_core::githost::MockGitHost;
use prw_core::process::Failed;
use prw_core::programs::MockPrograms;
use prw_core::ticketboard::MockTicketBoard;
use prw_core::tokens::TokenPlace;
use prw_types::statedir::StateDir;
use prw_types::GitLogin;
use serde_json::{json, Value};

use super::Accounts;
use prw_types::fresh_dir;

fn programs() -> MockPrograms {
    programs_signing_in(|cli, state| cli.provider().login_status(state))
}

fn programs_signing_in(
    sign_in: impl FnMut(Cli, &StateDir) -> LoginStatus + Send + 'static,
) -> MockPrograms {
    let mut programs = MockPrograms::new();
    programs
        .expect_mac_name()
        .returning(|| "Ann's Mac".to_string());
    programs.expect_sign_in().returning(sign_in);
    programs
}

fn git_host(
    login: impl Fn(&str) -> Result<Option<GitLogin>, Failed> + Send + 'static,
    place: impl Fn(&str) -> TokenPlace + Send + 'static,
    page: impl Fn(&str, &str) -> String + Send + 'static,
) -> MockGitHost {
    let mut account = MockGitHost::new();
    account.expect_quick_login().returning(login);
    account.expect_token_place().returning(place);
    account.expect_token_page().returning(page);
    account
}

fn ticket_board(
    sign_in: impl Fn() -> Result<(), prw_core::ticketboard::signedout::SignedOut> + Send + 'static,
) -> MockTicketBoard {
    let mut board = MockTicketBoard::new();
    board.expect_login_info().returning(Default::default);
    board.expect_sign_in().returning(sign_in);
    board
}

fn empty_board() -> MockTicketBoard {
    ticket_board(|| Err(prw_core::ticketboard::signedout::SignedOut::NothingSaved))
}

fn hosts_answered(
    folder: &str,
    repos: &Value,
    login: impl Fn(&str) -> Result<Option<GitLogin>, Failed> + Send + 'static,
    place: impl Fn(&str) -> TokenPlace + Send + 'static,
) -> Value {
    let _standins = crate::standins::StandIns::signed_out();
    let dir = fresh_dir(folder);
    let state_dir = StateDir::new(&dir);
    fs::write(state_dir.config(), json!({"repos": repos}).to_string()).unwrap();

    let account = git_host(login, place, |host, note| {
        format!("https://{host}/tokens?note={note}")
    });
    let board = empty_board();

    let answered =
        Accounts::of(&state_dir, None, Ok(&account), &programs(), &board).answer(&BTreeMap::new());
    let _ = fs::remove_dir_all(&dir);
    answered["github"]["hosts"].clone()
}

#[test]
fn github_lists_one_row_per_repo_host() {
    let hosts = hosts_answered(
        "prw-accounts-hosts",
        &json!([{"repo": "acme/api"}, {"repo": "acme/web", "host": "ghe.acme.test"}]),
        |host| match host {
            "ghe.acme.test" => Ok(Some("work-octo".parse().unwrap())),
            _ => Ok(None),
        },
        |host| match host {
            "ghe.acme.test" => TokenPlace::Store,
            _ => TokenPlace::None,
        },
    );

    assert_eq!(
        hosts,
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
                "why": "",
                "tokenPlace": "none",
                "tokenPage": "https://github.com/tokens?note=Ann's Mac"
            }
        ])
    );
}

fn signed_out_host(
    login: impl Fn(&str) -> Result<Option<GitLogin>, Failed> + Send + 'static,
    place: TokenPlace,
) -> GithubHost {
    let repos = json!([{"repo": "acme/api"}]);
    let hosts = hosts_answered("prw-accounts-refused", &repos, login, move |_| place);
    serde_json::from_value(hosts[0].clone()).unwrap()
}

#[test]
fn a_host_that_is_not_signed_in_says_whether_it_has_no_token_or_github_refused_it() {
    let none = signed_out_host(|_| Ok(None), TokenPlace::None);
    assert_eq!(none.login(), HostLogin::NoToken);

    let old = signed_out_host(|_| Ok(None), TokenPlace::Store);
    assert_eq!(
        old.login(),
        HostLogin::Failed("GitHub refused the saved token.")
    );

    let told = signed_out_host(
        |_| Err(Failed::Said("the token has expired".into())),
        TokenPlace::Store,
    );
    assert!(
        matches!(told.login(), HostLogin::Failed(why) if why.contains("the token has expired")),
        "{told:?}"
    );
}

#[test]
fn accounts_caches_claude_account_label_across_polls_and_says_why_jira_is_unread() {
    let dir = fresh_dir("prw-accounts-claude");
    let looks = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&looks);
    let programs = programs_signing_in(move |cli, _| match cli {
        Cli::Claude => {
            counted.fetch_add(1, Ordering::SeqCst);
            LoginStatus::SignedIn("lena@acme.test · Pro plan".into(), None)
        }
        Cli::Agy => LoginStatus::SignedOut("signed out".into()),
    });
    Providers::clear_cache();

    let state_dir = StateDir::new(&dir);
    fs::write(state_dir.config(), "{}").unwrap();
    let account = git_host(
        |_| Ok(Some("octo".parse().unwrap())),
        |_| TokenPlace::Store,
        |_, _| String::new(),
    );
    let board = ticket_board(|| {
        Err(prw_core::ticketboard::signedout::SignedOut::Unread(
            prw_core::jira::Fail::Failed {
                status: None,
                line: "the keychain is locked".into(),
            },
        ))
    });

    let sign_ins = BTreeMap::new();
    let first = Accounts::of(&state_dir, None, Ok(&account), &programs, &board).answer(&sign_ins);
    let second = Accounts::of(&state_dir, None, Ok(&account), &programs, &board).answer(&sign_ins);
    let runs = looks.load(Ordering::SeqCst);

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
    assert_eq!(first["jira"]["signedIn"], true);
    assert_eq!(first["jira"]["unread"], "the keychain is locked");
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
    let account = git_host(|_| Ok(None), |_| TokenPlace::Store, |_, _| String::new());
    let board = empty_board();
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
    let dir = fresh_dir("prw-accounts-stamp");
    let state_dir = StateDir::new(&dir);
    fs::write(
        state_dir.config(),
        json!({"repos": [{"repo": "acme/orders"}]}).to_string(),
    )
    .unwrap();
    let account = git_host(
        |_| Ok(None),
        |_| TokenPlace::None,
        |host, note| format!("https://{host}/tokens?note={note}"),
    );
    let board = empty_board();
    let answered =
        Accounts::of(&state_dir, None, Ok(&account), &programs(), &board).answer(&BTreeMap::new());
    assert_eq!(
        answered["stamp"],
        json!(crate::file::ConfigFile::of(&state_dir).stamp())
    );
}

#[test]
fn uninstalled_providers_report_install_url_and_no_sign_in_state() {
    let dir = fresh_dir("prw-accounts-uninstalled");
    let programs = programs_signing_in(|cli, _| match cli {
        Cli::Claude => LoginStatus::SignedOut("claude is not installed".into()),
        Cli::Agy => LoginStatus::SignedOut("agy is not logged in".into()),
    });
    Providers::clear_cache();

    let state_dir = StateDir::new(&dir);
    fs::write(state_dir.config(), "{}").unwrap();
    let account = git_host(|_| Ok(None), |_| TokenPlace::None, |_, _| String::new());
    let board = empty_board();

    let sign_ins = BTreeMap::from([
        ("claude".to_string(), json!({"running": false})),
        ("agy".to_string(), json!({"running": false})),
    ]);
    let answered =
        Accounts::of(&state_dir, None, Ok(&account), &programs, &board).answer(&sign_ins);
    Providers::clear_cache();
    let _ = fs::remove_dir_all(&dir);

    assert_eq!(answered["provider"]["claude"]["installed"], false);
    assert_eq!(
        answered["provider"]["claude"]["installUrl"],
        "https://docs.claude.com/en/docs/claude-code/setup"
    );
    assert_eq!(answered["provider"]["claude"]["signIn"], json!(null));

    assert_eq!(answered["provider"]["agy"]["installed"], true);
    assert_eq!(answered["provider"]["agy"]["installUrl"], json!(null));
    assert_eq!(
        answered["provider"]["agy"]["signIn"],
        json!({"running": false})
    );
}
