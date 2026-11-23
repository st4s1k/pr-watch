//! The Stages map's pictures, GET /api/map/diagram?part=pr|step and /api/map/review/diagram: `{svg, css}`, the picture
//! with no colour of its own and the class rules under `.smap svg`. The page colours it and lights a PR's way. Each
//! part is drawn from its table at hand-placed places; the page lights them (ui/statemap/maplit.js).
use prw_core::table::Registry;
use prw_pr::pr::Pr;
use serde_json::Value;

use super::layout::{place, Group, Land, Layout, Route, Say, Side};
use super::Map;
use crate::reviewed::Reviewed::{
    self, Approved, AuthorsTurn, Closed, Draft, Merged, NotReviewed, Queued, Quiet, Ready,
    ReviewingNow, YourTurn,
};

pub enum Part {
    /// A PR's states.
    Pr,
    /// A ticket's steps.
    Step,
    /// A teammate's PR: its ten states (its own address, not a `?part=`).
    Review,
}

impl Part {
    /// The part a `?part=` names; None: there is no such part.
    pub fn named(name: &str) -> Option<Part> {
        match name {
            "pr" => Some(Part::Pr),
            "step" => Some(Part::Step),
            _ => None,
        }
    }

    /// Where the part's states are drawn.
    pub fn layout(&self) -> &'static Layout {
        match self {
            Part::Pr => &PR,
            Part::Step => &STEP,
            Part::Review => &REVIEW,
        }
    }

    /// The picture of the part as (svg, css), or None for a table that is not kept.
    pub fn diagram(&self, reg: &Registry) -> Option<(String, String)> {
        self.with_map(reg, |map| (map.svg(), Map::rules()))
    }

    /// The picture of the part as data for the native window (`Map::scene`), or None for a table that is not kept.
    pub fn scene(&self, reg: &Registry) -> Option<Value> {
        self.with_map(reg, |map| map.scene())
    }

    fn with_map<T>(&self, reg: &Registry, draw: impl FnOnce(&Map) -> T) -> Option<T> {
        let review;
        let map = match self {
            Part::Pr => Map::from_config("pr", "A PR's states", reg.table("pr")?, self.layout()),
            Part::Step => Map::from_config(
                "step",
                "A ticket's steps",
                reg.table("step")?,
                self.layout(),
            ),
            Part::Review => {
                review = Reviewed::table();
                Map::from_config("review", "A reviewed PR's states", &review, self.layout())
            }
        };
        Some(draw(&map))
    }
}

// Where a PR's states are drawn: the hand-placed picture of the old Stages popup, kept as a table. A new state is one
// line here, with its place.
const PR_OPEN: &[&str] = &[
    Pr::InReview.id(),
    Pr::Fixing.id(),
    Pr::WaitsForGitHub.id(),
    Pr::Pushing.id(),
    Pr::Staged.id(),
    Pr::YourCall.id(),
];

