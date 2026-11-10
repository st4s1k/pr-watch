//! The hand-drawn routes of a PR's arrows: where a straight line would run across a box, the points it bends at.
use prw_pr::pr::Pr;

use super::layout::Route;

pub const ROUTES: &[Route] = &[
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
        from: Pr::BehindMain.id(),
        to: Pr::Held.id(),
        points: &[
            (300.0, 1068.0),
            (300.0, 1076.0),
            (245.0, 1076.0),
            (245.0, 896.0),
            (200.0, 896.0),
        ],
    },
    Route {
        from: Pr::ConflictsWithMain.id(),
        to: Pr::Held.id(),
        points: &[
            (600.0, 1068.0),
            (600.0, 1092.0),
            (251.0, 1092.0),
            (251.0, 862.0),
            (200.0, 862.0),
        ],
    },
    Route {
        from: Pr::CheckFailing.id(),
        to: Pr::Held.id(),
        points: &[
            (900.0, 1068.0),
            (900.0, 1104.0),
            (257.0, 1104.0),
            (257.0, 852.0),
            (200.0, 852.0),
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
