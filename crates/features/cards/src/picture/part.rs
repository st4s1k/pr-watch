use prw_pr::pr::Pr;
use prw_store::registry::Registry;
use serde_json::Value;

use super::geometry::{Pt, Rect};
use super::layout::{place, Group, Land, Layout, Route, Say, Side};
use super::Map;
use crate::reviewed::Reviewed::{
    self, Approved, AuthorsTurn, Closed, Draft, Merged, Queued, Quiet, Ready, ReviewingNow,
    Skipped, YourTurn,
};

pub enum Part {
    Pr,
    Step,
    Review,
}

impl Part {
    pub fn named(name: &str) -> Option<Part> {
        match name {
            "pr" => Some(Part::Pr),
            "step" => Some(Part::Step),
            _ => None,
        }
    }

    pub fn layout(&self) -> &'static Layout {
        match self {
            Part::Pr => &PR,
            Part::Step => &STEP,
            Part::Review => &REVIEW,
        }
    }

    pub fn diagram(&self, reg: &Registry) -> Option<(String, String)> {
        let mut review = None;
        Some((self.build_map(reg, &mut review, false)?.svg(), Map::rules()))
    }

    pub fn scene(&self, reg: &Registry, found_any: bool) -> Option<Value> {
        let mut review = None;
        Some(self.build_map(reg, &mut review, found_any)?.scene())
    }

    fn build_map<'a>(
        &self,
        reg: &'a Registry,
        review: &'a mut Option<prw_core::table::TableDef>,
        found_any: bool,
    ) -> Option<Map<'a>> {
        Some(match self {
            Part::Pr => Map::from_config("pr", "A PR's states", reg.table("pr")?, self.layout()),
            Part::Step => Map::from_config(
                "step",
                "A ticket's steps",
                reg.table("step")?,
                self.layout(),
            ),
            Part::Review => {
                let table = review.insert(Reviewed::table_of(found_any));
                Map::from_config("review", "A reviewed PR's states", table, self.layout())
            }
        })
    }
}

const PR_OPEN: &[&str] = &[
    Pr::InReview.id(),
    Pr::Fixing.id(),
    Pr::ChecksRunning.id(),
    Pr::WaitsForApproval.id(),
    Pr::ReadyToMerge.id(),
    Pr::Pushing.id(),
    Pr::Staged.id(),
    Pr::YourCall.id(),
];

static PR: Layout = Layout {
    boxes: &[
        place(Pr::InReview.id(), 260.0, 698.0, 180.0, 56.0),
        place(Pr::Fixing.id(), 520.0, 691.0, 180.0, 70.0).notes(&["fix session after 10 min"]),
        place(Pr::ChecksRunning.id(), 780.0, 698.0, 180.0, 56.0),
        place(Pr::WaitsForApproval.id(), 1040.0, 698.0, 180.0, 56.0),
        place(Pr::ReadyToMerge.id(), 1040.0, 848.0, 180.0, 56.0),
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
        place(Pr::Stopped.id(), 20.0, 1111.0, 180.0, 70.0).notes(&["Resume goes back"]),
        place(Pr::Closed.id(), 20.0, 1221.0, 180.0, 70.0)
            .notes(&["from any state, not merged", "its jobs end"])
            .dashed(),
        place(Pr::MergeRefused.id(), 780.0, 1111.0, 180.0, 70.0).notes(&["after one more try"]),
        place(Pr::Merging.id(), 1040.0, 1111.0, 180.0, 70.0).notes(&["holds for a chat change"]),
        place(Pr::Merged.id(), 1040.0, 1218.0, 180.0, 70.0)
            .notes(&["from any state, on GitHub"])
            .end(),
    ],
    groups: &[Group {
        name: "OPEN",
        rect: Rect {
            x: 230.0,
            y: 658.0,
            w: 1020.0,
            h: 306.0,
        },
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
            sign: -1,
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
            to: Pr::ChecksRunning.id(),
            words: "",
        },
        Say {
            from: Pr::ChecksRunning.id(),
            to: Pr::WaitsForApproval.id(),
            words: "",
        },
        Say {
            from: Pr::WaitsForApproval.id(),
            to: Pr::ReadyToMerge.id(),
            words: "",
        },
        Say {
            from: Pr::ReadyToMerge.id(),
            to: Pr::Merging.id(),
            words: "",
        },
        Say {
            from: Pr::Fixing.id(),
            to: Pr::WaitsForApproval.id(),
            words: "",
        },
        Say {
            from: Pr::WaitsForApproval.id(),
            to: Pr::Fixing.id(),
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
            from: Pr::WaitsForApproval.id(),
            to: Pr::Held.id(),
            words: "",
        },
        Say {
            from: Pr::Held.id(),
            to: "OPEN",
            words: "",
        },
    ],
    view: Rect {
        x: 10.0,
        y: 602.0,
        w: 1324.0,
        h: 702.0,
    },
};

