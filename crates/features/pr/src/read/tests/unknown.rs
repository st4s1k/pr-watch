use serde_json::{json, Value};
use testkit::Whole;

use super::node::Node;
use super::repo::Got;
use super::{waits, Repos};
use crate::check::JiraStep;
use crate::picture::Picture;
use prw_core::githost::remotepr::RemotePr;
use prw_core::githost::Keyed;
use prw_core::HostError;

fn node_with(mergeable: &str) -> Value {
    let mut node = Whole::pr();
    node["mergeable"] = json!(mergeable);
    node
}

fn picture(mergeable: &str) -> Picture {
    let pull = RemotePr::read(&node_with(mergeable)).expect("a whole node");
    Node::of("acme-orders", "me", &pull).picture().0
}

#[test]
fn unknown_mergeable_is_unsure() {
    let read = |answer| {
        let picture = picture(answer);
        (picture.flags.unsure, picture.main_diff.conflicts)
    };
    assert_eq!(read("UNKNOWN"), (true, false));
    assert_eq!(read("MERGEABLE"), (false, false));
    assert_eq!(read("CONFLICTING"), (false, true));
}

#[test]
fn a_node_with_no_mergeable_or_no_head_is_an_error() {
    for key in ["mergeable", "headRefOid"] {
        let mut node = node_with("MERGEABLE");
        node.as_object_mut().expect("a node").remove(key);
        assert!(RemotePr::read(&node).is_err(), "{key}");
    }
    let mut headless = node_with("MERGEABLE");
    headless["headRefOid"] = json!("");
    assert!(RemotePr::read(&headless).is_err());
}

fn read_after(picture: Picture, earlier: Picture) -> Picture {
    let mut repos = Repos::default();
    repos.before.insert(picture.key.clone(), earlier);
    repos.found.push(picture);
    repos.keep_unread(1_000);
    repos.found.remove(0)
}

fn conflicts_after(answer: &str) -> bool {
    let picture = picture(answer);
    let mut earlier = picture.clone();
    earlier.main_diff.conflicts = true;
    read_after(picture, earlier).main_diff.conflicts
}

fn team_ask_after(teams: Option<&[String]>) -> bool {
    let pull = RemotePr::read(&node_with("MERGEABLE")).expect("a whole node");
    let picture = Node::of("acme-orders", "me", &pull)
        .with_teams(teams)
        .picture()
        .0;
    let mut earlier = picture.clone();
    earlier.team_ask.team_requested = true;
    read_after(picture, earlier).team_ask.team_requested
}

#[test]
fn a_failed_team_read_keeps_the_last_team_ask() {
    assert!(team_ask_after(None));
}

#[test]
fn a_good_team_read_ends_a_team_ask_that_is_gone() {
    assert!(!team_ask_after(Some(&[])));
}

#[test]
fn unknown_after_conflicting_keeps_the_conflict_for_the_readers_of_it() {
    assert!(conflicts_after("UNKNOWN"));
}

#[test]
fn mergeable_after_conflicting_ends_the_conflict() {
    assert!(!conflicts_after("MERGEABLE"));
}

#[test]
fn a_cut_node_is_reported_as_not_read() {
    let mut cut = node_with("MERGEABLE");
    cut.as_object_mut().expect("a node").remove("merged");
    let read = RemotePr::read(&cut)
        .map(Some)
        .map_err(|why| HostError::Garbled {
            what: String::new(),
            why,
        });
    let mut got = Got::default();
    let seven = Keyed {
        key: prw_types::PrNumber::new(7),
        result: read,
    };
    assert!(got.pull(seven).is_none());
    let mut repos = Repos::default();
    repos.take("acme-orders", got);
    let report = repos.report(1, 0, Vec::new(), JiraStep::skipped(""));
    let unread = [(
        "acme-orders".to_string(),
        prw_types::PrNumber::new(7),
        "GitHub's read is cut (missing field `merged`)".to_string(),
    )];
    assert_eq!(report.unread, unread);
}

#[test]
fn only_a_wait_skips_a_repo_and_an_answer_of_github_fails_the_check() {
    assert!(waits("reading docs failed: gh: HTTP 502"));
    assert!(waits("reading docs failed: dial tcp: no such host"));
    assert!(!waits("reading docs failed: gh: HTTP 404"));
    assert!(!waits("reading docs failed: took too long"));
}

