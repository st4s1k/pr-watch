use super::*;

fn berlin() -> TimeZone {
    TimeZone::get("Europe/Berlin").unwrap()
}

const WORK: Workday = Workday {
    day: 10.0,
    weekend: 5.0,
    end: 18.0,
};

/// The day piece of Tue 2026-11-10 07:00, from `y0` at 5 % a day
fn tuesday_piece(tz: &TimeZone, y0: f64) -> Piece {
    Piece::new(
        crate::clock::Clock::iso("2026-11-10T07:00:00", tz).unwrap(),
        None,
        y0,
        5.0 / 86400.0,
        10.0,
    )
}

#[test]
fn a_piece_made_at_midnight_does_not_hide_the_next_morning() {
    let tz = berlin();
    let at = |t: &str| crate::clock::Clock::iso(t, &tz).unwrap();
    let (reset, g) = (at("2026-07-20T07:00:00"), Gate::default());
    let morning = Piece::new(at("2026-07-14T07:00:00"), None, 5.0, 0.0001, 1.0);
    let night = Piece::new(at("2026-07-15T00:05:00"), Some(0), 6.0, 0.0001, 2.0);
    let work = Workday {
        day: 2.0,
        weekend: 2.0,
        end: 18.0,
    };
    let made = Piece::update(
        &g,
        &[morning, night],
        &vec![],
        &vec![],
        at("2026-07-15T07:30:00"),
        reset,
        work,
        &tz,
    );
    assert_eq!(made.len(), 3, "Tuesday's 07:00 piece is added");
    assert_eq!(made[2].at, at("2026-07-15T07:00:00"));
    let line = Piece::line_for(&made[..2], reset, &tz);
    let Track::Line(l) = line(at("2026-07-15T03:00:00")) else {
        panic!("a line")
    };
    assert_eq!(
        l.end,
        Some(at("2026-07-15T07:00:00")),
        "the night piece ends at the day's start"
    );
}

#[test]
fn a_first_piece_mid_day_starts_at_the_look_from_the_builds_use_then() {
    let tz = berlin();
    let at = |t: &str| crate::clock::Clock::iso(t, &tz).unwrap();
    let (reset, now, g) = (
        at("2026-11-16T07:00:00"),
        at("2026-11-09T10:14:00"),
        Gate::default(),
    );
    let walk: Walk = vec![
        (at("2026-11-09T07:30:00"), 0.6),
        (at("2026-11-09T09:00:00"), 1.3),
    ];
    let work = Workday {
        day: 12.0,
        weekend: 6.0,
        end: 18.0,
    };
    let made = Piece::update(&g, &[], &walk, &walk, now, reset, work, &tz);
    assert_eq!(
        made[0].at, now,
        "the line starts at the look, not the day's start"
    );
    assert!(
        (made[0].y0 - 1.3).abs() < 1e-9,
        "from what the builds used by then, got {}",
        made[0].y0
    );
    // Mon 10:14: Mon to Fri = 5 × 12, Sat and Sun = 2 × 6 kept; the rest of the week over the time to the reset
    let target = (100.0 - 1.3 - 72.0) / Track::secs(reset - now);
    assert!(
        (made[0].per_sec - target).abs() < 1e-12,
        "the slope is the target, got {}",
        made[0].per_sec
    );
}

#[test]
fn an_overrun_starts_the_line_at_the_builds_use() {
    let tz = berlin();
    let at = |t: &str| crate::clock::Clock::iso(t, &tz).unwrap();
    let (reset, now, g) = (
        at("2026-11-16T07:00:00"),
        at("2026-11-10T13:01:00"),
        Gate::default(),
    );
    let saved = vec![tuesday_piece(&tz, 1.3 - 5.0 * 361.0 / 1440.0)]; // the line is 1.3 % at 13:01
    let (walk, week): (Walk, Walk) = (vec![(now, 3.2)], vec![(now, 27.6)]);
    let made = Piece::update(&g, &saved, &walk, &week, now, reset, WORK, &tz);
    let last = made.last().unwrap();
    assert_eq!((last.at, last.y0, last.is_overrun()), (now, 3.2, true));
    // kept 4 × 10 + 2 × 5 = 50, room 100 - 27.6 - 50 = 22.4 over 5.75 days
    assert!((last.per_sec - 22.4 / Track::secs(reset - now)).abs() < 1e-12);
    let track = Piece::line_for(&made, reset, &tz)(now);
    let back = track.gate(3.2, 27.6, now, reset, 0.4, 50.0).back.unwrap();
    assert!(
        back < now + 3 * HOUR,
        "the next build waits under 3 h, back at +{} min",
        (back - now) / 60_000
    );
}

