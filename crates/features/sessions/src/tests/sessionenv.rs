use super::*;

fn entries(stand_in: Option<PathBuf>) -> Vec<PathBuf> {
    let path = SessionEnv::path(Path::new("/orders/bin/prw"), stand_in);
    std::env::split_paths(&path).collect()
}

#[test]
fn a_docker_stand_in_folder_goes_first_on_the_sessions_path() {
    let folder = PathBuf::from("/orders/state/docker-bin");
    let without = entries(None);

    let with = entries(Some(folder.clone()));

    assert_eq!(with[0], folder);
    assert_eq!(with[1..], without);
}

#[test]
fn without_a_docker_stand_in_the_path_is_the_apps_folders_then_yours() {
    let bin = prw_core::session::start::bin_dir().unwrap();
    let yours = std::env::var_os("PATH").unwrap();
    let mut expected = vec![bin, PathBuf::from("/orders/bin")];
    expected.extend(std::env::split_paths(&yours));

    assert_eq!(entries(None), expected);
}

#[test]
fn a_session_gets_the_full_path_of_a_state_folder_given_by_a_relative_one() {
    let state_dir = StateDir::find(Some("state")).unwrap();
    let job = Job {
        kind: Kind::Review,
        repo: "acme-orders",
        pr: "171",
        ..Job::default()
    };

    let vars = SessionEnv::of(&state_dir).vars(
        Path::new("/orders/bin/prw"),
        &job,
        job.kind,
        Cli::Agy,
        &job.name().parse().unwrap(),
    );

    let named: Vec<_> = vars
        .into_iter()
        .filter(|(key, _)| key == "PRW_STATE_DIR")
        .map(|(_, folder)| PathBuf::from(folder))
        .collect();
    assert_eq!(named, [std::env::current_dir().unwrap().join("state")]);
}

#[test]
fn only_an_agy_review_session_gets_prw_sandbox() {
    let state_dir = StateDir::new("/no/such/state");
    let has_sandbox = |kind: Kind, cli: Cli| {
        let job = Job {
            kind,
            repo: "acme-orders",
            pr: "171",
            ..Job::default()
        };
        SessionEnv::of(&state_dir)
            .vars(
                Path::new("/orders/bin/prw"),
                &job,
                kind,
                cli,
                &job.name().parse().unwrap(),
            )
            .contains(&("PRW_SANDBOX".to_string(), "1".to_string()))
    };

    assert!(has_sandbox(Kind::Review, Cli::Agy));
    assert!(!has_sandbox(Kind::Review, Cli::Claude));
    for kind in [Kind::Build, Kind::Fix, Kind::Chat] {
        assert!(!has_sandbox(kind, Cli::Agy), "{kind:?}");
    }
}

#[test]
fn every_session_exports_ticket_settle_disable_alongside_pr_watch_background() {
    let state_dir = StateDir::new("/no/such/state");
    for kind in [Kind::Review, Kind::Build, Kind::Fix, Kind::Chat] {
        for cli in [Cli::Claude, Cli::Agy] {
            let job = Job {
                kind,
                repo: "acme-orders",
                pr: "171",
                ..Job::default()
            };
            let id = job.name().parse().unwrap();
            let vars =
                SessionEnv::of(&state_dir).vars(Path::new("/orders/bin/prw"), &job, kind, cli, &id);
            assert!(
                vars.contains(&("PR_WATCH_BACKGROUND".to_string(), id.to_string())),
                "{kind:?} {cli:?}"
            );
            assert!(
                vars.contains(&("TICKET_SETTLE_DISABLE".to_string(), "1".to_string())),
                "{kind:?} {cli:?}"
            );
        }
    }
}