#[test]
fn cached_login_and_teams_skip_github_within_ttl_and_refetch_after() {
    use prw_core::githost::MockGitHost;
    use prw_store::store;
    use prw_types::settings;
    use std::path::Path;

    let conn = store::open(Path::new(":memory:")).unwrap();
    let repo = settings::Repo {
        repo: "acme/orders".parse().unwrap(),
        name: "orders".parse().unwrap(),
        host: String::new(),
        me: None,
        folder: String::new(),
    };
    let mut host = MockGitHost::new();
    host.expect_login()
        .times(2)
        .returning(|_| Ok("alice".parse().unwrap()));
    host.expect_my_teams()
        .times(2)
        .returning(|_| Ok(vec!["core".into()]));

    let now = 1_800_000_000;
    let first = Repos::resolve_logins(&conn, vec![repo.clone()], Some(&host), now);
    assert_eq!(
        first[0].me.as_ref().map(prw_types::GitLogin::as_str),
        Some("alice")
    );
    assert_eq!(
        prw_store::keep::Keep::on(&conn)
            .note_get("github_login", "github.com")
            .unwrap()
            .as_deref(),
        Some("alice")
    );
    let second = Repos::resolve_logins(&conn, vec![repo.clone()], Some(&host), now + 1800);
    assert_eq!(
        second[0].me.as_ref().map(prw_types::GitLogin::as_str),
        Some("alice")
    );
    let third = Repos::resolve_logins(&conn, vec![repo.clone()], Some(&host), now + 3600);
    assert_eq!(
        third[0].me.as_ref().map(prw_types::GitLogin::as_str),
        Some("alice")
    );

    let teams_first = Repos::teams_by_host(&conn, &host, std::slice::from_ref(&repo), now);
    assert_eq!(
        teams_first.get("").and_then(Option::as_deref),
        Some(&["core".to_string()][..])
    );
    let teams_cached = Repos::teams_by_host(&conn, &host, std::slice::from_ref(&repo), now + 1800);
    assert_eq!(
        teams_cached.get("").and_then(Option::as_deref),
        Some(&["core".to_string()][..])
    );
    let teams_expired = Repos::teams_by_host(&conn, &host, &[repo], now + 3600);
    assert_eq!(
        teams_expired.get("").and_then(Option::as_deref),
        Some(&["core".to_string()][..])
    );
}

#[test]
fn a_new_account_in_the_process_replaces_the_name_kept_for_the_commands() {
    use prw_core::login::LoginCache;
    use prw_store::loginnote::LoginNote;
    use prw_store::store;
    use prw_types::settings;
    use std::path::Path;

    let conn = store::open(Path::new(":memory:")).unwrap();
    let repo = settings::Repo {
        repo: "acme/orders".parse().unwrap(),
        name: "orders".parse().unwrap(),
        host: String::new(),
        me: None,
        folder: String::new(),
    };
    let now = 1_800_000_000;
    LoginCache::clear();
    LoginNote::on(&conn).keep("github.com", &"old".parse().unwrap(), now - 100);
    LoginCache::put("github.com", "new".parse().unwrap(), now - 50);

    let read = Repos::resolve_logins(&conn, vec![repo], None, now);

    assert_eq!(
        read[0].me.as_ref().map(prw_types::GitLogin::as_str),
        Some("new")
    );
    let notes = LoginNote::on(&conn);
    assert_eq!(notes.name("github.com"), "new".parse().ok());
    assert_eq!(notes.time("github.com"), Some(now));
}

fn read_at(now: i64, head: &str, earlier: Option<&Picture>) -> Picture {
    let mut read = picture("MERGEABLE");
    read.head = head.parse().ok();
    let mut repos = Repos::default();
    if let Some(earlier) = earlier {
        repos.before.insert(read.key.clone(), earlier.clone());
    }
    repos.found.push(read);
    repos.keep_unread(now);
    repos.found.remove(0)
}

#[test]
fn a_head_keeps_the_time_it_was_first_read_until_a_new_head() {
    let first = read_at(1_000, "aaaa001", None);
    assert_eq!(first.merge_facts.head_at, 1_000);
    let restarted = serde_json::to_string(&first).unwrap();
    let restarted: Picture = serde_json::from_str(&restarted).unwrap();
    let after_a_night = read_at(50_000, "aaaa001", Some(&restarted));
    assert_eq!(after_a_night.merge_facts.head_at, 1_000);
    let new_head = read_at(60_000, "bbbb002", Some(&after_a_night));
    assert_eq!(new_head.merge_facts.head_at, 60_000);
}

#[test]
fn a_failed_compare_stays_known_at_the_next_read() {
    let mut earlier = read_at(1_000, "aaaa001", None);
    earlier.merge_facts.not_compared = true;
    let read = read_at(2_000, "aaaa001", Some(&earlier));
    assert!(read.merge_facts.not_compared);
}