static PR: Layout = Layout {
    boxes: &[
        place(Pr::InReview.id(), 260.0, 698.0, 180.0, 56.0),
        place(Pr::Fixing.id(), 520.0, 691.0, 180.0, 70.0).notes(&["fix session after 10 min"]),
        place(Pr::WaitsForGitHub.id(), 780.0, 698.0, 180.0, 56.0),
        place(Pr::Pushing.id(), 260.0, 848.0, 180.0, 56.0),
        place(Pr::Staged.id(), 520.0, 848.0, 180.0, 56.0),
        place(Pr::YourCall.id(), 780.0, 848.0, 180.0, 56.0),
        place(Pr::BehindMain.id(), 260.0, 998.0, 180.0, 70.0).notes(&["rebases when it is clean"]),
        place(Pr::ConflictsWithMain.id(), 520.0, 998.0, 180.0, 70.0)
            .notes(&["only if git can't replay it"]),
        place(Pr::CheckFailing.id(), 780.0, 998.0, 180.0, 70.0)
            .notes(&["only if a rerun stays red"]),
        place(Pr::Draft.id(), 20.0, 691.0, 180.0, 70.0).notes(&["mark it ready"]),
        place(Pr::Held.id(), 20.0, 841.0, 180.0, 70.0).notes(&["a teammate's, set aside"]),
        place(Pr::Reworking.id(), 20.0, 991.0, 180.0, 70.0).notes(&["your change, from the chat"]),
        place(Pr::Closed.id(), 20.0, 1221.0, 180.0, 70.0)
            .notes(&["from any state, not merged", "its jobs end"])
            .dashed(),
        place(Pr::MergeRefused.id(), 520.0, 1111.0, 180.0, 70.0).notes(&["after one more try"]),
        place(Pr::Merging.id(), 780.0, 1111.0, 180.0, 70.0).notes(&["holds for a chat change"]),
        place(Pr::Merged.id(), 780.0, 1218.0, 180.0, 70.0)
            .notes(&["from any state, on GitHub"])
            .end(),
    ],
    groups: &[Group {
        name: "OPEN",
        rect: (230.0, 658.0, 760.0, 290.0),
        members: PR_OPEN,
        out: true,
    }],
    starts: &[],
    routes: PR_ROUTES,
    sides: &[
        Side {
            from: Pr::Reworking.id(),
            to: Pr::Pushing.id(),
            sign: -1,
        },
        Side {
            from: Pr::Pushing.id(),
            to: Pr::InReview.id(),
            sign: 1,
        },
        Side {
            from: Pr::InReview.id(),
            to: Pr::Pushing.id(),
            sign: 1,
        },
    ],
    lands: &[
        Land {
            from: Pr::Held.id(),
            to: Pr::InReview.id(),
            group: "OPEN",
        },
        Land {
            from: Pr::BehindMain.id(),
            to: Pr::InReview.id(),
            group: "OPEN",
        },
        Land {
            from: Pr::ConflictsWithMain.id(),
            to: Pr::InReview.id(),
            group: "OPEN",
        },
        Land {
            from: Pr::BehindMain.id(),
            to: Pr::YourCall.id(),
            group: "OPEN",
        },
        Land {
            from: Pr::ConflictsWithMain.id(),
            to: Pr::YourCall.id(),
            group: "OPEN",
        },
        Land {
            from: Pr::YourCall.id(),
            to: Pr::BehindMain.id(),
            group: "OPEN",
        },
        Land {
            from: Pr::CheckFailing.id(),
            to: Pr::InReview.id(),
            group: "OPEN",
        },
    ],
    says: &[
        Say {
            from: Pr::Draft.id(),
            to: Pr::InReview.id(),
            words: "ready",
        },
        Say {
            from: Pr::Fixing.id(),
            to: Pr::Pushing.id(),
            words: "push",
        },
        Say {
            from: Pr::Pushing.id(),
            to: Pr::Fixing.id(),
            words: "",
        },
        Say {
            from: Pr::Pushing.id(),
            to: Pr::WaitsForGitHub.id(),
            words: "",
        },
        Say {
            from: Pr::YourCall.id(),
            to: Pr::Fixing.id(),
            words: "",
        },
        Say {
            from: Pr::YourCall.id(),
            to: Pr::InReview.id(),
            words: "",
        },
        Say {
            from: "OPEN",
            to: Pr::BehindMain.id(),
            words: "",
        },
        Say {
            from: Pr::BehindMain.id(),
            to: "OPEN",
            words: "rebased",
        },
        Say {
            from: Pr::ConflictsWithMain.id(),
            to: "OPEN",
            words: "solved",
        },
        Say {
            from: Pr::Staged.id(),
            to: Pr::InReview.id(),
            words: "",
        },
        Say {
            from: Pr::Pushing.id(),
            to: Pr::YourCall.id(),
            words: "",
        },
        Say {
            from: Pr::InReview.id(),
            to: Pr::Held.id(),
            words: "",
        },
        Say {
            from: Pr::WaitsForGitHub.id(),
            to: Pr::Held.id(),
            words: "",
        },
        Say {
            from: Pr::Held.id(),
            to: "OPEN",
            words: "",
        },
    ],
    view: (10.0, 612.0, 1064.0, 692.0),
};

