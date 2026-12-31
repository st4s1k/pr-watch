use crate::common::watching::{answer_open, window, Seen, Watching, CHAT_WORLD};
use crate::common::Told;
use eframe::egui::{Context, OutputCommand};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use prw_core::OpenError;
use prw_types::fresh_dir;
use prw_window::app::App;
use prw_window::chataddress::ChatAddress;
use prw_window::chatstate::ChatUse;
use prw_window::pane::Pane;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

fn sandbox(name: &str) -> PathBuf {
    fresh_dir(&format!("prw-chataddress-{name}"))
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
    if let Some(path) = ChatAddress(address).click(&ctx) {
        ChatAddress::open_file(&path).expect("the ask is logged");
    }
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
    let (log, urls) = logged("http://example.com/b", &dir);
    assert_eq!(log, "");
    assert_eq!(urls, ["http://example.com/b"]);
}

#[test]
fn an_uppercase_file_uri_resolves_as_a_local_path_and_blocks_bundles_and_scripts() {
    let dir = sandbox("upper-file");
    let app = folder(&dir, "Test.app");
    let app_uri = format!(
        "FILE://{}",
        prw_types::hostpath::HostPath::to_file_uri(prw_types::System::current(), &app)
            .strip_prefix("file://")
            .unwrap()
    );
    let script = file(&dir, "payload.command");
    let script_uri = format!(
        "File://{}",
        prw_types::hostpath::HostPath::to_file_uri(prw_types::System::current(), &script)
            .strip_prefix("file://")
            .unwrap()
    );
    let doc = file(&dir, "notes.md");
    let doc_uri = format!(
        "FILE://{}",
        prw_types::hostpath::HostPath::to_file_uri(prw_types::System::current(), &doc)
            .strip_prefix("file://")
            .unwrap()
    );

    assert_eq!(ChatAddress(&app_uri).path(), Some(PathBuf::from(&app)));
    assert!(!opens(&app_uri));
    let (log, urls) = logged(&app_uri, &dir);
    assert_eq!(what(&log), "reveal");
    assert_eq!(urls, Vec::<String>::new());

    assert_eq!(
        ChatAddress(&script_uri).path(),
        Some(PathBuf::from(&script))
    );
    assert!(!opens(&script_uri));
    let (log, urls) = logged(&script_uri, &dir);
    assert_eq!(what(&log), "reveal");
    assert_eq!(urls, Vec::<String>::new());

    let (log, urls) = logged(&doc_uri, &dir);
    assert_eq!(what(&log), "open");
    assert_eq!(urls, Vec::<String>::new());
}

#[test]
fn non_http_schemes_are_rejected_before_open_url() {
    let dir = sandbox("reject-schemes");
    for address in [
        "file:/Applications/Test.app",
        "file://relative/path",
        "FILE://relative/path",
        "smb://host/share",
        "applescript://com.apple.scripteditor",
        "javascript:alert(1)",
        "data:text/html,hello",
    ] {
        let (log, urls) = logged(address, &dir);
        assert_eq!(log, "", "{address}");
        assert_eq!(urls, Vec::<String>::new(), "{address}");
    }
}

#[test]
fn windows_network_share_paths_and_remote_file_uris_are_rejected() {
    let home = sandbox("win-shares");
    std::env::set_var("HOME", &home);
    std::env::set_var("USERPROFILE", &home);

    for blocked in [
        "file://attacker.example/share/note.md",
        "FILE://relative/path",
        "file:////attacker.example/share/note.md",
        "file://localhost//attacker.example/share/note.md",
        "file:///%2Fattacker.example/share/note.md",
        "file:///%5C%5Cattacker.example/share/note.md",
        r"\\attacker.example\share\note.md",
        "//attacker.example/share/note.md",
        r"\\?\UNC\attacker.example\share\note.md",
        r"\\.\pipe\test",
    ] {
        assert_eq!(
            ChatAddress::path_for(prw_types::System::Windows, blocked),
            None,
            "{blocked}"
        );
    }

    assert_eq!(
        ChatAddress::path_for(prw_types::System::Windows, "file:///C:/work/plan.md"),
        Some(PathBuf::from(r"C:\work\plan.md"))
    );
    assert_eq!(
        ChatAddress::path_for(prw_types::System::Windows, r"file://C:\work\plan.md"),
        Some(PathBuf::from(r"C:\work\plan.md"))
    );
    assert_eq!(
        ChatAddress::path_for(prw_types::System::Windows, "file://C:/work/plan.md"),
        Some(PathBuf::from(r"C:\work\plan.md"))
    );
    assert_eq!(
        ChatAddress::path_for(prw_types::System::Windows, "FILE:///C:/work/plan.md"),
        Some(PathBuf::from(r"C:\work\plan.md"))
    );
    assert_eq!(
        ChatAddress::path_for(
            prw_types::System::Windows,
            "file://localhost/C:/work/plan.md"
        ),
        Some(PathBuf::from(r"C:\work\plan.md"))
    );
    assert_eq!(
        ChatAddress::path_for(prw_types::System::Windows, "~/notes.md"),
        Some(home.join("notes.md"))
    );
    assert_eq!(
        ChatAddress::path_for(prw_types::System::Mac, "file://localhost/Users/me/plan.md"),
        Some(PathBuf::from("/Users/me/plan.md"))
    );
}

