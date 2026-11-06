//! Where a ticket's steps are drawn, Reading to Done: the ticket's own map. A new step is one line here, with its place.
use super::layout::{place, Group, Layout, Route, Say, Side};

pub static STEP: Layout = Layout {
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
        place("over", 600.0, 330.0, 150.0, 56.0),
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
                (675.0, 420.0),
                (675.0, 386.0),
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
    ],
    lands: &[],
    says: &[
        Say {
            from: "finishing",
            to: "done",
            words: "delivered",
        },
        Say {
            from: "over",
            to: "done",
            words: "finished late",
        },
    ],
    view: (0.0, 0.0, 1290.0, 430.0),
};
