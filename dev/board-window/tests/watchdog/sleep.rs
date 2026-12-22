use prw_dev::reader::hang::Note;
use prw_dev::watchdog::sleep::Sleep;

fn note(at: i64, slept: i64) -> Note {
    Note { at, slept }
}

#[test]
fn a_new_note_drops_an_older_start_of_the_mac_and_a_middle_one_with_no_sleep() {
    let day = 1_800_000_000;
    assert_eq!(Sleep::noted(&[], note(day, 600)), [note(day, 600)]);
    assert_eq!(
        Sleep::noted(&[note(day - 120, 600), note(day - 60, 600)], note(day, 600)),
        [note(day - 120, 600), note(day, 600)],
        "nothing slept between them"
    );
    assert_eq!(
        Sleep::noted(&[note(day - 120, 600), note(day - 60, 600)], note(day, 900)),
        [note(day - 120, 600), note(day - 60, 600), note(day, 900)]
    );
    assert_eq!(
        Sleep::noted(&[note(day - 60, 6000)], note(day, 100)),
        [note(day, 100)],
        "the Mac started anew"
    );
    assert_eq!(
        Sleep::noted(&[note(day - 60, 600)], note(day, 570)),
        [note(day - 60, 600), note(day, 600)],
        "a little lower is drift"
    );
    assert_eq!(
        Sleep::noted(&[note(day - 25 * 3600, 0), note(day - 60, 0)], note(day, 0)),
        [note(day - 60, 0), note(day, 0)],
        "past 24 h"
    );
    assert_eq!(
        Sleep::text(&[note(day - 60, 0), note(day, 30)]),
        format!("{} 0\n{day} 30\n", day - 60)
    );
}
