use super::*;

#[test]
fn the_steps_of_a_place_run_in_the_order_they_registered_and_no_other_place_runs() {
    let mut registry = Registry::default();
    registry.add_step(Place::After, |round| round.now = round.now * 10 + 1);
    registry.add_step(Place::Before, |round| round.now = -1);
    registry.add_step(Place::After, |round| round.now = round.now * 10 + 2);
    let mut conn = crate::store::open(std::path::Path::new(":memory:")).unwrap();
    let mut round = Round {
        state_dir: &StateDir::new("."),
        conn: &mut conn,
        registry: &registry,
        now: 0,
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
        main_shas: Round::no_shas(),
        jira_me: None,
        found: &mut (),
    };
    round.run(Place::After);
    assert_eq!(round.now, 12);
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
        auto_work: AutoWork {
            fix: true,
            push: true,
        },
        auto_branch: AutoBranch {
            merge: false,
            rebase: false,
        },
        repos: &[repo("orders"), repo("api")],
        failed: &[("orders".into(), "timed out".into())],
        main_shas: Round::no_shas(),
        jira_me: None,
        found: &mut (),
    };
    let names: Vec<&str> = round
        .read_well()
        .iter()
        .map(|repo| repo.name.as_str())
        .collect();
    assert_eq!(names, ["api"]);
}
