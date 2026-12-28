use super::geometry::{Pt, Rect};
use super::layout::{place, Group, Layout, Route, Say, Side};
use crate::reviewed::Reviewed::{
    Approved, AuthorsTurn, Closed, Draft, Merged, Queued, Quiet, Ready, ReviewingNow, Skipped,
    WaitingForGate, YourTurn,
};

pub(super) struct ReviewPicture;

impl ReviewPicture {
    pub(super) fn layout() -> &'static Layout {
        &REVIEW
    }
}

const REVIEW_OPEN: &[&str] = &[
    Queued.id(),
    YourTurn.id(),
    ReviewingNow.id(),
    Ready.id(),
    AuthorsTurn.id(),
    Approved.id(),
    Quiet.id(),
];
const REVIEW_AFTER: &[&str] = &[Ready.id(), AuthorsTurn.id(), Approved.id(), Quiet.id()];
const REVIEW_WAITS: &[&str] = &[Queued.id(), YourTurn.id()];

static REVIEW: Layout = Layout {
    boxes: &[
        place(Draft.id(), 285.0, 8.0, 160.0, 56.0).owner(Draft.who()),
        place(Queued.id(), 220.0, 182.0, 150.0, 56.0).owner(Queued.who()),
        place(YourTurn.id(), 220.0, 306.0, 150.0, 56.0),
        place(ReviewingNow.id(), 575.0, 182.0, 190.0, 56.0),
        place(Ready.id(), 925.0, 166.0, 210.0, 56.0),
        place(AuthorsTurn.id(), 925.0, 258.0, 210.0, 56.0).owner(AuthorsTurn.who()),
        place(Approved.id(), 925.0, 350.0, 210.0, 56.0).owner(Approved.who()),
        place(Quiet.id(), 925.0, 442.0, 210.0, 56.0).owner(Quiet.who()),
        place(Skipped.id(), 170.0, 656.0, 160.0, 56.0).owner(Skipped.who()),
        place(WaitingForGate.id(), 370.0, 656.0, 180.0, 70.0).notes(&["resumes when open"]),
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
            rect: Rect {
                x: 140.0,
                y: 96.0,
                w: 1070.0,
                h: 504.0,
            },
            members: REVIEW_OPEN,
            out: true,
        },
        Group {
            name: "After a review",
            rect: Rect {
                x: 900.0,
                y: 142.0,
                w: 295.0,
                h: 380.0,
            },
            members: REVIEW_AFTER,
            out: true,
        },
        Group {
            name: "Waits for a review",
            rect: Rect {
                x: 170.0,
                y: 156.0,
                w: 250.0,
                h: 230.0,
            },
            members: REVIEW_WAITS,
            out: false,
        },
    ],
    starts: &[("Waits for a review", Pt { x: 45.0, y: 271.0 })],
    routes: &[
        Route {
            from: YourTurn.id(),
            to: ReviewingNow.id(),
            points: &[
                Pt { x: 370.0, y: 330.5 },
                Pt { x: 600.0, y: 330.5 },
                Pt { x: 600.0, y: 238.0 },
            ],
        },
        Route {
            from: ReviewingNow.id(),
            to: YourTurn.id(),
            points: &[
                Pt { x: 630.0, y: 238.0 },
                Pt { x: 630.0, y: 337.5 },
                Pt { x: 370.0, y: 337.5 },
            ],
        },
        Route {
            from: ReviewingNow.id(),
            to: AuthorsTurn.id(),
            points: &[
                Pt { x: 740.0, y: 238.0 },
                Pt { x: 740.0, y: 286.0 },
                Pt { x: 925.0, y: 286.0 },
            ],
        },
        Route {
            from: ReviewingNow.id(),
            to: Approved.id(),
            points: &[
                Pt { x: 710.0, y: 238.0 },
                Pt { x: 710.0, y: 378.0 },
                Pt { x: 925.0, y: 378.0 },
            ],
        },
        Route {
            from: ReviewingNow.id(),
            to: Quiet.id(),
            points: &[
                Pt { x: 680.0, y: 238.0 },
                Pt { x: 680.0, y: 470.0 },
                Pt { x: 925.0, y: 470.0 },
            ],
        },
        Route {
            from: Ready.id(),
            to: Approved.id(),
            points: &[
                Pt {
                    x: 1135.0,
                    y: 194.0,
                },
                Pt {
                    x: 1160.0,
                    y: 194.0,
                },
                Pt {
                    x: 1160.0,
                    y: 378.0,
                },
                Pt {
                    x: 1135.0,
                    y: 378.0,
                },
            ],
        },
        Route {
            from: "After a review",
            to: ReviewingNow.id(),
            points: &[
                Pt {
                    x: 1040.0,
                    y: 142.0,
                },
                Pt {
                    x: 1040.0,
                    y: 116.0,
                },
                Pt { x: 670.0, y: 116.0 },
                Pt { x: 670.0, y: 182.0 },
            ],
        },
        Route {
            from: "After a review",
            to: "Waits for a review",
            points: &[
                Pt {
                    x: 1040.0,
                    y: 522.0,
                },
                Pt {
                    x: 1040.0,
                    y: 570.0,
                },
                Pt { x: 395.0, y: 570.0 },
                Pt { x: 395.0, y: 386.0 },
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
    view: Rect {
        x: 0.0,
        y: 0.0,
        w: 1225.0,
        h: 740.0,
    },
};
