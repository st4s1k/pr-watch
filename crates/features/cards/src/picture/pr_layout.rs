//! Where a PR's states are drawn: the hand-placed picture of the old Stages popup, kept as a table. A new state is one
//! line here, with its place.
use super::layout::{place, Group, Land, Layout, Say, Side};
use super::pr_routes::ROUTES;

const OPEN: &[&str] = &[
    "in_review",
    "fixing",
    "waits_for_github",
    "pushing",
    "staged",
    "your_call",
];

pub static PR: Layout = Layout {
    boxes: &[
        place("in_review", 260.0, 698.0, 180.0, 56.0),
        place("fixing", 520.0, 691.0, 180.0, 70.0).notes(&["fix session after 10 min"]),
        place("waits_for_github", 780.0, 698.0, 180.0, 56.0),
        place("pushing", 260.0, 848.0, 180.0, 56.0),
        place("staged", 520.0, 848.0, 180.0, 56.0),
        place("your_call", 780.0, 848.0, 180.0, 56.0),
        place("behind_main", 260.0, 998.0, 180.0, 70.0).notes(&["rebases when it is clean"]),
        place("conflicts_with_main", 520.0, 998.0, 180.0, 70.0)
            .notes(&["only if git can't replay it"]),
        place("check_failing", 780.0, 998.0, 180.0, 70.0).notes(&["only if a rerun stays red"]),
        place("draft", 20.0, 691.0, 180.0, 70.0).notes(&["mark it ready"]),
        place("held", 20.0, 841.0, 180.0, 70.0).notes(&["a person, or unpushed work"]),
        place("reworking", 20.0, 991.0, 180.0, 70.0).notes(&["your change, from the chat"]),
        place("closed", 20.0, 1221.0, 180.0, 70.0)
            .notes(&["from any state, not merged", "its jobs end"])
            .dashed(),
        place("merge_refused", 520.0, 1111.0, 180.0, 70.0).notes(&["after one more try"]),
        place("merging", 780.0, 1111.0, 180.0, 70.0).notes(&["holds for a chat change"]),
        place("merged", 780.0, 1218.0, 180.0, 70.0)
            .notes(&["from any state, on GitHub"])
            .end(),
    ],
    groups: &[Group {
        name: "OPEN",
        rect: (230.0, 658.0, 760.0, 290.0),
        members: OPEN,
        out: true,
    }],
    starts: &[],
    routes: ROUTES,
    sides: &[
        Side {
            from: "reworking",
            to: "pushing",
            sign: -1,
        },
        Side {
            from: "pushing",
            to: "in_review",
            sign: 1,
        },
        Side {
            from: "in_review",
            to: "pushing",
            sign: 1,
        },
    ],
    lands: &[
        Land {
            from: "held",
            to: "in_review",
            group: "OPEN",
        },
        Land {
            from: "behind_main",
            to: "in_review",
            group: "OPEN",
        },
        Land {
            from: "conflicts_with_main",
            to: "in_review",
            group: "OPEN",
        },
        Land {
            from: "behind_main",
            to: "your_call",
            group: "OPEN",
        },
        Land {
            from: "conflicts_with_main",
            to: "your_call",
            group: "OPEN",
        },
        Land {
            from: "your_call",
            to: "behind_main",
            group: "OPEN",
        },
        Land {
            from: "check_failing",
            to: "in_review",
            group: "OPEN",
        },
    ],
    says: &[
        Say {
            from: "draft",
            to: "in_review",
            words: "ready",
        },
        Say {
            from: "fixing",
            to: "pushing",
            words: "push",
        },
        Say {
            from: "pushing",
            to: "fixing",
            words: "",
        },
        Say {
            from: "pushing",
            to: "waits_for_github",
            words: "",
        },
        Say {
            from: "your_call",
            to: "fixing",
            words: "",
        },
        Say {
            from: "your_call",
            to: "in_review",
            words: "",
        },
        Say {
            from: "OPEN",
            to: "behind_main",
            words: "",
        },
        Say {
            from: "behind_main",
            to: "OPEN",
            words: "rebased",
        },
        Say {
            from: "conflicts_with_main",
            to: "OPEN",
            words: "solved",
        },
        Say {
            from: "staged",
            to: "in_review",
            words: "",
        },
        Say {
            from: "pushing",
            to: "your_call",
            words: "",
        },
        Say {
            from: "behind_main",
            to: "held",
            words: "",
        },
        Say {
            from: "conflicts_with_main",
            to: "held",
            words: "",
        },
        Say {
            from: "check_failing",
            to: "held",
            words: "",
        },
        Say {
            from: "OPEN",
            to: "held",
            words: "",
        },
        Say {
            from: "held",
            to: "OPEN",
            words: "",
        },
    ],
    view: (10.0, 612.0, 1064.0, 692.0),
};
