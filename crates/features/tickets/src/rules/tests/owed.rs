use super::{Owed, Owes, Story};
use crate::rules::keptowed::KeptOwed;

const LIMIT: i64 = 7200;

fn story() -> Story {
    Story {
        just_ended: false,
        all_over: true,
        qa_empty: true,
    }
}

fn owed(kept: Option<&KeptOwed>) -> Owed<'_> {
    Owed {
        story: story(),
        finishes: true,
        live: false,
        resumable: true,
        kept,
        waited: 10,
        limit: LIMIT,
    }
}

#[test]
fn each_state_of_an_owed_note_names_who_moves_next() {
    let (fresh, told) = (
        KeptOwed::default(),
        KeptOwed {
            resumed: true,
            ..KeptOwed::default()
        },
    );
    let just_ended = |live| Owed {
        story: Story {
            just_ended: true,
            ..story()
        },
        live,
        ..owed(None)
    };
    let cases = [
        (
            "it ended now, its session runs",
            just_ended(true),
            Owes::Session,
        ),
        ("it ended now, no session", just_ended(false), Owes::Resume),
        ("its session ended since", owed(Some(&fresh)), Owes::Resume),
        (
            "the resumed session runs",
            Owed {
                live: true,
                ..owed(Some(&told))
            },
            Owes::Session,
        ),
        (
            "the resumed session ended",
            owed(Some(&told)),
            Owes::You { late: false },
        ),
        (
            "you hold the ticket, or no PR of it was built",
            Owed {
                resumable: false,
                ..owed(Some(&fresh))
            },
            Owes::You { late: false },
        ),
        (
            "past the limit",
            Owed {
                waited: LIMIT,
                ..owed(Some(&told))
            },
            Owes::You { late: true },
        ),
        (
            "the resumed session runs past the limit",
            Owed {
                live: true,
                waited: LIMIT,
                ..owed(Some(&told))
            },
            Owes::You { late: true },
        ),
    ];
    for (name, one, want) in cases {
        assert_eq!(one.decide(), want, "{name}");
    }
}

#[test]
fn a_written_note_an_open_part_the_switch_off_or_an_old_story_owes_nothing() {
    let kept = KeptOwed::default();
    let of = |change: fn(&mut Story)| {
        let mut story = story();
        change(&mut story);
        Owed {
            story,
            ..owed(Some(&kept))
        }
    };
    for (name, one) in [
        ("written", of(|story| story.qa_empty = false)),
        ("a part is open again", of(|story| story.all_over = false)),
        (
            "the switch is off",
            Owed {
                finishes: false,
                ..owed(Some(&kept))
            },
        ),
        ("it ended before PR Watch looked", owed(None)),
    ] {
        assert_eq!(one.decide(), Owes::Nothing, "{name}");
    }
}
