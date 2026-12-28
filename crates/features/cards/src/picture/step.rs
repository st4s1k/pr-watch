use super::geometry::{Pt, Rect};
use super::layout::{place, Group, Layout, Route, Say, Side};

pub(super) struct StepPicture;

impl StepPicture {
    pub(super) fn layout() -> &'static Layout {
        &STEP
    }
}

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
        place("finishing", 960.0, 338.0, 150.0, 56.0),
        place("local", 740.0, 338.0, 150.0, 56.0),
        place("moving_jira", 850.0, 450.0, 150.0, 56.0),
        place("your_call", 850.0, 560.0, 150.0, 56.0),
        place("over", 540.0, 450.0, 150.0, 56.0),
        place("done", 1100.0, 450.0, 190.0, 56.0).end(),
        place("stopped", 520.0, 48.0, 150.0, 56.0),
        place("waiting_for_gate", 920.0, 48.0, 180.0, 70.0).notes(&["resumes when open"]),
    ],
    groups: &[Group {
        name: "WORKING",
        rect: Rect {
            x: 80.0,
            y: 148.0,
            w: 1200.0,
            h: 98.0,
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
                Pt { x: 508.0, y: 298.0 },
                Pt {
                    x: 1186.0,
                    y: 298.0,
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
                Pt { x: 526.0, y: 280.0 },
                Pt {
                    x: 1174.0,
                    y: 280.0,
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
                Pt { x: 685.0, y: 244.0 },
                Pt {
                    x: 1144.0,
                    y: 244.0,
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
                    y: 262.0,
                },
                Pt { x: 670.0, y: 262.0 },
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
                    y: 316.0,
                },
                Pt { x: 615.0, y: 316.0 },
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
                    y: 334.0,
                },
                Pt {
                    x: 1035.0,
                    y: 334.0,
                },
                Pt {
                    x: 1035.0,
                    y: 338.0,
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
                    y: 366.0,
                },
                Pt {
                    x: 1210.0,
                    y: 366.0,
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
                    y: 338.0,
                },
                Pt {
                    x: 1000.0,
                    y: 334.0,
                },
                Pt { x: 645.0, y: 334.0 },
                Pt { x: 645.0, y: 450.0 },
            ],
        },
        Route {
            from: "local",
            to: "over",
            points: &[
                Pt { x: 740.0, y: 366.0 },
                Pt { x: 675.0, y: 366.0 },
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
