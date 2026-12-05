use super::*;

fn steps(rates: &[f64]) -> Vec<Point> {
    let quarter = HOUR / 4.0;
    let mut points = vec![Point { x: 0.0, y: 0.0 }];
    for rate in rates {
        let last = *points.last().unwrap();
        points.push(Point {
            x: last.x + quarter,
            y: last.y + rate / 4.0,
        });
    }
    points
}

#[test]
fn the_usual_pace_is_the_median_of_the_steps_with_use() {
    let pace = usual_pace(&steps(&[2.0, 0.0, 4.0, 8.0, 0.0]));
    assert!((pace.unwrap() - 4.0).abs() < 1e-9, "{pace:?}");
    assert_eq!(usual_pace(&steps(&[0.0, 0.0])), None, "no use, no pace");
    assert_eq!(usual_pace(&[Point { x: 0.0, y: 0.0 }]), None);
}

#[test]
fn the_last_short_step_to_now_is_left_out() {
    let mut points = steps(&[4.0, 4.0, 4.0]);
    let last = *points.last().unwrap();
    points.push(Point {
        x: last.x + HOUR / 60.0,
        y: last.y + 40.0,
    });
    let pace = usual_pace(&points).unwrap();
    assert!((pace - 4.0).abs() < 1e-9, "{pace}");
}

fn climbing(start: &Start, budget: f64) -> Zig {
    Zig::of(
        start,
        &Lines {
            pause: &|x| 10.0 + x * 0.1,
            go_on: &|x| 9.0 + x * 0.1,
            budget,
            free_from: 90.0,
        },
    )
}

fn start(held: bool, rides: bool) -> Start {
    Start {
        at: Point { x: 0.0, y: 0.0 },
        rate: HOUR,
        held,
        rides,
    }
}

#[test]
fn it_climbs_to_the_pause_line_waits_for_the_go_on_line_and_climbs_again() {
    let zig = climbing(&start(false, false), 100.0);
    let turns: Vec<Turn> = zig.turns.iter().map(|turn| turn.0).collect();
    assert_eq!(&turns[..3], [Turn::Pause, Turn::GoOn, Turn::Pause]);
    assert!((zig.turns[0].1 - 11.11).abs() < 0.1, "{:?}", zig.turns);
    assert!((zig.turns[1].1 - 21.11).abs() < 0.1, "{:?}", zig.turns);
    assert_eq!(zig.out, None, "the lines hold it under the budget");
}

#[test]
fn in_the_last_hours_nothing_holds_it_and_it_climbs_to_the_budget() {
    let zig = climbing(&start(false, false), 25.0);
    let out = zig.out.expect("the week runs out");
    assert!(out >= 90.0, "{out}");
    assert_eq!(zig.path.last().copied(), Some(Point { x: out, y: 25.0 }));
    assert!(zig.turns.iter().all(|turn| turn.1 < 90.0));
}

#[test]
fn with_the_resume_row_off_it_rides_the_pause_line_with_no_turn() {
    let zig = climbing(&start(false, true), 100.0);
    assert_eq!(zig.turns.len(), 1, "{:?}", zig.turns);
    assert_eq!(zig.turns[0].0, Turn::Pause);
    let after: Vec<&Point> = zig
        .path
        .iter()
        .filter(|p| p.x > 12.0 && p.x < 80.0)
        .collect();
    assert!(
        after
            .iter()
            .all(|p| (p.y - (10.0 + p.x * 0.1)).abs() < 1e-6),
        "{after:?}"
    );
    assert!(after.len() > 100, "{}", after.len());
}

#[test]
fn a_path_held_now_waits_until_the_go_on_line_reaches_it() {
    let held = Zig::of(
        &Start {
            at: Point { x: 0.0, y: 12.0 },
            rate: HOUR,
            held: true,
            rides: false,
        },
        &Lines {
            pause: &|x| 10.0 + x * 0.1,
            go_on: &|x| 9.0 + x * 0.1,
            budget: 100.0,
            free_from: 90.0,
        },
    );
    assert_eq!(held.turns[0].0, Turn::GoOn);
    assert!((held.turns[0].1 - 30.0).abs() < 0.1, "{:?}", held.turns);
}
