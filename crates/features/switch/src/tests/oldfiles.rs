use std::fs;
use std::time::{Duration, UNIX_EPOCH};

use prw_core::here::Here;
use prw_core::log;
use prw_core::process::Failed;
use prw_types::clock;
use prw_types::statedir::StateDir;

use super::OldFiles;
use crate::switch::VERSION;
use crate::world::World;
use crate::Error;

fn backup(world: &World, name: &str, days: u64) {
    let file = world.state_dir.join("backups").join(name);
    fs::create_dir_all(file.parent().expect("a parent")).expect("backups");
    fs::write(&file, "{}\n").expect("a backup");
    let written = clock::now().unsigned_abs() - days * 24 * 3600;
    fs::OpenOptions::new()
        .write(true)
        .open(&file)
        .expect("the backup")
        .set_modified(UNIX_EPOCH + Duration::from_secs(written))
        .expect("its time");
}

#[test]
fn a_state_folder_that_is_the_home_folder_is_refused() {
    let mut world = World::new("old-home");
    world.programs.expect_tmux().times(0);
    let home = StateDir::new(world.folder.join("home"));

    let refused = OldFiles::new(&home, &world.programs, None).run(false);

    assert!(matches!(refused, Err(Error::TooWide(_))));
}

#[test]
fn a_backup_goes_once_it_is_a_week_old_and_a_dry_run_deletes_nothing() {
    let mut world = World::new("old-backups");
    world
        .programs
        .expect_tmux()
        .returning(|_| Err(Failed::Said("no server running".into())));
    world.remember(VERSION, &Here::running_version(None));
    backup(&world, "claude-settings-6d.json", 6);
    backup(&world, "claude-settings-8d.json", 8);
    let old_files = OldFiles::new(&world.state_dir, &world.programs, None);
    let there = |name: &str| world.state_dir.join("backups").join(name).exists();

    let listed = old_files.run(true).expect("a dry run").join("\n");

    assert!(listed.contains("claude-settings-8d.json"), "{listed}");
    assert!(!listed.contains("claude-settings-6d.json"), "{listed}");
    assert!(there("claude-settings-8d.json"));

    let ((), lines) = log::captured(|| old_files.on_listen());

    assert!(!there("claude-settings-8d.json"));
    assert!(there("claude-settings-6d.json"));
    assert!(
        lines
            .iter()
            .any(|line| line.contains("claude-settings-8d.json")),
        "{lines:?}"
    );
}

#[test]
fn a_state_folder_that_holds_the_home_folder_is_refused() {
    let mut world = World::new("old-above-home");
    world.programs.expect_tmux().times(0);
    let above = StateDir::new(&world.folder);

    let refused = OldFiles::new(&above, &world.programs, None).run(false);

    assert!(matches!(refused, Err(Error::TooWide(_))));
}
