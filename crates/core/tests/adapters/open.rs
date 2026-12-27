use std::ffi::OsStr;
use std::fs;

use prw_core::open::Target;
use prw_types::fresh_dir;
use prw_types::statedir::StateDir;
use prw_types::window::Window;

#[test]
fn folder_app_command_starts_pr_watch_app_inside_folder() {
    let dir = fresh_dir("prw-open-folder");
    let custom_state = StateDir::new(dir.join("custom-state"));

    let linux = Target(&dir).folder_app_command(Window::Shown, "", &custom_state);
    assert_eq!(linux.get_program(), dir.join("pr-watch-app").as_os_str());
    let linux_args: Vec<&OsStr> = linux.get_args().collect();
    assert_eq!(
        linux_args,
        vec![OsStr::new("--relaunched"), OsStr::new("shown")]
    );
    let linux_envs: Vec<(&OsStr, Option<&OsStr>)> = linux.get_envs().collect();
    assert!(
        linux_envs.contains(&(
            OsStr::new(StateDir::VARIABLE),
            Some(custom_state.as_os_str())
        )),
        "{linux_envs:?}"
    );

    let windows = Target(&dir).folder_app_command(Window::Hidden, ".exe", &custom_state);
    assert_eq!(
        windows.get_program(),
        dir.join("pr-watch-app.exe").as_os_str()
    );
    let win_args: Vec<&OsStr> = windows.get_args().collect();
    assert_eq!(
        win_args,
        vec![OsStr::new("--relaunched"), OsStr::new("hidden")]
    );
    let win_envs: Vec<(&OsStr, Option<&OsStr>)> = windows.get_envs().collect();
    assert!(
        win_envs.contains(&(
            OsStr::new(StateDir::VARIABLE),
            Some(custom_state.as_os_str())
        )),
        "{win_envs:?}"
    );

    let _ = fs::remove_dir_all(&dir);
}

#[cfg(not(target_os = "macos"))]
#[test]
fn app_command_starts_program_in_folder_off_macos() {
    let dir = fresh_dir("prw-open-off-mac");
    let custom_state = StateDir::new(dir.join("state"));

    let command = Target(&dir).app_command(Window::Shown, &custom_state);
    let expected = dir.join(format!("pr-watch-app{}", std::env::consts::EXE_SUFFIX));
    assert_eq!(command.get_program(), expected.as_os_str());
    let args: Vec<&OsStr> = command.get_args().collect();
    assert_eq!(args, vec![OsStr::new("--relaunched"), OsStr::new("shown")]);
    let envs: Vec<(&OsStr, Option<&OsStr>)> = command.get_envs().collect();
    assert!(
        envs.contains(&(
            OsStr::new(StateDir::VARIABLE),
            Some(custom_state.as_os_str())
        )),
        "{envs:?}"
    );

    let _ = fs::remove_dir_all(&dir);
}
