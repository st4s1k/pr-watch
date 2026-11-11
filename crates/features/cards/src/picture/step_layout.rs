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
            points: &[(1090.0, 134.0), (1090.0, 248.0), (1050.0, 248.0)],
        },
        Route {
            from: "finishing",
            to: "over",
            points: &[
                (920.0, 276.0),
                (920.0, 300.0),
                (720.0, 300.0),
                (720.0, 330.0),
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
