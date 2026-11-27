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
        seen.push((k.to_string(), s.to_string(), g))
    });
    assert!(seen.is_empty());

    let next = reviews_with("api#1", "ended", 1_005);
    lag.record(&next, 1_006, |k, s, g| {
        seen.push((k.to_string(), s.to_string(), g))
    });
    lag.record(&next, 1_010, |k, s, g| {
        seen.push((k.to_string(), s.to_string(), g))
    });
    assert_eq!(seen, vec![("api#1".into(), "ended".into(), 1)]);
}
