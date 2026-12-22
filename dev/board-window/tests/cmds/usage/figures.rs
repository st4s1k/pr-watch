use prw_dev::cmds::usage::figures::Figures;

#[test]
fn the_week_reset_drops_its_day_number_whatever_it_is() {
    let reset = |text: &str| {
        Figures {
            week_resets: text.into(),
            ..Figures::default()
        }
        .reset()
    };
    assert_eq!(reset("Mon 02 07:00"), "Mon 07:00");
    assert_eq!(reset("Mon 12 08:00"), "Mon 08:00");
    assert_eq!(reset("Tue 31 07:00"), "Tue 07:00");
    assert_eq!(reset("Mon 07:00"), "Mon 07:00");
    assert_eq!(reset(""), "");
}

#[test]
fn the_plan_shows_by_its_name() {
    assert_eq!(Figures::shown("ultra"), "Ultra");
}

fn live() -> Figures {
    Figures {
        window: Some(37.0),
        window_resets: "16:00".into(),
        week: 41.0,
        week_resets: "Mon 02 07:00".into(),
        week_used: Some(41.3),
        calendar: Some(50.0),
        pace: "8.7 % to spare".into(),
        opens: "Sun 20:00".into(),
        left_a_day: Some(12.0),
        ..Figures::default()
    }
}

#[test]
fn second_line_says_each_source() {
    assert_eq!(
        live().second(),
        "  37 % of this 5 h window (resets 16:00) · 41 % of the week (resets Mon 02 07:00), 12 % a day left to spend; \
         calendar 50.0 %, 8.7 % to spare, no pause from Sun 20:00, \
         41.3 % with this Mac's use since it reached 41 % (live, from Anthropic)"
    );
    let anchored = Figures {
        estimated: true,
        window: None,
        read_at: "Tue 10:00".into(),
        week_used: None,
        ..live()
    };
    assert_eq!(
        anchored.second(),
        "  the 5 h window of the last reading has ended · ≈ 41 % of the week (resets Mon 02 07:00), 12 % a day left to spend; \
         calendar 50.0 %, 8.7 % to spare, no pause from Sun 20:00 (from the reading of Tue 10:00 on)"
    );
    let estimate = Figures {
        read_at: String::new(),
        free: true,
        opens: String::new(),
        back: "Thu 14:20".into(),
        ..anchored
    };
    assert_eq!(
        estimate.second(),
        "  no 5 h window open · ≈ 41 % of the week (resets Mon 02 07:00), 12 % a day left to spend; \
         calendar 50.0 %, 8.7 % to spare, on pace again about Thu 14:20, no pause now (the week's last 12 h)"
    );
    let none_open = Figures {
        window_resets: "none open".into(),
        window: Some(0.0),
        ..live()
    };
    assert!(none_open
        .second()
        .starts_with("  0 % of this 5 h window (none open) · 41 % of the week"));
    let no_window = Figures {
        window: None,
        window_resets: String::new(),
        ..live()
    };
    assert!(no_window.second().starts_with("  41 % of the week"));
}
