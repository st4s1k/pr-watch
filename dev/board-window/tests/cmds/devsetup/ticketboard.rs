use prw_dev::cmds::devsetup::ticketboard::TicketBoard;
use prw_dev::cmds::devsetup::Setup;
use serde_json::{json, Value};
use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::path::PathBuf;

fn world(tag: &str) -> (Setup, PathBuf) {
    let base = std::env::temp_dir().join(format!(
        "prw-ticketboard-setup-{tag}-{}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&base);
    let (repo, home) = (base.join("clone"), base.join("home"));
    fs::create_dir_all(repo.join("dev/ticketboard/ticketboard")).unwrap();
    fs::create_dir_all(home.join(".claude/plugins")).unwrap();
    (
        Setup {
            t: repo.join("dev"),
            work: repo.join("work"),
            repo,
            ran_before: false,
            missing: Vec::new(),
        },
        home,
    )
}

fn before_the_move(s: &Setup, home: &Path) {
    let old = s.repo.join("plugins/ticketboard");
    fs::create_dir_all(home.join(".claude/skills")).unwrap();
    symlink(
        old.join("ticketboard"),
        home.join(".claude/skills/ticketboard"),
    )
    .unwrap();
    let settings = json!({"theme": "dark", "extraKnownMarketplaces": {"ticket-tools": {"source": {"source": "directory", "path": old}}, "mine": {"x": 1}}});
    fs::write(home.join(".claude/settings.json"), settings.to_string()).unwrap();
    let known = json!({"mine": {"y": 2}, "ticket-tools": {"source": {"source": "directory", "path": old}, "installLocation": old, "lastUpdated": "2026-10-06T23:10:43.641Z"}});
    fs::write(
        home.join(".claude/plugins/known_marketplaces.json"),
        known.to_string(),
    )
    .unwrap();
}

fn read(home: &Path, file: &str) -> Value {
    serde_json::from_str(&fs::read_to_string(home.join(file)).unwrap()).unwrap()
}

#[test]
fn the_skill_link_and_the_marketplace_point_at_dev_ticketboard() {
    let (mut s, home) = world("point");
    before_the_move(&s, &home);
    TicketBoard::ensure_at(&mut s, &home);
    let plugin = s.repo.join("dev/ticketboard");
    assert_eq!(
        fs::read_link(home.join(".claude/skills/ticketboard")).unwrap(),
        plugin.join("ticketboard")
    );
    let settings = read(&home, ".claude/settings.json");
    assert_eq!(
        settings["extraKnownMarketplaces"]["ticket-tools"]["source"]["path"],
        json!(plugin)
    );
    assert_eq!(settings["theme"], "dark");
    assert_eq!(settings["extraKnownMarketplaces"]["mine"], json!({"x": 1}));
    let known = read(&home, ".claude/plugins/known_marketplaces.json");
    assert_eq!(known["ticket-tools"]["source"]["path"], json!(plugin));
    assert_eq!(known["ticket-tools"]["installLocation"], json!(plugin));
    assert_eq!(
        known["ticket-tools"]["lastUpdated"],
        "2026-10-06T23:10:43.641Z"
    );
    assert_eq!(known["mine"], json!({"y": 2}));
    assert_eq!(s.missing, Vec::<String>::new(), "nothing is still needed");
    let _ = fs::remove_dir_all(home.parent().unwrap());
}

#[test]
fn a_second_run_changes_nothing() {
    let (mut s, home) = world("twice");
    before_the_move(&s, &home);
    TicketBoard::ensure_at(&mut s, &home);
    let (settings, known) = (
        ".claude/settings.json",
        ".claude/plugins/known_marketplaces.json",
    );
    let texts = (
        fs::read_to_string(home.join(settings)).unwrap(),
        fs::read_to_string(home.join(known)).unwrap(),
    );
    let link = home.join(".claude/skills/ticketboard");
    let made = fs::symlink_metadata(&link).unwrap().modified().unwrap();
    TicketBoard::ensure_at(&mut s, &home);
    assert_eq!(
        (
            fs::read_to_string(home.join(settings)).unwrap(),
            fs::read_to_string(home.join(known)).unwrap()
        ),
        texts
    );
    assert_eq!(
        fs::symlink_metadata(&link).unwrap().modified().unwrap(),
        made
    );
    let _ = fs::remove_dir_all(home.parent().unwrap());
}

#[test]
fn no_ticket_tools_in_known_marketplaces_adds_none() {
    let (mut s, home) = world("none");
    let known = home.join(".claude/plugins/known_marketplaces.json");
    fs::write(&known, "{\"mine\": {\"y\": 2}}").unwrap();
    TicketBoard::ensure_at(&mut s, &home);
    assert_eq!(
        fs::read_to_string(&known).unwrap(),
        "{\"mine\": {\"y\": 2}}"
    );
    assert_eq!(
        read(&home, ".claude/settings.json")["extraKnownMarketplaces"]["ticket-tools"]["source"]
            ["path"],
        json!(s.repo.join("dev/ticketboard"))
    );
    let _ = fs::remove_dir_all(home.parent().unwrap());
}

#[test]
fn a_real_folder_in_claude_skills_is_left_alone() {
    let (mut s, home) = world("folder");
    let mine = home.join(".claude/skills/ticketboard");
    fs::create_dir_all(&mine).unwrap();
    fs::write(mine.join("SKILL.md"), "mine").unwrap();
    TicketBoard::ensure_at(&mut s, &home);
    assert!(!mine.is_symlink());
    assert_eq!(fs::read_to_string(mine.join("SKILL.md")).unwrap(), "mine");
    let _ = fs::remove_dir_all(home.parent().unwrap());
}

fn build_the_program(s: &Setup) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let program = s
        .repo
        .join("dev/ticketboard/crates/ticketboard/target/release/ticketboard");
    fs::create_dir_all(program.parent().unwrap()).unwrap();
    fs::write(&program, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&program, fs::Permissions::from_mode(0o755)).unwrap();
    program
}

#[test]
fn the_program_is_linked_in_local_bin() {
    let (mut s, home) = world("bin");
    let link = home.join(".local/bin/ticketboard");
    TicketBoard::ensure_at(&mut s, &home);
    assert!(
        link.symlink_metadata().is_err(),
        "no link to a program that is not built"
    );
    let program = build_the_program(&s);
    TicketBoard::ensure_at(&mut s, &home);
    assert_eq!(fs::read_link(&link).unwrap(), program);
    let made = fs::symlink_metadata(&link).unwrap().modified().unwrap();
    TicketBoard::ensure_at(&mut s, &home);
    assert_eq!(fs::read_link(&link).unwrap(), program);
    assert_eq!(
        fs::symlink_metadata(&link).unwrap().modified().unwrap(),
        made,
        "run twice, the same"
    );
    fs::remove_file(&link).unwrap();
    symlink("/elsewhere/ticketboard", &link).unwrap();
    TicketBoard::ensure_at(&mut s, &home);
    assert_eq!(
        fs::read_link(&link).unwrap(),
        program,
        "a link elsewhere is replaced"
    );
    let _ = fs::remove_dir_all(home.parent().unwrap());
}

#[test]
fn a_real_file_in_local_bin_is_left_alone() {
    let (mut s, home) = world("binfile");
    build_the_program(&s);
    let mine = home.join(".local/bin/ticketboard");
    fs::create_dir_all(mine.parent().unwrap()).unwrap();
    fs::write(&mine, "mine").unwrap();
    TicketBoard::ensure_at(&mut s, &home);
    assert!(!mine.is_symlink());
    assert_eq!(fs::read_to_string(&mine).unwrap(), "mine");
    let _ = fs::remove_dir_all(home.parent().unwrap());
}

const OWN: &str = ".config/ticketboard/config.json";

fn prw_config(home: &Path, text: &str) {
    fs::create_dir_all(home.join(".pr-watch")).unwrap();
    fs::write(home.join(".pr-watch/config.json"), text).unwrap();
}

#[test]
fn the_tickets_dir_moves_to_the_boards_own_config() {
    let (mut s, home) = world("config");
    prw_config(
        &home,
        r#"{"tickets_dir": "~/Workspace/tickets", "jira_site": "https://jira.example"}"#,
    );
    TicketBoard::ensure_at(&mut s, &home);
    assert_eq!(
        read(&home, OWN),
        json!({"tickets_dir": "~/Workspace/tickets"}),
        "that one key, no other of PR Watch's"
    );
    let text = fs::read_to_string(home.join(OWN)).unwrap();
    TicketBoard::ensure_at(&mut s, &home);
    assert_eq!(
        fs::read_to_string(home.join(OWN)).unwrap(),
        text,
        "run twice, the same"
    );
    let _ = fs::remove_dir_all(home.parent().unwrap());
}

#[test]
fn a_tickets_dir_the_board_has_is_kept_and_its_other_keys_stay() {
    let (mut s, home) = world("own");
    prw_config(&home, r#"{"tickets_dir": "~/Workspace/tickets"}"#);
    fs::create_dir_all(home.join(".config/ticketboard")).unwrap();
    fs::write(home.join(OWN), r#"{"jira_site": "https://jira.example"}"#).unwrap();
    TicketBoard::ensure_at(&mut s, &home);
    assert_eq!(
        read(&home, OWN),
        json!({"jira_site": "https://jira.example", "tickets_dir": "~/Workspace/tickets"})
    );
    fs::write(home.join(OWN), r#"{"tickets_dir": "/mine"}"#).unwrap();
    TicketBoard::ensure_at(&mut s, &home);
    assert_eq!(
        read(&home, OWN),
        json!({"tickets_dir": "/mine"}),
        "a choice of the board is not overwritten"
    );
    let _ = fs::remove_dir_all(home.parent().unwrap());
}

#[test]
fn no_tickets_dir_in_prw_makes_no_config() {
    let (mut s, home) = world("noold");
    TicketBoard::ensure_at(&mut s, &home);
    assert!(!home.join(OWN).exists(), "no PR Watch config at all");
    prw_config(&home, r#"{"jira_site": "https://jira.example"}"#);
    TicketBoard::ensure_at(&mut s, &home);
    assert!(
        !home.join(OWN).exists(),
        "a PR Watch config with no tickets_dir"
    );
    let _ = fs::remove_dir_all(home.parent().unwrap());
}

const SETTINGS: &str = ".claude/settings.json";
const KNOWN: &str = ".claude/plugins/known_marketplaces.json";
const NOT_UTF8: &[u8] = b"{\"theme\": \"\xff\"}";

fn still_needed(s: &Setup, start: &str) {
    assert_eq!(s.missing.len(), 1, "{:?}", s.missing);
    let why = s.missing[0].strip_prefix(start);
    assert!(why.is_some_and(|why| !why.is_empty()), "{:?}", s.missing);
}

fn left_as_it_is(tag: &str, file: &str, held: &[u8]) {
    let (mut s, home) = world(tag);
    before_the_move(&s, &home);
    prw_config(&home, r#"{"tickets_dir": "~/Workspace/tickets"}"#);
    let file = home.join(file);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(&file, held).unwrap();
    TicketBoard::ensure_at(&mut s, &home);
    assert_eq!(
        String::from_utf8_lossy(&fs::read(&file).unwrap()),
        String::from_utf8_lossy(held)
    );
    still_needed(&s, &format!("not written to {}: ", file.display()));
    let _ = fs::remove_dir_all(home.parent().unwrap());
}

#[test]
fn claude_settings_that_cannot_be_read_are_never_replaced() {
    left_as_it_is("settings-bytes", SETTINGS, NOT_UTF8);
}

#[test]
fn a_board_config_that_cannot_be_read_is_never_replaced() {
    left_as_it_is("own-bytes", OWN, NOT_UTF8);
}

#[test]
fn known_marketplaces_that_cannot_be_read_are_still_needed() {
    left_as_it_is("known-bytes", KNOWN, NOT_UTF8);
}

#[test]
fn a_file_that_does_not_parse_is_still_needed() {
    left_as_it_is("settings-cut", SETTINGS, b"{\"theme\": ");
    left_as_it_is("settings-list", SETTINGS, b"[1]");
    left_as_it_is("known-empty", KNOWN, b"");
}

#[test]
fn an_empty_settings_file_is_filled() {
    let (mut s, home) = world("empty");
    fs::write(home.join(SETTINGS), "\n").unwrap();
    TicketBoard::ensure_at(&mut s, &home);
    assert_eq!(
        read(&home, SETTINGS)["extraKnownMarketplaces"]["ticket-tools"]["source"]["path"],
        json!(s.repo.join("dev/ticketboard"))
    );
    assert_eq!(s.missing, Vec::<String>::new());
    let _ = fs::remove_dir_all(home.parent().unwrap());
}

#[test]
fn a_config_that_could_not_be_written_is_still_needed_with_the_reason() {
    let (mut s, home) = world("refused");
    prw_config(&home, r#"{"tickets_dir": "~/Workspace/tickets"}"#);
    fs::write(home.join(".config"), "a file, not a folder").unwrap();
    TicketBoard::ensure_at(&mut s, &home);
    still_needed(
        &s,
        &format!("not written to {}: ", home.join(OWN).display()),
    );
    let _ = fs::remove_dir_all(home.parent().unwrap());
}

#[test]
fn a_prw_config_that_cannot_be_read_moves_nothing_and_is_still_needed() {
    for (tag, held) in [
        ("prw-cut", &b"{\"tickets_dir\": "[..]),
        ("prw-bytes", NOT_UTF8),
    ] {
        let (mut s, home) = world(tag);
        prw_config(&home, "");
        let old = home.join(".pr-watch/config.json");
        fs::write(&old, held).unwrap();
        TicketBoard::ensure_at(&mut s, &home);
        assert!(!home.join(OWN).exists(), "{tag}: no config is made");
        still_needed(
            &s,
            &format!("tickets_dir not moved: {} cannot be read (", old.display()),
        );
        let _ = fs::remove_dir_all(home.parent().unwrap());
    }
}
