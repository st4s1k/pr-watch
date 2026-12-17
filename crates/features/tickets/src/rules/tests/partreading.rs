use super::{Ended, Hand, PartReading};

fn reading(mine: bool, hand: [bool; 3], ended: [bool; 3], flags: [bool; 2]) -> PartReading {
    PartReading {
        mine,
        reopened: flags[0],
        handed: flags[1],
        hand: Hand {
            kept_note: hand[0],
            left: hand[1],
            step_done: hand[2],
        },
        ended: Ended {
            done: ended[0],
            finished: ended[1],
            noted: ended[2],
        },
    }
}

#[test]
fn a_part_is_by_hand_and_over_by_the_facts_in_this_table() {
    let none = [false; 3];
    let table = [
        (
            "step done, You steps left: no hand part, over",
            reading(true, [false, true, true], none, [false, false]),
            (false, true),
        ),
        (
            "status of the story, step still at plan: over",
            reading(true, none, none, [false, true]),
            (false, true),
        ),
        (
            "status of the story and a hand part: by hand, over",
            reading(true, [true, true, false], none, [false, true]),
            (true, true),
        ),
        (
            "merged, the note of a hand part, status Pending: by hand, not over",
            reading(
                true,
                [true, false, false],
                [false, true, true],
                [false, false],
            ),
            (true, false),
        ),
        (
            "You steps left, step at plan: by hand, not over",
            reading(true, [false, true, false], none, [false, false]),
            (true, false),
        ),
        (
            "reopened after done: not over, no hand part",
            reading(
                true,
                [false, false, true],
                [true, false, false],
                [true, false],
            ),
            (false, false),
        ),
        (
            "a teammate's part is never by hand",
            reading(false, [true, true, false], none, [false, false]),
            (false, false),
        ),
        (
            "category done: over",
            reading(true, none, [true, false, false], [false, false]),
            (false, true),
        ),
    ];
    for (name, part, (by_hand, over)) in table {
        assert_eq!(part.by_hand(), by_hand, "{name}: by hand");
        assert_eq!(part.over(), over, "{name}: over");
    }
}
