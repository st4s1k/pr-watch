use std::ffi::OsStr;
use std::fs;

use prw_core::open::Target;
use prw_types::window::Window;

#[cfg(target_os = "macos")]
#[test]
fn app_command_passes_new_instance_flag_on_macos() {
    use std::path::Path;

    let bundle = Path::new("/Applications/PR Watch.app");
    let command = Target(bundle).app_command(Window::Shown);

    assert_eq!(command.get_program(), OsStr::new("open"));
    let args: Vec<&OsStr> = command.get_args().collect();
    assert_eq!(
        args,
        vec![
            OsStr::new("-n"),
            OsStr::new("-g"),
            OsStr::new("/Applications/PR Watch.app"),
            OsStr::new("--args"),
            OsStr::new("--relaunched"),
            OsStr::new("shown"),
        ]
    );
}

#[test]
fn folder_app_command_starts_pr_watch_app_inside_folder() {
    let dir = std::env::temp_dir().join(format!("prw-open-folder-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp folder");

    let linux = Target(&dir).folder_app_command(Window::Shown, "");
    assert_eq!(linux.get_program(), dir.join("pr-watch-app").as_os_str());
    let linux_args: Vec<&OsStr> = linux.get_args().collect();
    assert_eq!(
        linux_args,
        vec![OsStr::new("--relaunched"), OsStr::new("shown")]
    );

    let windows = Target(&dir).folder_app_command(Window::Hidden, ".exe");
    assert_eq!(
        windows.get_program(),
        dir.join("pr-watch-app.exe").as_os_str()
    );
    let win_args: Vec<&OsStr> = windows.get_args().collect();
    assert_eq!(
        win_args,
        vec![OsStr::new("--relaunched"), OsStr::new("hidden")]
    );

    let _ = fs::remove_dir_all(&dir);
}

#[cfg(not(target_os = "macos"))]
#[test]
fn app_command_starts_program_in_folder_off_macos() {
    let dir = std::env::temp_dir().join(format!("prw-open-off-mac-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("temp folder");

    let command = Target(&dir).app_command(Window::Shown);
    let expected = dir.join(format!("pr-watch-app{}", std::env::consts::EXE_SUFFIX));
    assert_eq!(command.get_program(), expected.as_os_str());
    let args: Vec<&OsStr> = command.get_args().collect();
    assert_eq!(args, vec![OsStr::new("--relaunched"), OsStr::new("shown")]);

    let _ = fs::remove_dir_all(&dir);
}
