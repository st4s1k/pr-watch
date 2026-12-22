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