#[test]
fn ten_looks_while_a_build_spends_leave_one_overrun_piece() {
    let tz = berlin();
    let at = |t: &str| crate::clock::Clock::iso(t, &tz).unwrap();
    let (reset, start, g) = (
        at("2026-11-16T07:00:00"),
        at("2026-11-10T13:01:00"),
        Gate::default(),
    );
    let mut made = vec![tuesday_piece(&tz, 1.3 - 5.0 * 361.0 / 1440.0)];
    for i in 0..10 {
        let now = start + i * 6 * 60_000;
        let (walk, week): (Walk, Walk) = (
            vec![(now, 3.2 + 0.05 * i as f64)],
            vec![(now, 27.6 + 0.05 * i as f64)],
        );
        made = Piece::update(&g, &made, &walk, &week, now, reset, WORK, &tz);
    }
    let overruns: Vec<&Piece> = made.iter().filter(|p| p.is_overrun()).collect();
    assert_eq!(
        overruns.len(),
        1,
        "each look replaces the last overrun piece"
    );
    assert_eq!(overruns[0].at, start + 9 * 6 * 60_000, "at the tenth look");
    assert_eq!(made.len(), 2, "the day's piece and the overrun piece");
}

#[test]
fn a_pace_piece_comes_once_an_hour_and_eases_to_the_target() {
    let tz = berlin();
    let at = |t: &str| crate::clock::Clock::iso(t, &tz).unwrap();
    let (reset, g) = (at("2026-11-16T07:00:00"), Gate::default());
    let saved = vec![tuesday_piece(&tz, 0.0)];
    let (half, hour) = (at("2026-11-10T07:30:00"), at("2026-11-10T08:00:00"));
    let (walk, week): (Walk, Walk) = (vec![], vec![]);
    assert_eq!(
        Piece::update(&g, &saved, &walk, &week, half, reset, WORK, &tz).len(),
        1,
        "30 min after the last piece: nothing"
    );
    let made = Piece::update(&g, &saved, &walk, &week, hour, reset, WORK, &tz);
    assert_eq!(made.len(), 2);
    // kept 4 × 10 + 2 × 5 = 50, so the room is 50 over the time to the reset
    let (before, target) = (saved[0].per_sec, 50.0 / Track::secs(reset - hour));
    assert!(
        (made[1].per_sec - (before + (target - before) / 3.0)).abs() < 1e-12,
        "a third of the way, got {}",
        made[1].per_sec
    );
    assert!(!made[1].is_overrun());
}

#[test]
fn the_rate_from_now_runs_through_the_use_at_its_set_time_and_starts_anew_when_the_rate_changes() {
    let tz = berlin();
    let at = |t: &str| crate::clock::Clock::iso(t, &tz).unwrap();
    let (t0, t1) = (at("2026-11-10T09:00:00"), at("2026-11-11T09:00:00"));
    let made = Piece::from_now(&[], 8.0, 20.0, t0);
    assert_eq!(made.len(), 1);
    let (Track::Line(l), Track::Line(day)) =
        (Piece::rate_line(&made)(t0), Piece::rate_line(&made)(t1))
    else {
        panic!("a line")
    };
    assert_eq!(l.at(t0), 20.0, "through the builds' use then");
    assert!((day.at(t1) - 28.0).abs() < 1e-9, "8 % a day on");
    assert!(
        25.0 < day.at(t1) && 30.0 > day.at(t1),
        "a use of 25 % is under the line a day on, 30 % over"
    );
    assert_eq!(
        Piece::from_now(&made, 8.0, 31.0, t1).len(),
        1,
        "the same rate keeps its piece"
    );
    let again = Piece::from_now(&made, 3.0, 31.0, t1);
    assert_eq!(again.len(), 2, "a new rate starts a new piece");
    assert_eq!((again[1].at, again[1].y0), (t1, 31.0));
}