const PR_ROUTES: &[Route] = &[
    Route {
        from: Pr::Draft.id(),
        to: Pr::WaitsForApproval.id(),
        points: &[
            Pt { x: 110.0, y: 691.0 },
            Pt { x: 110.0, y: 630.0 },
            Pt {
                x: 1200.0,
                y: 630.0,
            },
            Pt {
                x: 1200.0,
                y: 698.0,
            },
        ],
    },
    Route {
        from: Pr::InReview.id(),
        to: Pr::WaitsForApproval.id(),
        points: &[
            Pt { x: 410.0, y: 698.0 },
            Pt { x: 410.0, y: 666.0 },
            Pt {
                x: 1130.0,
                y: 666.0,
            },
            Pt {
                x: 1130.0,
                y: 698.0,
            },
        ],
    },
    Route {
        from: Pr::WaitsForApproval.id(),
        to: Pr::InReview.id(),
        points: &[
            Pt {
                x: 1170.0,
                y: 698.0,
            },
            Pt {
                x: 1170.0,
                y: 646.0,
            },
            Pt { x: 350.0, y: 646.0 },
            Pt { x: 350.0, y: 698.0 },
        ],
    },
    Route {
        from: Pr::Fixing.id(),
        to: Pr::WaitsForApproval.id(),
        points: &[
            Pt { x: 640.0, y: 691.0 },
            Pt { x: 640.0, y: 672.0 },
            Pt {
                x: 1090.0,
                y: 672.0,
            },
            Pt {
                x: 1090.0,
                y: 698.0,
            },
        ],
    },
    Route {
        from: Pr::WaitsForApproval.id(),
        to: Pr::Fixing.id(),
        points: &[
            Pt {
                x: 1070.0,
                y: 698.0,
            },
            Pt {
                x: 1070.0,
                y: 679.0,
            },
            Pt { x: 670.0, y: 679.0 },
            Pt { x: 670.0, y: 691.0 },
        ],
    },
    Route {
        from: Pr::Staged.id(),
        to: Pr::InReview.id(),
        points: &[
            Pt { x: 590.0, y: 848.0 },
            Pt { x: 590.0, y: 770.0 },
            Pt { x: 425.0, y: 770.0 },
            Pt { x: 425.0, y: 754.0 },
        ],
    },
    Route {
        from: Pr::YourCall.id(),
        to: Pr::CheckFailing.id(),
        points: &[Pt { x: 940.0, y: 904.0 }, Pt { x: 940.0, y: 998.0 }],
    },
    Route {
        from: Pr::YourCall.id(),
        to: Pr::InReview.id(),
        points: &[
            Pt { x: 836.0, y: 904.0 },
            Pt { x: 836.0, y: 958.0 },
            Pt { x: 248.0, y: 958.0 },
            Pt { x: 248.0, y: 748.0 },
            Pt { x: 260.0, y: 748.0 },
        ],
    },
    Route {
        from: Pr::WaitsForApproval.id(),
        to: Pr::Merging.id(),
        points: &[
            Pt {
                x: 1220.0,
                y: 726.0,
            },
            Pt {
                x: 1290.0,
                y: 726.0,
            },
            Pt {
                x: 1290.0,
                y: 1146.0,
            },
            Pt {
                x: 1220.0,
                y: 1146.0,
            },
        ],
    },
    Route {
        from: Pr::Reworking.id(),
        to: Pr::Pushing.id(),
        points: &[
            Pt {
                x: 200.0,
                y: 1018.0,
            },
            Pt {
                x: 240.0,
                y: 1018.0,
            },
            Pt { x: 240.0, y: 893.0 },
            Pt { x: 260.0, y: 893.0 },
        ],
    },
    Route {
        from: Pr::Fixing.id(),
        to: Pr::Pushing.id(),
        points: &[
            Pt { x: 550.0, y: 761.0 },
            Pt { x: 550.0, y: 822.0 },
            Pt { x: 434.0, y: 822.0 },
            Pt { x: 434.0, y: 848.0 },
        ],
    },
    Route {
        from: Pr::Pushing.id(),
        to: Pr::ChecksRunning.id(),
        points: &[
            Pt { x: 410.0, y: 848.0 },
            Pt { x: 410.0, y: 782.0 },
            Pt { x: 446.0, y: 782.0 },
            Pt { x: 446.0, y: 686.0 },
            Pt { x: 850.0, y: 686.0 },
            Pt { x: 850.0, y: 698.0 },
        ],
    },
    Route {
        from: Pr::InReview.id(),
        to: Pr::Held.id(),
        points: &[
            Pt { x: 260.0, y: 738.0 },
            Pt { x: 216.0, y: 738.0 },
            Pt { x: 216.0, y: 856.0 },
            Pt { x: 200.0, y: 856.0 },
        ],
    },
    Route {
        from: Pr::WaitsForApproval.id(),
        to: Pr::Held.id(),
        points: &[
            Pt {
                x: 1212.0,
                y: 698.0,
            },
            Pt {
                x: 1212.0,
                y: 608.0,
            },
            Pt { x: 14.0, y: 608.0 },
            Pt { x: 14.0, y: 876.0 },
            Pt { x: 20.0, y: 876.0 },
        ],
    },
    Route {
        from: Pr::Pushing.id(),
        to: Pr::Fixing.id(),
        points: &[
            Pt { x: 422.0, y: 848.0 },
            Pt { x: 422.0, y: 796.0 },
            Pt { x: 530.0, y: 796.0 },
            Pt { x: 530.0, y: 761.0 },
        ],
    },
    Route {
        from: Pr::Pushing.id(),
        to: Pr::Staged.id(),
        points: &[
            Pt { x: 380.0, y: 904.0 },
            Pt { x: 380.0, y: 922.0 },
            Pt { x: 540.0, y: 922.0 },
            Pt { x: 540.0, y: 904.0 },
        ],
    },
    Route {
        from: Pr::Pushing.id(),
        to: Pr::YourCall.id(),
        points: &[
            Pt { x: 300.0, y: 904.0 },
            Pt { x: 300.0, y: 950.0 },
            Pt { x: 810.0, y: 950.0 },
            Pt { x: 810.0, y: 904.0 },
        ],
    },
    Route {
        from: Pr::Reworking.id(),
        to: Pr::YourCall.id(),
        points: &[
            Pt {
                x: 110.0,
                y: 1061.0,
            },
            Pt {
                x: 110.0,
                y: 1088.0,
            },
            Pt {
                x: 1008.0,
                y: 1088.0,
            },
            Pt {
                x: 1008.0,
                y: 880.0,
            },
            Pt { x: 960.0, y: 880.0 },
        ],
    },
    Route {
        from: Pr::Staged.id(),
        to: Pr::Pushing.id(),
        points: &[
            Pt { x: 580.0, y: 904.0 },
            Pt { x: 580.0, y: 940.0 },
            Pt { x: 340.0, y: 940.0 },
            Pt { x: 340.0, y: 904.0 },
        ],
    },
    Route {
        from: Pr::Fixing.id(),
        to: Pr::YourCall.id(),
        points: &[
            Pt { x: 686.0, y: 761.0 },
            Pt { x: 686.0, y: 774.0 },
            Pt { x: 724.0, y: 774.0 },
            Pt { x: 724.0, y: 862.0 },
            Pt { x: 780.0, y: 862.0 },
        ],
    },
    Route {
        from: Pr::YourCall.id(),
        to: Pr::Fixing.id(),
        points: &[
            Pt { x: 780.0, y: 890.0 },
            Pt { x: 712.0, y: 890.0 },
            Pt { x: 712.0, y: 782.0 },
            Pt { x: 672.0, y: 782.0 },
            Pt { x: 672.0, y: 761.0 },
        ],
    },
];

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

