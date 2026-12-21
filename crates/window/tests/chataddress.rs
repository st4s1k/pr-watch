use eframe::egui::{Context, OutputCommand};
use prw_window::chataddress::ChatAddress;
use std::path::{Path, PathBuf};

fn sandbox(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("prw-chataddress-{name}-{}", std::process::id()));
    std::fs::remove_dir_all(&dir).ok();
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn file(dir: &Path, name: &str) -> String {
    let path = dir.join(name);
    std::fs::write(&path, "x").unwrap();
    path.to_string_lossy().into_owned()
}

fn folder(dir: &Path, name: &str) -> String {
    let path = dir.join(name);
    std::fs::create_dir_all(&path).unwrap();
    path.to_string_lossy().into_owned()
}

#[cfg(unix)]
fn mode(path: &str, bits: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(bits)).unwrap();
}

fn opens(address: &str) -> bool {
    ChatAddress(address).opens()
}

#[test]
fn a_program_a_script_or_an_unknown_file_does_not_open() {
    let dir = sandbox("programs");
    assert!(!opens(&folder(&dir, "x.app")));
    assert!(!opens(&folder(&dir, "x.framework")));
    assert!(!opens(&file(&dir, "a.command")));
    assert!(!opens(&file(&dir, "a.sh")));
    assert!(!opens(&file(&dir, "a.html")));
    assert!(!opens(&file(&dir, "a.dmg")));
    assert!(!opens(&file(&dir, "plain")));
    assert!(!opens(&dir.join("missing.md").to_string_lossy()));
}

#[cfg(unix)]
#[test]
fn a_file_with_an_execute_bit_does_not_open() {
    let dir = sandbox("execute");
    let plain = file(&dir, "plain");
    mode(&plain, 0o755);
    assert!(!opens(&plain));
    let picture = file(&dir, "a.png");
    mode(&picture, 0o755);
    assert!(!opens(&picture));
}

#[cfg(unix)]
#[test]
fn a_link_is_judged_by_its_target() {
    let dir = sandbox("link");
    let script = file(&dir, "x.command");
    let link = dir.join("link.md");
    std::os::unix::fs::symlink(&script, &link).unwrap();
    assert!(!opens(&link.to_string_lossy()));
}

#[test]
fn a_document_a_picture_or_a_plain_folder_opens() {
    let dir = sandbox("documents");
    for name in ["a.md", "a.png", "a.pdf", "a.json"] {
        let path = file(&dir, name);
        #[cfg(unix)]
        mode(&path, 0o644);
        assert!(opens(&path), "{name}");
    }
    assert!(opens(&folder(&dir, "notes")));
}

#[test]
fn a_home_path_and_a_file_address_open_when_they_name_a_document() {
    let home = sandbox("home");
    file(&home, "x.md");
    std::env::set_var("HOME", &home);
    assert!(opens("~/x.md"));
    let doc = file(&home, "a.md");
    assert!(opens(&prw_types::hostpath::HostPath::to_file_uri(
        prw_types::System::current(),
        &doc
    )));
}

fn logged(address: &str, home: &Path) -> (String, Vec<String>) {
    let log = home.join("open.log");
    std::fs::remove_file(&log).ok();
    std::env::set_var("PRW_OPEN_LOG", &log);
    let ctx = Context::default();
    ChatAddress(address).open(&ctx);
    let urls = ctx.output(|out| {
        out.commands
            .iter()
            .filter_map(|command| match command {
                OutputCommand::OpenUrl(open) => Some(open.url.clone()),
                _ => None,
            })
            .collect()
    });
    (std::fs::read_to_string(&log).unwrap_or_default(), urls)
}

fn what(line: &str) -> String {
    let value: serde_json::Value = serde_json::from_str(line.trim()).expect("one call");
    value["what"].as_str().unwrap().to_owned()
}

#[test]
fn a_click_opens_a_document_and_shows_a_program_in_finder() {
    let dir = sandbox("click");
    let (log, urls) = logged(&file(&dir, "a.md"), &dir);
    assert_eq!(what(&log), "open");
    assert_eq!(urls, Vec::<String>::new());
    let (log, urls) = logged(&folder(&dir, "x.app"), &dir);
    assert_eq!(what(&log), "reveal");
    assert_eq!(urls, Vec::<String>::new());
    let (log, _) = logged(&file(&dir, "a.command"), &dir);
    assert_eq!(what(&log), "reveal");
}

#[test]
fn a_path_with_a_line_number_opens_its_document() {
    let dir = sandbox("line");
    let plan = file(&dir, "plan.md");
    for address in [format!("{plan}:12"), format!("{plan}:12:4")] {
        let (log, _) = logged(&address, &dir);
        let value: serde_json::Value = serde_json::from_str(log.trim()).expect("one call");
        assert_eq!(
            (value["what"].as_str(), value["path"].as_str()),
            (Some("open"), Some(plan.as_str())),
            "{address}"
        );
    }
}

#[test]
fn a_file_address_with_a_space_opens_its_document() {
    let dir = sandbox("space");
    let notes = file(&dir, "Team Notes.md");
    std::env::set_var("HOME", &dir);
    let (log, _) = logged("file://~/Team%20Notes.md", &dir);
    let value: serde_json::Value = serde_json::from_str(log.trim()).expect("one call");
    assert_eq!(
        (value["what"].as_str(), value["path"].as_str()),
        (Some("open"), Some(notes.as_str()))
    );
}

#[test]
fn a_web_link_still_goes_to_the_browser() {
    let dir = sandbox("web");
    let (log, urls) = logged("https://example.com/a", &dir);
    assert_eq!(log, "");
    assert_eq!(urls, ["https://example.com/a"]);
}
