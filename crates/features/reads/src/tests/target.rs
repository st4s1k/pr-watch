use std::path::PathBuf;

use prw_types::statedir::StateDir;

use super::Target;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Found {
    full_name: String,
    short_name: String,
    commit: Option<String>,
    watched: bool,
}

fn found(full_name: &str, short_name: &str, commit: Option<&str>, watched: bool) -> Found {
    Found {
        full_name: full_name.into(),
        short_name: short_name.into(),
        commit: commit.map(String::from),
        watched,
    }
}

struct Home {
    folder: PathBuf,
    state_dir: StateDir,
}

impl Home {
    fn new(name: &str, repos: &str) -> Home {
        let folder = std::env::temp_dir().join(format!("prw-target-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        let state_dir = StateDir::new(&folder);
        std::fs::write(
            state_dir.config(),
            format!(r#"{{"me": "me", "repos": {repos}}}"#),
        )
        .expect("a config");
        Home { folder, state_dir }
    }

    fn of(&self, text: &str) -> Result<Found, (u8, String)> {
        Target::of(&self.state_dir, text)
            .map(|target| Found {
                full_name: target.repo.gh_arg(),
                short_name: target.repo.name.to_string(),
                commit: target.commit,
                watched: target.watched,
            })
            .map_err(|why| (why.code, why.line))
    }
}

impl Drop for Home {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.folder);
    }
}

const ONE_OWNER: &str = r#"[{"repo": "acme/orders", "name": "orders"}]"#;
const TWO_OWNERS: &str =
    r#"[{"repo": "acme/orders", "name": "orders"}, {"repo": "globex/ledger", "name": "ledger"}]"#;
const TWO_HOSTS: &str = r#"[{"repo": "acme/orders", "name": "orders"}, {"repo": "acme/ledger", "name": "ledger", "host": "ghe.test"}]"#;

fn said(found: Result<Found, (u8, String)>) -> String {
    found.unwrap_err().1
}

#[test]
fn a_watched_name_reads_as_before_with_or_without_its_owner() {
    let home = Home::new("watched", ONE_OWNER);
    let watched = found("acme/orders", "orders", None, true);
    assert_eq!(home.of("orders"), Ok(watched.clone()));
    assert_eq!(home.of("acme/orders"), Ok(watched));
}

#[test]
fn a_watched_name_can_be_pinned_to_a_commit() {
    let home = Home::new("pinned-watched", ONE_OWNER);
    assert_eq!(
        home.of("orders@abc1234"),
        Ok(found("acme/orders", "orders", Some("abc1234"), true))
    );
}

#[test]
fn a_bare_name_that_is_not_watched_lives_under_the_owner_of_the_watched_repos() {
    let home = Home::new("bare", ONE_OWNER);
    assert_eq!(
        home.of("money-lib@abc1234"),
        Ok(found(
            "acme/money-lib",
            "acme__money-lib",
            Some("abc1234"),
            false
        ))
    );
    assert_eq!(home.of("money-lib").unwrap().commit, None);
}

#[test]
fn an_owner_and_name_reads_any_repo_whoever_owns_it() {
    let home = Home::new("owner", ONE_OWNER);
    let found = home.of("globex/money-lib@abc1234").unwrap();
    assert_eq!(found.full_name, "globex/money-lib");
    assert!(!found.watched);
}

#[test]
fn a_bare_name_with_two_owners_among_the_watched_repos_asks_for_owner_slash_repo() {
    let home = Home::new("two-owners", TWO_OWNERS);
    assert!(said(home.of("money-lib")).ends_with("give owner/repo"));
    assert!(home.of("acme/money-lib").is_ok());
}

#[test]
fn a_bare_name_with_two_hosts_among_the_watched_repos_asks_for_owner_slash_repo() {
    let home = Home::new("two-hosts", TWO_HOSTS);
    assert!(said(home.of("money-lib")).ends_with("give owner/repo"));
}

#[test]
fn an_unwatched_repo_on_an_enterprise_host_keeps_the_host() {
    let home = Home::new(
        "enterprise",
        r#"[{"repo": "acme/orders", "name": "orders", "host": "ghe.test"}]"#,
    );
    assert_eq!(
        home.of("money-lib").unwrap().full_name,
        "ghe.test/acme/money-lib"
    );
}

#[test]
fn a_bad_shape_is_not_a_repo_name_and_a_bad_commit_is_not_a_commit() {
    let home = Home::new("bad", ONE_OWNER);
    for text in ["", "a/b/c", "../x", "acme/", "/x", "@abc1234", "a b"] {
        assert_eq!(
            home.of(text),
            Err((2, format!("{text:?} is not a repo name"))),
            "{text}"
        );
    }
    assert_eq!(
        home.of("money-lib@zz"),
        Err((2, "\"zz\" is not a commit".to_string()))
    );
    assert_eq!(
        home.of("money-lib@"),
        Err((2, "\"\" is not a commit".to_string()))
    );
}