#[test]
fn open_file_rejects_network_share_paths_before_running_opener() {
    let dir = sandbox("open-file-shares");
    let log = dir.join("open.log");
    std::fs::remove_file(&log).ok();
    std::env::set_var("PRW_OPEN_LOG", &log);

    for blocked in [
        r"\\attacker.example\share\note.md",
        "//attacker.example/share/note.md",
        r"\\?\UNC\attacker.example\share\note.md",
        r"\\.\pipe\test",
    ] {
        let path = Path::new(blocked);
        assert!(
            matches!(
                ChatAddress::open_file(path),
                Err(OpenError::OpenerFailed(_))
            ),
            "{blocked}"
        );
    }
    assert_eq!(std::fs::read_to_string(&log).unwrap_or_default(), "");
}

fn said_by_the_session(text: &str, activity: Option<Value>) -> Told {
    let mut body: Value = serde_json::from_str(CHAT_WORLD).unwrap();
    let mut fields = json!({});
    if let Some(activity) = activity {
        fields["activity"] = activity;
    }
    body["messages"] = json!([
        {"n": 1, "at": "2026-12-15T12:03:00Z", "who": "you", "kind": "say", "text": "Where is the plan?"},
        {"n": 2, "at": "2026-12-15T12:04:00Z", "who": "session", "kind": "say", "text": text, "fields": fields}
    ]);
    Told { ok: true, body }
}

fn chat_saying(
    name: &str,
    text: &str,
    activity: Option<Value>,
) -> (Harness<'static, App>, Arc<Mutex<Seen>>) {
    let (prw, seen) = Watching::new();
    let prw = prw.tool_read_answers("/api/chat", vec![said_by_the_session(text, activity)]);
    let mut harness = window(name, prw);
    harness.state_mut().close_pane(Pane::List);
    harness.state_mut().close_pane(Pane::Detail);
    harness.state_mut().open_chat(ChatUse::clean());
    harness.run_steps(10);
    (harness, seen)
}

fn plan_in(name: &str) -> (PathBuf, PathBuf) {
    let dir = sandbox(name);
    let plan = dir.join("plan.md");
    std::fs::write(&plan, "x").unwrap();
    let log = dir.join("open.log");
    std::env::set_var("PRW_OPEN_LOG", &log);
    (plan, log)
}

fn linked(plan: &Path) -> String {
    format!("[the plan](file://{})", plan.to_string_lossy())
}

fn opened(seen: &Arc<Mutex<Seen>>) -> Vec<PathBuf> {
    seen.lock().unwrap().opened.clone()
}

#[test]
fn a_click_on_a_file_link_hands_the_open_to_prw_and_the_window_runs_no_opener() {
    let (plan, log) = plan_in("handed");
    let (mut harness, seen) = chat_saying("chat-file-handed.json", &linked(&plan), None);
    harness.get_by_label("the plan").click();
    harness.run_steps(4);
    assert_eq!(opened(&seen), [plan]);
    assert_eq!(std::fs::read_to_string(&log).unwrap_or_default(), "");
    harness.get_by_label("Where is the plan?");
}

#[test]
fn a_file_that_could_not_be_opened_says_why_in_the_chat() {
    let (plan, _) = plan_in("refused");
    let (mut harness, seen) = chat_saying("chat-file-refused.json", &linked(&plan), None);
    harness.get_by_label("the plan").click();
    harness.run_steps(4);
    let why = OpenError::OpenerFailed(plan.clone()).to_string();
    answer_open(&seen, Err(why.clone()));
    harness.run_steps(4);
    assert_eq!(harness.state().state.chats.current().unwrap().note, why);
    harness.get_by_label(&why);
    harness.get_by_label("the plan").click();
    harness.run_steps(4);
    answer_open(&seen, Ok("opened".into()));
    harness.run_steps(4);
    assert_eq!(harness.state().state.chats.current().unwrap().note, "");
    assert!(harness.query_by_label(&why).is_none());
}

#[test]
fn a_second_click_before_the_first_answer_starts_its_own_open() {
    let (plan, _) = plan_in("twice");
    let (mut harness, seen) = chat_saying("chat-file-twice.json", &linked(&plan), None);
    harness.get_by_label("the plan").click();
    harness.run_steps(4);
    harness.get_by_label("the plan").click();
    harness.run_steps(4);
    assert_eq!(opened(&seen), [plan.clone(), plan]);
}

#[test]
fn a_click_on_a_file_in_the_trace_hands_the_open_to_prw() {
    let (_, log) = plan_in("trace");
    let file = testkit::Place::whole("/work/window.rs");
    let activity = json!({
        "durationSecs": 16,
        "thinking": "Read the window.",
        "commands": [],
        "files": [{"path": file, "name": "window.rs", "edited": false}]
    });
    let (mut harness, seen) = chat_saying("chat-file-trace.json", "Done.", Some(activity));
    harness.get_by_label("Thought 16s \u{b7} 1 file").click();
    harness.run_steps(4);
    harness.get_by_label("window.rs").click();
    harness.run_steps(4);
    assert_eq!(opened(&seen), [file]);
    assert_eq!(std::fs::read_to_string(&log).unwrap_or_default(), "");
}
