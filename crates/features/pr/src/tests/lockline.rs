use super::*;

#[test]
fn the_two_formats_say_their_step_and_a_persons_words_are_no_lock() {
    let new =
        of("**Reviewing** · step 3 of 6 · reading the code · 4 min\n\nUpdated 10:00 UTC.").unwrap();
    assert_eq!((new.step, new.of, new.name.as_str()), (3, 6, "Code"));
    let old = of("### 🟡 reviewing: step 4 of 6, Find\n\n🟩🟩🟩🟨⬜⬜").unwrap();
    assert_eq!(
        (old.step, old.of, old.name.as_str(), old.heading),
        (4, 6, "Find", Heading::Running)
    );
    let starting = of("reviewing: starting.").unwrap();
    assert_eq!((starting.step, starting.heading), (0, Heading::Running));
    assert_eq!(of("While reviewing the footer I found a bug."), None);
    assert_eq!(of("**Reviewing** · more tomorrow"), None);
}

#[test]
fn a_finished_or_stopped_lock_is_a_lock_and_old_finished_ones_still_read() {
    let heading = |body| of(body).map(|lock| lock.heading);
    assert_eq!(
        heading("**Reviewed** aaaa001 · nothing to fix · finished 09:30 UTC"),
        Some(Heading::Finished)
    );
    assert_eq!(heading("### ✅ reviewed: abc1234"), Some(Heading::Finished));
    assert_eq!(
        heading("**Stopped at step 3** · aaaa001 · stopped 09:30 UTC  \nAI usage limit."),
        Some(Heading::Stopped)
    );
    assert!(finished("**Reviewed** · finished 09:30 UTC"));
    assert!(!finished("**Stopped at step 3** · stopped 09:30 UTC"));
    assert_eq!(of("Stopped at step 3 of the checklist, see below."), None);
}
