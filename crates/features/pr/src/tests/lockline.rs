use super::*;

#[test]
fn the_two_formats_say_their_step_and_a_persons_words_are_no_lock() {
    let new =
        of("**Reviewing** · step 3 of 6 · reading the code · 4 min\n\nUpdated 10:00 UTC.").unwrap();
    assert_eq!((new.step, new.of, new.name.as_str()), (3, 6, "Code"));
    let old = of("### 🟡 reviewing: step 4 of 6, Find\n\n🟩🟩🟩🟨⬜⬜").unwrap();
    assert_eq!((old.step, old.name.as_str()), (4, "Find"));
    assert_eq!(old.line(), "Reviewing · step 4 of 6 · Find");
    assert_eq!(of("reviewing: starting.").unwrap().line(), "Reviewing now");
    assert_eq!(of("While reviewing the footer I found a bug."), None);
    assert_eq!(of("**Reviewing** · more tomorrow"), None);
}
