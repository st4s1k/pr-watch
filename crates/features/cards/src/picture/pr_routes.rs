//! The hand-drawn routes of a PR's arrows: where a straight line would run across a box, the points it bends at.
use super::layout::Route;

pub const ROUTES: &[Route] = &[
    Route {
        from: "draft",
        to: "waits_for_github",
        points: &[
            (110.0, 691.0),
            (110.0, 634.0),
            (940.0, 634.0),
            (940.0, 698.0),
        ],
    },
    Route {
        from: "in_review",
        to: "waits_for_github",
        points: &[
            (350.0, 698.0),
            (350.0, 676.0),
            (870.0, 676.0),
            (870.0, 696.0),
        ],
    },
    Route {
        from: "waits_for_github",
        to: "in_review",
        points: &[
            (910.0, 698.0),
            (910.0, 650.0),
            (410.0, 650.0),
            (410.0, 696.0),
        ],
    },
    Route {
        from: "fixing",
        to: "waits_for_github",
        points: &[
            (640.0, 761.0),
            (640.0, 786.0),
            (870.0, 786.0),
            (870.0, 754.0),
        ],
    },
    Route {
        from: "in_review",
        to: "pushing",
        points: &[
            (260.0, 728.0),
            (240.0, 728.0),
            (240.0, 872.0),
            (260.0, 872.0),
        ],
    },
    Route {
        from: "staged",
        to: "in_review",
        points: &[
            (600.0, 848.0),
            (600.0, 780.0),
            (312.0, 780.0),
            (312.0, 756.0),
        ],
    },
    Route {
        from: "your_call",
        to: "in_review",
        points: &[
            (830.0, 848.0),
            (830.0, 826.0),
            (280.0, 826.0),
            (280.0, 756.0),
        ],
    },
    Route {
        from: "waits_for_github",
        to: "merging",
        points: &[
            (960.0, 726.0),
            (1030.0, 726.0),
            (1030.0, 1146.0),
            (962.0, 1146.0),
        ],
    },
    Route {
        from: "reworking",
        to: "pushing",
        points: &[
            (200.0, 1018.0),
            (238.0, 1018.0),
            (238.0, 893.0),
            (260.0, 893.0),
        ],
    },
    Route {
        from: "fixing",
        to: "pushing",
        points: &[
            (560.0, 761.0),
            (560.0, 828.0),
            (410.0, 828.0),
            (410.0, 848.0),
        ],
    },
    Route {
        from: "pushing",
        to: "waits_for_github",
        points: &[
            (380.0, 848.0),
            (380.0, 812.0),
            (930.0, 812.0),
            (930.0, 754.0),
        ],
    },
    Route {
        from: "pushing",
        to: "fixing",
        points: &[
            (266.0, 848.0),
            (266.0, 794.0),
            (530.0, 794.0),
            (530.0, 761.0),
        ],
    },
    Route {
        from: "behind_main",
        to: "held",
        points: &[
            (300.0, 1068.0),
            (300.0, 1076.0),
            (245.0, 1076.0),
            (245.0, 896.0),
            (200.0, 896.0),
        ],
    },
    Route {
        from: "conflicts_with_main",
        to: "held",
        points: &[
            (600.0, 1068.0),
            (600.0, 1092.0),
            (251.0, 1092.0),
            (251.0, 862.0),
            (200.0, 862.0),
        ],
    },
    Route {
        from: "check_failing",
        to: "held",
        points: &[
            (900.0, 1068.0),
            (900.0, 1104.0),
            (257.0, 1104.0),
            (257.0, 852.0),
            (200.0, 852.0),
        ],
    },
    Route {
        from: "pushing",
        to: "staged",
        points: &[
            (330.0, 904.0),
            (330.0, 926.0),
            (610.0, 926.0),
            (610.0, 904.0),
        ],
    },
    Route {
        from: "pushing",
        to: "your_call",
        points: &[
            (400.0, 904.0),
            (400.0, 980.0),
            (850.0, 980.0),
            (850.0, 904.0),
        ],
    },
    Route {
        from: "reworking",
        to: "your_call",
        points: &[
            (110.0, 1061.0),
            (110.0, 1189.0),
            (1005.0, 1189.0),
            (1005.0, 880.0),
            (960.0, 880.0),
        ],
    },
    Route {
        from: "staged",
        to: "pushing",
        points: &[
            (540.0, 904.0),
            (540.0, 960.0),
            (300.0, 960.0),
            (300.0, 904.0),
        ],
    },
    Route {
        from: "fixing",
        to: "your_call",
        points: &[
            (700.0, 742.0),
            (712.0, 742.0),
            (712.0, 862.0),
            (780.0, 862.0),
        ],
    },
    Route {
        from: "your_call",
        to: "fixing",
        points: &[
            (780.0, 890.0),
            (706.0, 890.0),
            (706.0, 752.0),
            (700.0, 752.0),
        ],
    },
];