// The hand-drawn routes of a PR's arrows: where a straight line would run across a box, the points it bends at.
const PR_ROUTES: &[Route] = &[
    Route {
        from: Pr::Draft.id(),
        to: Pr::WaitsForGitHub.id(),
        points: &[
            (110.0, 691.0),
            (110.0, 634.0),
            (940.0, 634.0),
            (940.0, 698.0),
        ],
    },
    Route {
        from: Pr::InReview.id(),
        to: Pr::WaitsForGitHub.id(),
        points: &[
            (350.0, 698.0),
            (350.0, 676.0),
            (870.0, 676.0),
            (870.0, 696.0),
        ],
    },
    Route {
        from: Pr::WaitsForGitHub.id(),
        to: Pr::InReview.id(),
        points: &[
            (910.0, 698.0),
            (910.0, 650.0),
            (410.0, 650.0),
            (410.0, 696.0),
        ],
    },
    Route {
        from: Pr::Fixing.id(),
        to: Pr::WaitsForGitHub.id(),
        points: &[
            (640.0, 761.0),
            (640.0, 786.0),
            (870.0, 786.0),
            (870.0, 754.0),
        ],
    },
    Route {
        from: Pr::InReview.id(),
        to: Pr::Pushing.id(),
        points: &[
            (260.0, 728.0),
            (240.0, 728.0),
            (240.0, 872.0),
            (260.0, 872.0),
        ],
    },
    Route {
        from: Pr::Staged.id(),
        to: Pr::InReview.id(),
        points: &[
            (600.0, 848.0),
            (600.0, 780.0),
            (312.0, 780.0),
            (312.0, 756.0),
        ],
    },
    Route {
        from: Pr::YourCall.id(),
        to: Pr::CheckFailing.id(),
        points: &[(940.0, 904.0), (940.0, 998.0)],
    },
    Route {
        from: Pr::YourCall.id(),
        to: Pr::InReview.id(),
        points: &[
            (830.0, 848.0),
            (830.0, 826.0),
            (280.0, 826.0),
            (280.0, 756.0),
        ],
    },
    Route {
        from: Pr::WaitsForGitHub.id(),
        to: Pr::Merging.id(),
        points: &[
            (960.0, 726.0),
            (1030.0, 726.0),
            (1030.0, 1146.0),
            (962.0, 1146.0),
        ],
    },
    Route {
        from: Pr::Reworking.id(),
        to: Pr::Pushing.id(),
        points: &[
            (200.0, 1018.0),
            (238.0, 1018.0),
            (238.0, 893.0),
            (260.0, 893.0),
        ],
    },
    Route {
        from: Pr::Fixing.id(),
        to: Pr::Pushing.id(),
        points: &[
            (560.0, 761.0),
            (560.0, 828.0),
            (410.0, 828.0),
            (410.0, 848.0),
        ],
    },
    Route {
        from: Pr::Pushing.id(),
        to: Pr::WaitsForGitHub.id(),
        points: &[
            (380.0, 848.0),
            (380.0, 812.0),
            (930.0, 812.0),
            (930.0, 754.0),
        ],
    },
    Route {
        from: Pr::InReview.id(),
        to: Pr::Held.id(),
        points: &[
            (260.0, 740.0),
            (245.0, 740.0),
            (245.0, 870.0),
            (200.0, 870.0),
        ],
    },
    Route {
        from: Pr::WaitsForGitHub.id(),
        to: Pr::Held.id(),
        points: &[
            (800.0, 698.0),
            (800.0, 616.0),
            (14.0, 616.0),
            (14.0, 876.0),
            (20.0, 876.0),
        ],
    },
    Route {
        from: Pr::Pushing.id(),
        to: Pr::Fixing.id(),
        points: &[
            (266.0, 848.0),
            (266.0, 794.0),
            (530.0, 794.0),
            (530.0, 761.0),
        ],
    },
    Route {
        from: Pr::Pushing.id(),
        to: Pr::Staged.id(),
        points: &[
            (330.0, 904.0),
            (330.0, 926.0),
            (610.0, 926.0),
            (610.0, 904.0),
        ],
    },
    Route {
        from: Pr::Pushing.id(),
        to: Pr::YourCall.id(),
        points: &[
            (400.0, 904.0),
            (400.0, 980.0),
            (850.0, 980.0),
            (850.0, 904.0),
        ],
    },
    Route {
        from: Pr::Reworking.id(),
        to: Pr::YourCall.id(),
        points: &[
            (110.0, 1061.0),
            (110.0, 1189.0),
            (1005.0, 1189.0),
            (1005.0, 880.0),
            (960.0, 880.0),
        ],
    },
    Route {
        from: Pr::Staged.id(),
        to: Pr::Pushing.id(),
        points: &[
            (540.0, 904.0),
            (540.0, 960.0),
            (300.0, 960.0),
            (300.0, 904.0),
        ],
    },
    Route {
        from: Pr::Fixing.id(),
        to: Pr::YourCall.id(),
        points: &[
            (700.0, 742.0),
            (712.0, 742.0),
            (712.0, 862.0),
            (780.0, 862.0),
        ],
    },
    Route {
        from: Pr::YourCall.id(),
        to: Pr::Fixing.id(),
        points: &[
            (780.0, 890.0),
            (706.0, 890.0),
            (706.0, 752.0),
            (700.0, 752.0),
        ],
    },
];

