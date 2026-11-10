//! Where a PR's states are drawn: the hand-placed picture of the old Stages popup, kept as a table. A new state is one
//! line here, with its place.
use prw_pr::pr::Pr;

use super::layout::{place, Group, Land, Layout, Say, Side};
use super::pr_routes::ROUTES;

const OPEN: &[&str] = &[
    Pr::InReview.id(),
    Pr::Fixing.id(),
    Pr::WaitsForGitHub.id(),
    Pr::Pushing.id(),
    Pr::Staged.id(),
    Pr::YourCall.id(),
];

pub static PR: Layout = Layout {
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
        place(Pr::Held.id(), 20.0, 841.0, 180.0, 70.0).notes(&["a person, or unpushed work"]),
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
        members: OPEN,
        out: true,
    }],
    starts: &[],
    routes: ROUTES,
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
            from: Pr::BehindMain.id(),
            to: Pr::Held.id(),
            words: "",
        },
        Say {
            from: Pr::ConflictsWithMain.id(),
            to: Pr::Held.id(),
            words: "",
        },
        Say {
            from: Pr::CheckFailing.id(),
            to: Pr::Held.id(),
            words: "",
        },
        Say {
            from: "OPEN",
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
