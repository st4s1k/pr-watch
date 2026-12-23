use super::*;
use std::time::{Duration, UNIX_EPOCH};

struct Folder(StateDir);

impl Folder {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("prw-claude-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).expect("a state folder");
        Self(StateDir::new(dir))
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const NOW: i64 = 1_792_490_400;

fn day(days: u32) -> i64 {
    NOW + i64::from(days) * clock::DAY
}

#[test]
fn a_backup_goes_a_week_after_the_stamp_in_its_name_whatever_time_the_file_has() {
    clock::fix(&clock::stamp(NOW));
    let folder = Folder::new("old");
    let yours = folder.0.join("settings.json");
    fs::write(&yours, "{}").expect("your settings");
    let settings = ClaudeSettings::new(&folder.0);
    let copy = || settings.backup(&yours).expect("a copy").expect("kept");
    let (first, second) = (copy(), copy());
    let untouched = UNIX_EPOCH + Duration::from_secs(1_000_000_000);
    for path in [&first, &second] {
        let file = fs::File::options().write(true).open(path);
        file.and_then(|file| file.set_modified(untouched))
            .expect("the time of settings nobody touched for years");
    }

    settings.drop_old_backups(day(0));
    settings.drop_old_backups(day(6));
    assert!(first.is_file() && second.is_file(), "six days old");

    let ((), lines) = log::captured(|| settings.drop_old_backups(day(7)));

    assert!(!first.exists() && !second.exists(), "a week old");
    let name = first.display().to_string();
    assert!(lines.iter().any(|line| line.contains(&name)), "{lines:?}");
}

#[test]
fn a_file_in_backups_with_another_name_is_left_alone() {
    let folder = Folder::new("yours");
    let backups = folder.0.join(BACKUPS);
    fs::create_dir_all(&backups).expect("the folder");
    let names = [
        "settings.json",
        "claude-settings-mine.json",
        "claude-settings-20261020T100000Z-mine.json",
        "claude-settings-20261020T100000Z.txt",
    ];
    for name in names {
        fs::write(backups.join(name), "{}").expect("a file");
    }

    ClaudeSettings::new(&folder.0).drop_old_backups(day(3_650));

    for name in names {
        assert!(backups.join(name).is_file(), "{name}");
    }
}

#[test]
fn no_backups_folder_is_no_failure_and_one_that_cannot_be_read_is_said() {
    let folder = Folder::new("unread");
    let settings = ClaudeSettings::new(&folder.0);
    let said = || log::captured(|| settings.drop_old_backups(clock::now())).1;
    assert_eq!(said(), Vec::<String>::new());

    fs::write(folder.0.join(BACKUPS), "").expect("a file in its place");

    assert!(said().iter().any(|line| line.contains("old backups")));
}

#[test]
fn settings_path_and_skills_folder_follow_claude_config_dir() {
    struct Restore(Option<std::ffi::OsString>, Option<std::ffi::OsString>);
    impl Drop for Restore {
        fn drop(&mut self) {
            match &self.0 {
                Some(v) => std::env::set_var("CLAUDE_CONFIG_DIR", v),
                None => std::env::remove_var("CLAUDE_CONFIG_DIR"),
            }
            match &self.1 {
                Some(v) => std::env::set_var("HOME", v),
                None => std::env::remove_var("HOME"),
            }
        }
    }
    let _restore = Restore(
        std::env::var_os("CLAUDE_CONFIG_DIR"),
        std::env::var_os("HOME"),
    );
    let home = std::env::temp_dir().join(format!("prw-claude-home-{}", std::process::id()));
    let custom = std::env::temp_dir().join(format!("prw-claude-custom-{}", std::process::id()));
    std::env::set_var("HOME", &home);

    std::env::set_var("CLAUDE_CONFIG_DIR", &custom);
    assert_eq!(folder(), Some(custom.clone()));
    assert_eq!(settings_path(), Some(custom.join("settings.json")));
    assert_eq!(skills_folder(), Some(custom.join("skills")));

    std::env::set_var("CLAUDE_CONFIG_DIR", "");
    assert_eq!(folder(), Some(home.join(".claude")));
    assert_eq!(settings_path(), Some(home.join(".claude/settings.json")));
    assert_eq!(skills_folder(), Some(home.join(".claude/skills")));

    std::env::remove_var("CLAUDE_CONFIG_DIR");
    assert_eq!(folder(), Some(home.join(".claude")));
    assert_eq!(settings_path(), Some(home.join(".claude/settings.json")));
    assert_eq!(skills_folder(), Some(home.join(".claude/skills")));
}
