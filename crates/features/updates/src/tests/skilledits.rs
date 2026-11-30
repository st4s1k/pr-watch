use std::fs;

use prw_core::git::Files;

use super::SkillEdits;
use crate::world::World;

#[test]
fn an_edited_skill_the_release_replaced_is_kept_restored_and_told_once() {
    let mut world = World::new("edits");
    let here = world.checkout();
    let skill = "skills/prw-pr-fix/SKILL.md";
    fs::create_dir_all(here.dir.join("skills/prw-pr-fix")).expect("a skill");
    fs::write(here.dir.join(skill), "mine").expect("an edit");
    world
        .git
        .expect_changed()
        .returning(move |_, _, _| Ok(vec![skill.into(), "skills/other/SKILL.md".into()]));
    world
        .git
        .expect_files()
        .withf(|_, which| *which == Files::Tracked)
        .returning(move |_, _| Ok(vec![skill.into(), "file.txt".into()]));
    world
        .git
        .expect_restore()
        .withf(move |_, paths| paths == [skill.to_string()])
        .times(1)
        .returning(|_, _| Ok(()));
    world
        .notifier
        .expect_send()
        .withf(|title, notice| {
            title == "PR Watch"
                && notice
                    .message
                    .starts_with("The update replaced your edits to the skill prw-pr-fix; kept in ")
        })
        .times(1)
        .return_const(());

    let steps = SkillEdits {
        state_dir: &world.state_dir,
        git: &world.git,
        notifier: &world.notifier,
        dir: &here.dir,
    }
    .keep("old", "new")
    .expect("kept");

    assert_eq!(steps.len(), 1);
    let kept = fs::read_dir(world.state_dir.join("skill-edits"))
        .expect("the kept folder")
        .flatten()
        .next()
        .expect("one folder");
    let copy = kept.path().join("prw-pr-fix/SKILL.md");
    assert_eq!(fs::read_to_string(copy).expect("the copy"), "mine");
}
