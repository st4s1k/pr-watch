use crate::pushworld::{picture, World, KEY, NOW};
use prw_pr::picture::Picture;
use prw_pr::pr::Pr;

use super::*;

fn fixing(name: &str, commits: u32) -> World {
    let mut world = World::new(name);
    world.pr(
        KEY,
        Pr::Fixing,
        Picture {
            commits,
            ..picture("read")
        },
    );
    world
}

#[test]
fn a_message_on_a_pr_of_one_commit_is_kept_and_forgotten() {
    let mut world = fixing("reword-one", 1);
    Reword(KEY)
        .keep(&mut world.ctx(NOW), "True subject")
        .unwrap();
    assert_eq!(
        Reword(KEY).kept(&world.ctx(NOW)).unwrap().as_deref(),
        Some("True subject")
    );
    Reword(KEY).forget(&world.ctx(NOW)).unwrap();
    assert_eq!(Reword(KEY).kept(&world.ctx(NOW)).unwrap(), None);
}

#[test]
fn a_message_on_a_pr_of_two_commits_is_refused_and_not_kept() {
    let mut world = fixing("reword-two", 2);
    let why = Reword(KEY)
        .keep(&mut world.ctx(NOW), "True subject")
        .unwrap_err();
    assert!(
        why.line.contains("fold the commits into one first"),
        "{}",
        why.line
    );
    assert_eq!(Reword(KEY).kept(&world.ctx(NOW)).unwrap(), None);
}

#[test]
fn a_message_file_is_read_trimmed_and_an_empty_one_is_refused() {
    let world = World::new("reword-file");
    let file = world.folder.join("message.txt");
    std::fs::write(&file, "Subject\n\nBody\n\n").unwrap();
    assert_eq!(
        Reword::read(file.to_str().unwrap()).unwrap(),
        "Subject\n\nBody"
    );
    std::fs::write(&file, "  \n").unwrap();
    let why = Reword::read(file.to_str().unwrap()).unwrap_err();
    assert!(why.line.contains("is empty"), "{}", why.line);
}