// Where a teammate's PR is drawn: its ten states and the Comments-only box, as in the accepted picture
// (`~/.pr-watch-dev/mockups/review-map-ten`). Queued and Your turn sit in one frame, the four states after a review in another, and
// both are in OPEN. A new state is one line here, with its place.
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
            members: REVIEW_OPEN,
            out: true,
        },
        Group {
            name: "After a review",
            rect: (900.0, 142.0, 295.0, 380.0),
            members: REVIEW_AFTER,
            out: true,
        },
        Group {
            name: "Waits for a review",
            rect: (170.0, 156.0, 250.0, 230.0),
            members: REVIEW_WAITS,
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

// Where a ticket's steps are drawn, Reading to Done: the ticket's own map. A new step is one line here, with its place.
static STEP: Layout = Layout {
    boxes: &[
        place("read", 40.0, 78.0, 108.0, 56.0),
        place("plan", 208.0, 78.0, 108.0, 56.0),
        place("plan_ready", 376.0, 78.0, 108.0, 56.0),
        place("build", 544.0, 78.0, 108.0, 56.0),
        place("test", 732.0, 78.0, 108.0, 56.0),
        place("pr", 1070.0, 78.0, 108.0, 56.0),
        place("not_yours", 40.0, 220.0, 170.0, 56.0),
        place("waits", 240.0, 330.0, 210.0, 56.0),
        place("finishing", 900.0, 220.0, 150.0, 56.0),
        place("moving_jira", 780.0, 330.0, 150.0, 56.0),
        place("over", 560.0, 330.0, 150.0, 56.0),
        place("done", 1000.0, 330.0, 190.0, 56.0).end(),
        place("stopped", 500.0, 225.0, 150.0, 56.0),
    ],
    groups: &[Group {
        name: "WORKING",
        rect: (20.0, 60.0, 1170.0, 94.0),
        members: &["read", "plan", "plan_ready", "build", "test", "pr"],
        out: true,
    }],
    starts: &[
        ("read", (10.0, 106.0)),
        ("plan", (262.0, 34.0)),
        ("waits", (200.0, 358.0)),
    ],
    routes: &[
        Route {
            from: "pr",
            to: "build",
            points: &[(1124.0, 78.0), (1124.0, 40.0), (598.0, 40.0), (598.0, 78.0)],
        },
        Route {
            from: "pr",
            to: "over",
            points: &[
                (1178.0, 106.0),
                (1235.0, 106.0),
                (1235.0, 420.0),
                (600.0, 420.0),
                (600.0, 386.0),
            ],
        },
        Route {
            from: "waits",
            to: "not_yours",
            points: &[(240.0, 372.0), (80.0, 372.0), (80.0, 276.0)],
        },
        Route {
            from: "not_yours",
            to: "plan",
            points: &[
                (150.0, 220.0),
                (150.0, 214.0),
                (262.0, 214.0),
                (262.0, 134.0),
            ],
        },
        Route {
            from: "not_yours",
            to: "pr",
            points: &[
                (170.0, 276.0),
                (170.0, 310.0),
                (1130.0, 310.0),
                (1130.0, 134.0),
            ],
        },
        Route {
            from: "read",
            to: "stopped",
            points: &[
                (142.0, 134.0),
                (142.0, 190.0),
                (525.0, 190.0),
                (525.0, 225.0),
            ],
        },
        Route {
            from: "stopped",
            to: "read",
            points: &[
                (510.0, 225.0),
                (510.0, 197.0),
                (135.0, 197.0),
                (135.0, 134.0),
            ],
        },
        Route {
            from: "plan",
            to: "stopped",
            points: &[
                (300.0, 134.0),
                (300.0, 166.0),
                (540.0, 166.0),
                (540.0, 225.0),
            ],
        },
        Route {
            from: "test",
            to: "stopped",
            points: &[(760.0, 134.0), (760.0, 253.0), (650.0, 253.0)],
        },
        Route {
            from: "pr",
            to: "finishing",
            points: &[
                (1090.0, 134.0),
                (1090.0, 180.0),
                (975.0, 180.0),
                (975.0, 220.0),
            ],
        },
        Route {
            from: "finishing",
            to: "over",
            points: &[
                (900.0, 248.0),
                (860.0, 248.0),
                (860.0, 300.0),
                (700.0, 300.0),
                (700.0, 330.0),
            ],
        },
        Route {
            from: "over",
            to: "done",
            points: &[
                (690.0, 386.0),
                (690.0, 440.0),
                (1150.0, 440.0),
                (1150.0, 386.0),
            ],
        },
        Route {
            from: "done",
            to: "plan",
            points: &[
                (1095.0, 386.0),
                (1095.0, 455.0),
                (462.0, 455.0),
                (462.0, 150.0),
                (230.0, 150.0),
                (230.0, 134.0),
            ],
        },
    ],
    sides: &[
        Side {
            from: "test",
            to: "pr",
            sign: -1,
        },
        Side {
            from: "pr",
            to: "build",
            sign: -1,
        },
        Side {
            from: "WORKING",
            to: "not_yours",
            sign: -1,
        },
        Side {
            from: "waits",
            to: "not_yours",
            sign: 1,
        },
        Side {
            from: "stopped",
            to: "read",
            sign: 1,
        },
        Side {
            from: "plan",
            to: "stopped",
            sign: 1,
        },
    ],
    lands: &[],
    says: &[
        Say {
            from: "finishing",
            to: "moving_jira",
            words: "delivered",
        },
        Say {
            from: "over",
            to: "moving_jira",
            words: "late",
        },
        Say {
            from: "moving_jira",
            to: "done",
            words: "moved",
        },
    ],
    view: (0.0, 0.0, 1290.0, 480.0),
};

#[cfg(test)]
#[path = "tests/part.rs"]
mod tests;
