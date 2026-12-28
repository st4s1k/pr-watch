use prw_pr::pr::Pr;

use super::geometry::{Pt, Rect};
use super::layout::{place, Group, Land, Layout, Route, Say, Side};

pub(super) struct PrPicture;

impl PrPicture {
    pub(super) fn layout() -> &'static Layout {
        &PR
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
        place(Pr::WaitingForGate.id(), 260.0, 1111.0, 180.0, 70.0).notes(&["resumes when open"]),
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
            h: 311.0,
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
            Pt { x: 836.0, y: 963.0 },
            Pt { x: 248.0, y: 963.0 },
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
            Pt { x: 380.0, y: 926.0 },
            Pt { x: 540.0, y: 926.0 },
            Pt { x: 540.0, y: 904.0 },
        ],
    },
    Route {
        from: Pr::Pushing.id(),
        to: Pr::YourCall.id(),
        points: &[
            Pt { x: 300.0, y: 904.0 },
            Pt { x: 300.0, y: 955.0 },
            Pt { x: 810.0, y: 955.0 },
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
            Pt { x: 580.0, y: 946.0 },
            Pt { x: 340.0, y: 946.0 },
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
