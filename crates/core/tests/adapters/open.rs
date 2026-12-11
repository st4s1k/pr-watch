#[cfg(target_os = "macos")]
#[test]
fn app_command_passes_new_instance_flag_on_macos() {
    use std::ffi::OsStr;
    use std::path::Path;

    use prw_core::open::Target;
    use prw_types::window::Window;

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
