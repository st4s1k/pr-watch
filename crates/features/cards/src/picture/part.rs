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
        Some((self.build_map(reg, &mut review)?.svg(), Map::rules()))
    }

    pub fn scene(&self, reg: &Registry) -> Option<Value> {
        let mut review = None;
        Some(self.build_map(reg, &mut review)?.scene())
    }

    fn build_map<'a>(
        &self,
        reg: &'a Registry,
        review: &'a mut Option<prw_core::table::TableDef>,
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
                let table = review.insert(Reviewed::table());
                Map::from_config("review", "A reviewed PR's states", table, self.layout())
            }
        })
    }
}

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
        rect: (230.0, 658.0, 760.0, 306.0),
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
        Side {
            from: Pr::Fixing.id(),
            to: Pr::WaitsForGitHub.id(),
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
    view: (10.0, 602.0, 1064.0, 702.0),
};

const PR_ROUTES: &[Route] = &[
    Route {
        from: Pr::Draft.id(),
        to: Pr::WaitsForGitHub.id(),
        points: &[
            (110.0, 691.0),
            (110.0, 630.0),
            (940.0, 630.0),
            (940.0, 698.0),
        ],
    },
    Route {
        from: Pr::InReview.id(),
        to: Pr::WaitsForGitHub.id(),
        points: &[
            (410.0, 698.0),
            (410.0, 666.0),
            (890.0, 666.0),
            (890.0, 698.0),
        ],
    },
    Route {
        from: Pr::WaitsForGitHub.id(),
        to: Pr::InReview.id(),
        points: &[
            (910.0, 698.0),
            (910.0, 646.0),
            (350.0, 646.0),
            (350.0, 698.0),
        ],
    },
    Route {
        from: Pr::Staged.id(),
        to: Pr::InReview.id(),
        points: &[
            (590.0, 848.0),
            (590.0, 770.0),
            (425.0, 770.0),
            (425.0, 754.0),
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
            (836.0, 904.0),
            (836.0, 958.0),
            (248.0, 958.0),
            (248.0, 748.0),
            (260.0, 748.0),
        ],
    },
    Route {
        from: Pr::WaitsForGitHub.id(),
        to: Pr::Merging.id(),
        points: &[
            (960.0, 726.0),
            (1030.0, 726.0),
            (1030.0, 1146.0),
            (960.0, 1146.0),
        ],
    },
    Route {
        from: Pr::Reworking.id(),
        to: Pr::Pushing.id(),
        points: &[
            (200.0, 1018.0),
            (240.0, 1018.0),
            (240.0, 893.0),
            (260.0, 893.0),
        ],
    },
    Route {
        from: Pr::Fixing.id(),
        to: Pr::Pushing.id(),
        points: &[
            (550.0, 761.0),
            (550.0, 822.0),
            (434.0, 822.0),
            (434.0, 848.0),
        ],
    },
    Route {
        from: Pr::Pushing.id(),
        to: Pr::WaitsForGitHub.id(),
        points: &[
            (410.0, 848.0),
            (410.0, 782.0),
            (446.0, 782.0),
            (446.0, 680.0),
            (850.0, 680.0),
            (850.0, 698.0),
        ],
    },
    Route {
        from: Pr::InReview.id(),
        to: Pr::Held.id(),
        points: &[
            (260.0, 738.0),
            (216.0, 738.0),
            (216.0, 856.0),
            (200.0, 856.0),
        ],
    },
    Route {
        from: Pr::WaitsForGitHub.id(),
        to: Pr::Held.id(),
        points: &[
            (952.0, 698.0),
            (952.0, 608.0),
            (14.0, 608.0),
            (14.0, 876.0),
            (20.0, 876.0),
        ],
    },
    Route {
        from: Pr::Pushing.id(),
        to: Pr::Fixing.id(),
        points: &[
            (422.0, 848.0),
            (422.0, 796.0),
            (530.0, 796.0),
            (530.0, 761.0),
        ],
    },
    Route {
        from: Pr::Pushing.id(),
        to: Pr::Staged.id(),
        points: &[
            (380.0, 904.0),
            (380.0, 922.0),
            (540.0, 922.0),
            (540.0, 904.0),
        ],
    },
    Route {
        from: Pr::Pushing.id(),
        to: Pr::YourCall.id(),
        points: &[
            (300.0, 904.0),
            (300.0, 950.0),
            (810.0, 950.0),
            (810.0, 904.0),
        ],
    },
    Route {
        from: Pr::Reworking.id(),
        to: Pr::YourCall.id(),
        points: &[
            (110.0, 1061.0),
            (110.0, 1088.0),
            (1008.0, 1088.0),
            (1008.0, 880.0),
            (960.0, 880.0),
        ],
    },
    Route {
        from: Pr::Staged.id(),
        to: Pr::Pushing.id(),
        points: &[
            (580.0, 904.0),
            (580.0, 940.0),
            (340.0, 940.0),
            (340.0, 904.0),
        ],
    },
    Route {
        from: Pr::Fixing.id(),
        to: Pr::YourCall.id(),
        points: &[
            (686.0, 761.0),
            (686.0, 774.0),
            (724.0, 774.0),
            (724.0, 862.0),
            (780.0, 862.0),
        ],
    },
    Route {
        from: Pr::YourCall.id(),
        to: Pr::Fixing.id(),
        points: &[
            (780.0, 890.0),
            (712.0, 890.0),
            (712.0, 782.0),
            (672.0, 782.0),
            (672.0, 761.0),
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
        rect: (80.0, 148.0, 1200.0, 94.0),
        members: &["read", "plan", "plan_ready", "build", "test", "pr"],
        out: true,
    }],
    starts: &[
        ("read", (44.0, 194.0)),
        ("plan", (312.0, 126.0)),
        ("waits", (215.0, 468.0)),
    ],
    routes: &[
        Route {
            from: "plan",
            to: "pr",
            points: &[
                (358.0, 222.0),
                (358.0, 236.0),
                (508.0, 236.0),
                (508.0, 294.0),
                (1186.0, 294.0),
                (1186.0, 222.0),
            ],
        },
        Route {
            from: "plan_ready",
            to: "pr",
            points: &[
                (526.0, 222.0),
                (526.0, 276.0),
                (1174.0, 276.0),
                (1174.0, 222.0),
            ],
        },
        Route {
            from: "build",
            to: "pr",
            points: &[
                (685.0, 222.0),
                (685.0, 240.0),
                (1144.0, 240.0),
                (1144.0, 222.0),
            ],
        },
        Route {
            from: "pr",
            to: "build",
            points: &[
                (1160.0, 222.0),
                (1160.0, 258.0),
                (670.0, 258.0),
                (670.0, 222.0),
            ],
        },
        Route {
            from: "pr",
            to: "over",
            points: &[
                (1200.0, 222.0),
                (1200.0, 310.0),
                (615.0, 310.0),
                (615.0, 450.0),
            ],
        },
        Route {
            from: "waits",
            to: "not_yours",
            points: &[
                (330.0, 496.0),
                (330.0, 514.0),
                (140.0, 514.0),
                (140.0, 376.0),
            ],
        },
        Route {
            from: "not_yours",
            to: "plan",
            points: &[(240.0, 348.0), (278.0, 348.0), (278.0, 222.0)],
        },
        Route {
            from: "not_yours",
            to: "pr",
            points: &[
                (70.0, 348.0),
                (16.0, 348.0),
                (16.0, 18.0),
                (1200.0, 18.0),
                (1200.0, 166.0),
            ],
        },
        Route {
            from: "read",
            to: "stopped",
            points: &[(164.0, 166.0), (164.0, 88.0), (520.0, 88.0)],
        },
        Route {
            from: "stopped",
            to: "read",
            points: &[(520.0, 68.0), (122.0, 68.0), (122.0, 166.0)],
        },
        Route {
            from: "plan",
            to: "stopped",
            points: &[
                (270.0, 166.0),
                (270.0, 112.0),
                (545.0, 112.0),
                (545.0, 104.0),
            ],
        },
        Route {
            from: "test",
            to: "stopped",
            points: &[(836.0, 166.0), (836.0, 76.0), (670.0, 76.0)],
        },
        Route {
            from: "pr",
            to: "finishing",
            points: &[
                (1214.0, 222.0),
                (1214.0, 326.0),
                (1035.0, 326.0),
                (1035.0, 330.0),
            ],
        },
        Route {
            from: "pr",
            to: "done",
            points: &[(1245.0, 222.0), (1245.0, 450.0)],
        },
        Route {
            from: "finishing",
            to: "done",
            points: &[(1110.0, 358.0), (1210.0, 358.0), (1210.0, 450.0)],
        },
        Route {
            from: "finishing",
            to: "over",
            points: &[
                (1000.0, 330.0),
                (1000.0, 326.0),
                (645.0, 326.0),
                (645.0, 450.0),
            ],
        },
        Route {
            from: "local",
            to: "over",
            points: &[(740.0, 358.0), (675.0, 358.0), (675.0, 450.0)],
        },
        Route {
            from: "over",
            to: "done",
            points: &[
                (640.0, 506.0),
                (640.0, 650.0),
                (1235.0, 650.0),
                (1235.0, 506.0),
            ],
        },
        Route {
            from: "done",
            to: "plan",
            points: &[
                (1260.0, 506.0),
                (1260.0, 676.0),
                (498.0, 676.0),
                (498.0, 250.0),
                (346.0, 250.0),
                (346.0, 222.0),
            ],
        },
        Route {
            from: "your_call",
            to: "done",
            points: &[(1000.0, 588.0), (1160.0, 588.0), (1160.0, 506.0)],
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
    view: (0.0, 0.0, 1310.0, 720.0),
};

#[cfg(test)]
#[path = "tests/part.rs"]
mod tests;