static STEP: Layout = Layout {
    boxes: &[
        place("read", 90.0, 166.0, 108.0, 56.0),
        place("plan", 258.0, 166.0, 108.0, 56.0),
        place("plan_ready", 426.0, 166.0, 108.0, 56.0),
        place("build", 594.0, 166.0, 108.0, 56.0),
        place("test", 782.0, 166.0, 108.0, 56.0),
        place("pr", 1140.0, 166.0, 120.0, 56.0),
        place("not_yours", 70.0, 320.0, 170.0, 56.0),
        place("waits", 260.0, 440.0, 210.0, 56.0),
        place("finishing", 960.0, 330.0, 150.0, 56.0),
        place("local", 740.0, 330.0, 150.0, 56.0),
        place("moving_jira", 850.0, 450.0, 150.0, 56.0),
        place("your_call", 850.0, 560.0, 150.0, 56.0),
        place("over", 540.0, 450.0, 150.0, 56.0),
        place("done", 1100.0, 450.0, 190.0, 56.0).end(),
        place("stopped", 520.0, 48.0, 150.0, 56.0),
    ],
    groups: &[Group {
        name: "WORKING",
        rect: Rect {
            x: 80.0,
            y: 148.0,
            w: 1200.0,
            h: 94.0,
        },
        members: &["read", "plan", "plan_ready", "build", "test", "pr"],
        out: true,
    }],
    starts: &[
        ("read", Pt { x: 44.0, y: 194.0 }),
        ("plan", Pt { x: 312.0, y: 126.0 }),
        ("waits", Pt { x: 215.0, y: 468.0 }),
    ],
    routes: &[
        Route {
            from: "plan",
            to: "pr",
            points: &[
                Pt { x: 358.0, y: 222.0 },
                Pt { x: 358.0, y: 236.0 },
                Pt { x: 508.0, y: 236.0 },
                Pt { x: 508.0, y: 294.0 },
                Pt {
                    x: 1186.0,
                    y: 294.0,
                },
                Pt {
                    x: 1186.0,
                    y: 222.0,
                },
            ],
        },
        Route {
            from: "plan_ready",
            to: "pr",
            points: &[
                Pt { x: 526.0, y: 222.0 },
                Pt { x: 526.0, y: 276.0 },
                Pt {
                    x: 1174.0,
                    y: 276.0,
                },
                Pt {
                    x: 1174.0,
                    y: 222.0,
                },
            ],
        },
        Route {
            from: "build",
            to: "pr",
            points: &[
                Pt { x: 685.0, y: 222.0 },
                Pt { x: 685.0, y: 240.0 },
                Pt {
                    x: 1144.0,
                    y: 240.0,
                },
                Pt {
                    x: 1144.0,
                    y: 222.0,
                },
            ],
        },
        Route {
            from: "pr",
            to: "build",
            points: &[
                Pt {
                    x: 1160.0,
                    y: 222.0,
                },
                Pt {
                    x: 1160.0,
                    y: 258.0,
                },
                Pt { x: 670.0, y: 258.0 },
                Pt { x: 670.0, y: 222.0 },
            ],
        },
        Route {
            from: "pr",
            to: "over",
            points: &[
                Pt {
                    x: 1200.0,
                    y: 222.0,
                },
                Pt {
                    x: 1200.0,
                    y: 310.0,
                },
                Pt { x: 615.0, y: 310.0 },
                Pt { x: 615.0, y: 450.0 },
            ],
        },
        Route {
            from: "waits",
            to: "not_yours",
            points: &[
                Pt { x: 330.0, y: 496.0 },
                Pt { x: 330.0, y: 514.0 },
                Pt { x: 140.0, y: 514.0 },
                Pt { x: 140.0, y: 376.0 },
            ],
        },
        Route {
            from: "not_yours",
            to: "plan",
            points: &[
                Pt { x: 240.0, y: 348.0 },
                Pt { x: 278.0, y: 348.0 },
                Pt { x: 278.0, y: 222.0 },
            ],
        },
        Route {
            from: "not_yours",
            to: "pr",
            points: &[
                Pt { x: 70.0, y: 348.0 },
                Pt { x: 16.0, y: 348.0 },
                Pt { x: 16.0, y: 18.0 },
                Pt { x: 1200.0, y: 18.0 },
                Pt {
                    x: 1200.0,
                    y: 166.0,
                },
            ],
        },
        Route {
            from: "read",
            to: "stopped",
            points: &[
                Pt { x: 164.0, y: 166.0 },
                Pt { x: 164.0, y: 88.0 },
                Pt { x: 520.0, y: 88.0 },
            ],
        },
        Route {
            from: "stopped",
            to: "read",
            points: &[
                Pt { x: 520.0, y: 68.0 },
                Pt { x: 122.0, y: 68.0 },
                Pt { x: 122.0, y: 166.0 },
            ],
        },
        Route {
            from: "plan",
            to: "stopped",
            points: &[
                Pt { x: 270.0, y: 166.0 },
                Pt { x: 270.0, y: 112.0 },
                Pt { x: 545.0, y: 112.0 },
                Pt { x: 545.0, y: 104.0 },
            ],
        },
        Route {
            from: "test",
            to: "stopped",
            points: &[
                Pt { x: 836.0, y: 166.0 },
                Pt { x: 836.0, y: 76.0 },
                Pt { x: 670.0, y: 76.0 },
            ],
        },
        Route {
            from: "pr",
            to: "finishing",
            points: &[
                Pt {
                    x: 1214.0,
                    y: 222.0,
                },
                Pt {
                    x: 1214.0,
                    y: 326.0,
                },
                Pt {
                    x: 1035.0,
                    y: 326.0,
                },
                Pt {
                    x: 1035.0,
                    y: 330.0,
                },
            ],
        },
        Route {
            from: "pr",
            to: "done",
            points: &[
                Pt {
                    x: 1245.0,
                    y: 222.0,
                },
                Pt {
                    x: 1245.0,
                    y: 450.0,
                },
            ],
        },
        Route {
            from: "finishing",
            to: "done",
            points: &[
                Pt {
                    x: 1110.0,
                    y: 358.0,
                },
                Pt {
                    x: 1210.0,
                    y: 358.0,
                },
                Pt {
                    x: 1210.0,
                    y: 450.0,
                },
            ],
        },
        Route {
            from: "finishing",
            to: "over",
            points: &[
                Pt {
                    x: 1000.0,
                    y: 330.0,
                },
                Pt {
                    x: 1000.0,
                    y: 326.0,
                },
                Pt { x: 645.0, y: 326.0 },
                Pt { x: 645.0, y: 450.0 },
            ],
        },
        Route {
            from: "local",
            to: "over",
            points: &[
                Pt { x: 740.0, y: 358.0 },
                Pt { x: 675.0, y: 358.0 },
                Pt { x: 675.0, y: 450.0 },
            ],
        },
        Route {
            from: "over",
            to: "done",
            points: &[
                Pt { x: 640.0, y: 506.0 },
                Pt { x: 640.0, y: 650.0 },
                Pt {
                    x: 1235.0,
                    y: 650.0,
                },
                Pt {
                    x: 1235.0,
                    y: 506.0,
                },
            ],
        },
        Route {
            from: "done",
            to: "plan",
            points: &[
                Pt {
                    x: 1260.0,
                    y: 506.0,
                },
                Pt {
                    x: 1260.0,
                    y: 676.0,
                },
                Pt { x: 498.0, y: 676.0 },
                Pt { x: 498.0, y: 250.0 },
                Pt { x: 346.0, y: 250.0 },
                Pt { x: 346.0, y: 222.0 },
            ],
        },
        Route {
            from: "your_call",
            to: "done",
            points: &[
                Pt {
                    x: 1000.0,
                    y: 588.0,
                },
                Pt {
                    x: 1160.0,
                    y: 588.0,
                },
                Pt {
                    x: 1160.0,
                    y: 506.0,
                },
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
            from: "not_yours",
            to: "plan",
            sign: -1,
        },
        Side {
            from: "waits",
            to: "plan",
            sign: 1,
        },
        Side {
            from: "stopped",
            to: "read",
            sign: -1,
        },
        Side {
            from: "read",
            to: "stopped",
            sign: -1,
        },
        Side {
            from: "plan",
            to: "stopped",
            sign: -1,
        },
        Side {
            from: "test",
            to: "stopped",
            sign: -1,
        },
        Side {
            from: "pr",
            to: "done",
            sign: -1,
        },
        Side {
            from: "local",
            to: "over",
            sign: -1,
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
            from: "finishing",
            to: "local",
            words: "by hand",
        },
        Say {
            from: "local",
            to: "moving_jira",
            words: "worked",
        },
        Say {
            from: "local",
            to: "over",
            words: "late",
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
        Say {
            from: "moving_jira",
            to: "your_call",
            words: "no way",
        },
        Say {
            from: "your_call",
            to: "moving_jira",
            words: "way again",
        },
        Say {
            from: "your_call",
            to: "done",
            words: "moved",
        },
    ],
    view: Rect {
        x: 0.0,
        y: 0.0,
        w: 1310.0,
        h: 720.0,
    },
};

#[cfg(test)]
#[path = "tests/part.rs"]
mod tests;
