//! Where a teammate's PR is drawn: its ten states and the Comments-only box, as in the accepted picture
//! (`dev/mockups/review-map-ten`). Queued and Your turn sit in one frame, the four states after a review in another, and
//! both are in OPEN. A new state is one line here, with its place.
use super::layout::{place, Group, Layout, Route, Say, Side};
use crate::reviewed::Reviewed::{
    Approved, AuthorsTurn, Closed, Draft, Merged, NotReviewed, Queued, Quiet, Ready, ReviewingNow,
    YourTurn,
};

const OPEN: &[&str] = &[
    Queued.id(),
    YourTurn.id(),
    ReviewingNow.id(),
    Ready.id(),
    AuthorsTurn.id(),
    Approved.id(),
    Quiet.id(),
];
const AFTER: &[&str] = &[Ready.id(), AuthorsTurn.id(), Approved.id(), Quiet.id()];
const WAITS: &[&str] = &[Queued.id(), YourTurn.id()];

pub static REVIEW: Layout = Layout {
    boxes: &[
        place(Draft.id(), 285.0, 8.0, 160.0, 56.0).owner(Draft.who()),
        place(Queued.id(), 220.0, 182.0, 150.0, 56.0).owner(Queued.who()),
        place(YourTurn.id(), 220.0, 306.0, 150.0, 56.0),
        place(ReviewingNow.id(), 575.0, 182.0, 190.0, 56.0),
        place(Ready.id(), 925.0, 166.0, 210.0, 56.0),
        place(AuthorsTurn.id(), 925.0, 258.0, 210.0, 56.0).owner(AuthorsTurn.who()),
        place(Approved.id(), 925.0, 350.0, 210.0, 56.0).owner(Approved.who()),
        place(Quiet.id(), 925.0, 442.0, 210.0, 56.0).owner(Quiet.who()),
        place(NotReviewed.id(), 170.0, 656.0, 160.0, 56.0).owner(NotReviewed.who()),
        place(Closed.id(), 590.0, 656.0, 160.0, 56.0)
            .notes(&[Closed.who()])
            .dashed(),
        place(Merged.id(), 925.0, 656.0, 210.0, 56.0)
            .notes(&[Merged.who()])
            .end(),
    ],
    groups: &[
        Group {
            name: "OPEN",
            rect: (140.0, 96.0, 1070.0, 504.0),
            members: OPEN,
            out: true,
        },
        Group {
            name: "After a review",
            rect: (900.0, 142.0, 295.0, 380.0),
            members: AFTER,
            out: true,
        },
        Group {
            name: "Waits for a review",
            rect: (170.0, 156.0, 250.0, 230.0),
            members: WAITS,
            out: false,
        },
    ],
    starts: &[("Waits for a review", (45.0, 271.0))],
    routes: &[
        Route {
            from: YourTurn.id(),
            to: ReviewingNow.id(),
            points: &[(370.0, 330.5), (600.0, 330.5), (600.0, 238.0)],
        },
        Route {
            from: ReviewingNow.id(),
            to: YourTurn.id(),
            points: &[(630.0, 238.0), (630.0, 337.5), (370.0, 337.5)],
        },
        Route {
            from: ReviewingNow.id(),
            to: AuthorsTurn.id(),
            points: &[(740.0, 238.0), (740.0, 286.0), (925.0, 286.0)],
        },
        Route {
            from: ReviewingNow.id(),
            to: Approved.id(),
            points: &[(710.0, 238.0), (710.0, 378.0), (925.0, 378.0)],
        },
        Route {
            from: ReviewingNow.id(),
            to: Quiet.id(),
            points: &[(680.0, 238.0), (680.0, 470.0), (925.0, 470.0)],
        },
        Route {
            from: Ready.id(),
            to: Approved.id(),
            points: &[
                (1135.0, 194.0),
                (1160.0, 194.0),
                (1160.0, 378.0),
                (1135.0, 378.0),
            ],
        },
        Route {
            from: "After a review",
            to: ReviewingNow.id(),
            points: &[
                (1040.0, 142.0),
                (1040.0, 116.0),
                (670.0, 116.0),
                (670.0, 182.0),
            ],
        },
        Route {
            from: "After a review",
            to: "Waits for a review",
            points: &[
                (1040.0, 522.0),
                (1040.0, 570.0),
                (395.0, 570.0),
                (395.0, 386.0),
            ],
        },
    ],
    sides: &[Side {
        from: ReviewingNow.id(),
        to: YourTurn.id(),
        sign: 1,
    }],
    lands: &[],
    says: &[
        Say {
            from: ReviewingNow.id(),
            to: Approved.id(),
            words: "approved",
        },
        Say {
            from: AuthorsTurn.id(),
            to: Approved.id(),
            words: "approved",
        },
        Say {
            from: "OPEN",
            to: Closed.id(),
            words: "closed",
        },
        Say {
            from: "OPEN",
            to: Merged.id(),
            words: "merged",
        },
    ],
    view: (0.0, 0.0, 1225.0, 740.0),
};
