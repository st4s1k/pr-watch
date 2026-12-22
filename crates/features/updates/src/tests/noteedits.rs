use std::fs;

use prw_core::git::Files;

use super::NoteEdits;
use crate::world::World;

#[test]
fn an_edited_note_the_release_replaced_is_kept_restored_and_told_once() {
    let mut world = World::new("edits");
    let here = world.checkout();
    let note = "dev/memory/note.md";
    fs::create_dir_all(here.dir.join("dev/memory")).expect("a note dir");
    fs::write(here.dir.join(note), "mine").expect("an edit");
    world
        .git
        .expect_changed()
        .returning(move |_, _, _| Ok(vec![note.into(), "dev/memory/other.md".into()]));
    world
        .git
        .expect_files()
        .withf(|_, which| *which == Files::Tracked)
        .returning(move |_, _| Ok(vec![note.into(), "file.txt".into()]));
    world
        .git
        .expect_restore()
        .withf(move |_, paths| paths == [note.to_string()])
        .times(1)
        .returning(|_, _| Ok(()));
    world
        .notifier
        .expect_send()
        .withf(|title, notice| {
            let before_path = notice.message.split("; kept in ").next().unwrap_or("");
            title == "PR Watch"
                && notice.message.starts_with(
                    "The update replaced your edits to the notes in dev/memory; kept in ",
                )
                && !before_path.to_ascii_lowercase().contains("skill")
        })
        .times(1)
        .return_const(());

    let steps = NoteEdits {
        state_dir: &world.state_dir,
        git: &world.git,
        notifier: &world.notifier,
        dir: &here.dir,
    }
    .keep("old", "new")
    .expect("kept");

    assert_eq!(steps.len(), 1);
    let before_path = steps[0].split(" kept in ").next().unwrap_or("");
    assert!(!before_path.to_ascii_lowercase().contains("skill"));
    let kept = fs::read_dir(world.state_dir.join("skill-edits"))
        .expect("the kept folder")
        .flatten()
        .next()
        .expect("one folder");
    let copy = kept.path().join(note);
    assert_eq!(fs::read_to_string(copy).expect("the copy"), "mine");
}
