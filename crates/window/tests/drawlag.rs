use prw_window::drawlag::DrawLag;
use prw_window::reviews::{Bands, PassState, ReviewBand, ReviewRow, Reviews};

fn reviews_with(key: &str, state: &str, since: i64) -> Reviews {
    Reviews {
        band: Bands {
            bands: vec![ReviewBand {
                name: "reviewing".into(),
                title: "Reviewing now".into(),
                count: 1,
                rows: vec![ReviewRow {
                    key: key.into(),
                    pass: Some(PassState {
                        state: state.into(),
                        since,
                    }),
                    ..ReviewRow::default()
                }],
                ..ReviewBand::default()
            }],
            ..Bands::default()
        },
        cover: None,
    }
}

#[test]
fn logs_once_per_change_and_skips_historical_states_on_first_load() {
    let mut lag = DrawLag::new(1_000);
    let mut seen = Vec::new();
    let old = reviews_with("api#1", "reviewing", 900);
    lag.record(&old, 1_001, |k, s, g| {
        seen.push((k.to_string(), s.to_string(), g));
    });
    assert_eq!(seen, []);

    let next = reviews_with("api#1", "ended", 1_005);
    lag.record(&next, 1_006, |k, s, g| {
        seen.push((k.to_string(), s.to_string(), g));
    });
    lag.record(&next, 1_010, |k, s, g| {
        seen.push((k.to_string(), s.to_string(), g));
    });
    assert_eq!(seen, vec![("api#1".into(), "ended".into(), 1)]);
}

type Lag = (String, String, i64);

fn lags_of(lag: &mut DrawLag, state: &str, since: i64, now: i64) -> Vec<Lag> {
    let mut seen = Vec::new();
    lag.record(&reviews_with("api#1", state, since), now, |k, s, g| {
        seen.push((k.to_string(), s.to_string(), g));
    });
    seen
}

#[test]
fn a_change_made_while_no_frame_was_drawn_is_not_a_lag() {
    let mut lag = DrawLag::new(1_000);
    lags_of(&mut lag, "ending", 900, 1_001);
    assert_eq!(lags_of(&mut lag, "ended", 1_005, 2_558), vec![]);
}

#[test]
fn a_slow_draw_on_a_watched_pane_is_still_a_lag() {
    let mut lag = DrawLag::new(1_000);
    for now in [1_001, 1_011, 1_021] {
        lags_of(&mut lag, "ending", 900, now);
    }
    assert_eq!(
        lags_of(&mut lag, "ended", 1_022, 1_031),
        vec![("api#1".into(), "ended".into(), 9)]
    );
}

#[test]
fn a_change_seen_by_frames_too_far_apart_is_not_a_lag() {
    let mut lag = DrawLag::new(1_000);
    lags_of(&mut lag, "ending", 900, 1_001);
    lags_of(&mut lag, "ending", 900, 1_019);
    assert_eq!(lags_of(&mut lag, "ended", 1_020, 1_038), vec![]);
}
