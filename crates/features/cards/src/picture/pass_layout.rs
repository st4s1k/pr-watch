//! Where a review pass is drawn: Queued, Running, Paused and Ended in a row. Start, pause, resume and "stop, drop" are
//! short straight arrows between next-door boxes; drop goes over the top, "done, stop, hung" under the row, and
//! "again" under that, wider. A new pass state is one line here, with its place.
use super::layout::{place, Layout, Route};

pub static PASS: Layout = Layout {
    boxes: &[
        place("queued", 80.0, 90.0, 150.0, 56.0),
        place("running", 330.0, 90.0, 150.0, 56.0),
        place("paused", 580.0, 90.0, 150.0, 56.0),
        place("ended", 830.0, 90.0, 150.0, 56.0).end(),
    ],
    groups: &[],
    starts: &[("queued", (20.0, 118.0))],
    routes: &[
        Route {
            from: "queued",
            to: "ended",
            points: &[(155.0, 90.0), (155.0, 50.0), (905.0, 50.0), (905.0, 90.0)],
        },
        Route {
            from: "running",
            to: "ended",
            points: &[
                (405.0, 146.0),
                (405.0, 196.0),
                (880.0, 196.0),
                (880.0, 146.0),
            ],
        },
        Route {
            from: "ended",
            to: "running",
            points: &[
                (950.0, 146.0),
                (950.0, 250.0),
                (355.0, 250.0),
                (355.0, 146.0),
            ],
        },
    ],
    sides: &[],
    lands: &[],
    says: &[],
    view: (0.0, 0.0, 1030.0, 290.0),
};
