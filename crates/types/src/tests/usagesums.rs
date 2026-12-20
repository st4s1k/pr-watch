use crate::usagesums::{Moves, UsageSums};

#[test]
fn sums_handle_empty_single_point_reset_fall_and_gap() {
    assert_eq!(UsageSums::height_at(&[], 5.0), 0.0);
    assert_eq!(UsageSums::moves(&[], 0.0, 10.0), Moves::default());
    assert_eq!(UsageSums::climb(&[], 0.0, 10.0), 0.0);
    assert_eq!(UsageSums::gave_back(&[], 0.0, 10.0), 0.0);

    let one = [[10.0, 25.0]];
    assert_eq!(UsageSums::height_at(&one, 0.0), 25.0);
    assert_eq!(UsageSums::height_at(&one, 10.0), 25.0);
    assert_eq!(UsageSums::height_at(&one, 20.0), 25.0);
    assert_eq!(UsageSums::moves(&one, 0.0, 20.0), Moves::default());

    let fall = [[0.0, 10.0], [4.0, 30.0], [4.0, 5.0], [8.0, 15.0]];
    assert_eq!(UsageSums::level(&fall, 4.0, false), 30.0);
    assert_eq!(UsageSums::level(&fall, 4.0, true), 5.0);
    let m = UsageSums::moves(&fall, 0.0, 8.0);
    assert!((m.up - 30.0).abs() < 1e-9, "climbed 20 + 10 = 30: {m:?}");
    assert!((m.down - 25.0).abs() < 1e-9, "gave back 25: {m:?}");
    assert!((UsageSums::climb(&fall, 0.0, 8.0) - 30.0).abs() < 1e-9);
    assert!((UsageSums::gave_back(&fall, 0.0, 8.0) - 25.0).abs() < 1e-9);

    let gap = [[0.0, 0.0], [10.0, 20.0], [30.0, 60.0]];
    assert!((UsageSums::height_at(&gap, 5.0) - 10.0).abs() < 1e-9);
    assert!((UsageSums::height_at(&gap, 20.0) - 40.0).abs() < 1e-9);
    assert!((UsageSums::climb(&gap, 5.0, 20.0) - 30.0).abs() < 1e-9);
    assert_eq!(UsageSums::climb(&gap, 20.0, 5.0), 0.0);

    let day = 100.0 / 7.0;
    assert!((UsageSums::allowed_day(0.0, 0.0, day) - day).abs() < 1e-9);
    assert!((UsageSums::allowed_day(40.0, 50.0, 50.0 + day) - 60.0 * (day / 50.0)).abs() < 1e-9);
}
