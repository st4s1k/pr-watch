//! A session reads the full name of every watched repo, in the form `gh -R` takes: the first line of `prw read log`
//! and of `prw read code`. A review of one repo guessed another's name and read the wrong repo (2026-11-11). The
//! guard's refusal of a `gh` read names that word to the kinds that hold it.
use crate::common;

use common::gitworld::remote;
use common::guardworld::{bash, limits, refused, world};
use common::PRW;
use serde_json::json;
use testkit::Sandbox;

/// A sandbox watching orders and ledger on `host`; both clone from the one temp remote.
fn watching(host: &str) -> Sandbox {
    let s = Sandbox::new(PRW);
    let repos = json!([{"repo": "acme/orders", "name": "orders"}, {"repo": "acme/ledger", "name": "ledger"}]);
    s.config(&json!({"me": "me", "github_host": host, "repos": repos}).to_string());
    let remote = remote(&s);
    let gitconfig = s.home().join(".gitconfig");
    let mut text = std::fs::read_to_string(&gitconfig).unwrap();
    text.push_str(&format!(
        "[url \"{}\"]\n\tinsteadOf = https://{host}/acme/ledger.git\n",
        remote.dir.display()
    ));
    std::fs::write(&gitconfig, text).unwrap();
    s.world(&json!({"answers": []}).to_string());
    s
}

fn first_line(s: &Sandbox, words: &[&str]) -> String {
    let run = s.prw(words);
    assert_eq!(run.code, 0, "{}", run.err);
    run.out.lines().next().unwrap_or_default().to_string()
}

#[test]
fn the_log_and_the_search_of_another_watched_repo_start_with_its_full_name() {
    let s = watching("github.com");
    assert_eq!(
        first_line(&s, &["read", "log", "ledger"]),
        "gh -R acme/ledger"
    );
    assert_eq!(
        first_line(&s, &["read", "code", "ledger", "one"]),
        "gh -R acme/ledger"
    );
    assert_eq!(
        first_line(&s, &["read", "code", "ledger", "no-such-text"]),
        "gh -R acme/ledger"
    );
}

#[test]
fn on_an_enterprise_host_the_full_name_starts_with_the_host() {
    let s = watching("ghe.test");
    assert_eq!(
        first_line(&s, &["read", "log", "ledger"]),
        "gh -R ghe.test/acme/ledger"
    );
}

/// Passed before the fix too: `read` already refused an unlisted repo with the watched names.
#[test]
fn a_repo_settings_do_not_list_is_a_usage_error_naming_the_watched_repos() {
    let s = watching("github.com");
    let run = s.prw(&["read", "log", "billing"]);
    assert_eq!(run.code, 2, "{}", run.out);
    assert!(
        run.err
            .contains("billing is not one of your repos: orders, ledger"),
        "{}",
        run.err
    );
}

#[test]
fn a_refused_gh_read_names_the_word_that_prints_a_repos_full_name_to_the_kinds_that_hold_it() {
    let (s, folder) = world();
    let said = |kind: &str| {
        bash(
            &s,
            &limits(kind, &folder, &[]),
            &folder,
            "gh search repos x",
        )
    };
    for kind in ["review", "chat"] {
        let run = said(kind);
        assert!(refused(&run), "{kind}: {}", run.err);
        assert!(
            run.err.contains("`prw read log <repo>`"),
            "{kind}: {}",
            run.err
        );
    }
    let fix = said("fix");
    assert!(refused(&fix), "{}", fix.err);
    assert!(!fix.err.contains("prw read log"), "{}", fix.err);
}
