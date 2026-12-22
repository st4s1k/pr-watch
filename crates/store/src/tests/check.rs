use super::*;

fn bare<'a>(conn: &'a mut Db, registry: &'a Registry, found: &'a mut dyn Any) -> Round<'a> {
    static STATE_DIR: OnceLock<StateDir> = OnceLock::new();
    let state_dir = STATE_DIR.get_or_init(|| StateDir::new("."));
    Round {
        state_dir,
        conn,
        registry,
        now: 0,
        settings: Settings::of(state_dir),
        auto_work: AutoWork {
            fix: true,
            push: true,
        },
        auto_branch: AutoBranch {
            merge: false,
            rebase: false,
        },
        repos: &[],
        failed: &[],
        cut_prs: &[],
        left_behind: Vec::new(),
        main_shas: Round::no_shas(),
        jira_me: None,
        jira_updated: None,
        pictures: &(),
        found,
    }
}

#[test]
fn the_steps_of_a_place_run_in_the_order_they_registered_and_no_other_place_runs() {
    let mut registry = Registry::default();
    registry.add_step(Place::After, |round| round.now = round.now * 10 + 1);
    registry.add_step(Place::Before, |round| round.now = -1);
    registry.add_step(Place::After, |round| round.now = round.now * 10 + 2);
    let mut conn = crate::store::open(std::path::Path::new(":memory:")).unwrap();
    let mut found = ();
    let mut round = bare(&mut conn, &registry, &mut found);
    round.run(Place::After);
    assert_eq!(round.now, 12);
}

#[test]
fn a_check_that_was_ended_starts_no_more_steps() {
    let mut registry = Registry::default();
    registry.add_step(Place::After, |round| {
        round.now = 1;
        process::halt(true);
    });
    registry.add_step(Place::After, |round| round.now = 2);
    let mut conn = crate::store::open(std::path::Path::new(":memory:")).unwrap();
    let mut found = ();
    let mut round = bare(&mut conn, &registry, &mut found);

    round.run(Place::After);
    process::halt(false);

    assert_eq!(round.now, 1);
}

#[test]
fn a_repo_this_check_could_not_read_is_not_read_well() {
    let repo = |name: &str| Repo {
        repo: format!("acme/{name}").parse().unwrap(),
        name: name.parse().unwrap(),
        host: "github.com".into(),
        me: "me".parse().ok(),
        folder: String::new(),
    };
    let mut conn = crate::store::open(std::path::Path::new(":memory:")).unwrap();
    let round = Round {
        state_dir: &StateDir::new("."),
        conn: &mut conn,
        registry: &Registry::default(),
        now: 0,
        settings: prw_core::config::Settings::of(&StateDir::new(".")),
        auto_work: AutoWork {
            fix: true,
            push: true,
        },
        auto_branch: AutoBranch {
            merge: false,
            rebase: false,
        },
        repos: &[repo("orders"), repo("api")],
        failed: &[FailedRepo {
            repo: "orders".into(),
            why: "timed out".into(),
            network: true,
        }],
        cut_prs: &[],
        left_behind: Vec::new(),
        main_shas: Round::no_shas(),
        jira_me: None,
        jira_updated: None,
        pictures: &(),
        found: &mut (),
    };
    let names: Vec<&str> = round
        .read_well()
        .iter()
        .map(|repo| repo.name.as_str())
        .collect();
    assert_eq!(names, ["api"]);
}

#[test]
fn round_offline_reads_the_network_flag_not_the_words() {
    let mut conn = crate::store::open(std::path::Path::new(":memory:")).unwrap();
    let registry = Registry::default();
    let mut check = |failed: &[FailedRepo]| {
        let round = Round {
            state_dir: &StateDir::new("."),
            conn: &mut conn,
            registry: &registry,
            now: 0,
            settings: prw_core::config::Settings::of(&StateDir::new(".")),
            auto_work: AutoWork::default(),
            auto_branch: AutoBranch::default(),
            repos: &[],
            failed,
            cut_prs: &[],
            left_behind: Vec::new(),
            main_shas: Round::no_shas(),
            jira_me: None,
            jira_updated: None,
            pictures: &(),
            found: &mut (),
        };
        round.offline()
    };
    let cases = [
        ("timeout", "GitHub did not answer in time", true, true),
        ("refused", "connection refused", true, true),
        ("reset", "connection reset", true, true),
        ("dns", "no such host", true, true),
        ("tls", "tls handshake failure", true, true),
        ("proxy", "could not resolve proxy", true, true),
        ("http401", "HTTP 401", false, false),
        ("http403", "HTTP 403", false, false),
        ("http404", "HTTP 404", false, false),
        ("http429", "HTTP 429", false, false),
        ("http502", "HTTP 502", false, false),
        ("rate_limit", "API rate limit exceeded", false, false),
        ("own_limit", "reading orders took over 4 min", false, false),
        (
            "stopped",
            &format!("GitHub {}", prw_core::process::STOPPED),
            false,
            false,
        ),
        ("http404_timed_out", "timed out (HTTP 404)", false, false),
    ];
    for (name, why, network, expected) in cases {
        let one = [FailedRepo {
            repo: "orders".into(),
            why: why.into(),
            network,
        }];
        assert_eq!(check(&one), expected, "{name}");
    }
}

#[test]
fn an_old_read_failing_row_without_a_kind_reads_as_before() {
    use crate::keep::{Keep, ReadFailing, READ_FAILING};
    let conn = crate::store::open(std::path::Path::new(":memory:")).unwrap();
    let keep = Keep::on(&conn);
    keep.note_put(
        READ_FAILING,
        "net-old",
        "100|200|dial tcp: connection refused",
    )
    .unwrap();
    keep.note_put(READ_FAILING, "err-old", "100|200|HTTP 404: Not Found")
        .unwrap();
    keep.note_put(
        READ_FAILING,
        "stopped-old",
        &format!("100|200|gh {}", prw_core::process::STOPPED),
    )
    .unwrap();
    assert_eq!(
        keep.read_failing("net-old").unwrap(),
        Some(ReadFailing {
            since: 100,
            logged: 200,
            network: true,
            why: "dial tcp: connection refused".into(),
        })
    );
    assert_eq!(
        keep.read_failing("err-old").unwrap(),
        Some(ReadFailing {
            since: 100,
            logged: 200,
            network: false,
            why: "HTTP 404: Not Found".into(),
        })
    );
    assert_eq!(
        keep.read_failing("stopped-old").unwrap(),
        Some(ReadFailing {
            since: 100,
            logged: 200,
            network: false,
            why: format!("gh {}", prw_core::process::STOPPED),
        })
    );
}
