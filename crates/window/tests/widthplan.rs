use prw_window::widthplan::{WidthInputs, WidthPlan};

#[test]
fn wide_tight_failure_waiting_and_usage_free() {
    struct Case {
        name: &'static str,
        room: f32,
        version_w: f32,
        left_text_w: Option<f32>,
        left_close_w: f32,
        queue_widths: &'static [f32],
        cli_w: Option<f32>,
        dev_w: Option<f32>,
        want: WidthPlan,
    }

    let cases = [
        Case {
            name: "wide room fits queues, cli, dev, and usage_free",
            room: 500.0,
            version_w: 50.0,
            left_text_w: None,
            left_close_w: 0.0,
            queue_widths: &[60.0, 70.0],
            cli_w: Some(40.0),
            dev_w: Some(30.0),
            want: WidthPlan {
                left_max_text: 0.0,
                queues_shown: 2,
                show_cli: true,
                show_dev: true,
                usage_free: 210.0,
            },
        },
        Case {
            name: "tight room truncates second queue and hides cli and dev",
            room: 140.0,
            version_w: 50.0,
            left_text_w: None,
            left_close_w: 0.0,
            queue_widths: &[60.0, 70.0],
            cli_w: Some(40.0),
            dev_w: Some(30.0),
            want: WidthPlan {
                left_max_text: 0.0,
                queues_shown: 1,
                show_cli: false,
                show_dev: false,
                usage_free: 14.0,
            },
        },
        Case {
            name: "failure reserves close button and gap before queues",
            room: 300.0,
            version_w: 40.0,
            left_text_w: Some(100.0),
            left_close_w: 28.0,
            queue_widths: &[80.0, 80.0],
            cli_w: Some(30.0),
            dev_w: None,
            want: WidthPlan {
                left_max_text: 224.0,
                queues_shown: 1,
                show_cli: false,
                show_dev: false,
                usage_free: 28.0,
            },
        },
        Case {
            name: "waiting has no close button reserve",
            room: 300.0,
            version_w: 40.0,
            left_text_w: Some(100.0),
            left_close_w: 0.0,
            queue_widths: &[80.0, 80.0],
            cli_w: Some(30.0),
            dev_w: None,
            want: WidthPlan {
                left_max_text: 252.0,
                queues_shown: 1,
                show_cli: true,
                show_dev: false,
                usage_free: 18.0,
            },
        },
        Case {
            name: "zero room and empty version yield zeros",
            room: 0.0,
            version_w: 0.0,
            left_text_w: Some(50.0),
            left_close_w: 28.0,
            queue_widths: &[60.0],
            cli_w: Some(40.0),
            dev_w: Some(30.0),
            want: WidthPlan {
                left_max_text: 0.0,
                queues_shown: 0,
                show_cli: false,
                show_dev: false,
                usage_free: 0.0,
            },
        },
    ];

    for c in cases {
        let got = WidthPlan::compute(&WidthInputs {
            room: c.room,
            gap: 8.0,
            version_w: c.version_w,
            left_text_w: c.left_text_w,
            left_close_w: c.left_close_w,
            queue_widths: c.queue_widths,
            cli_w: c.cli_w,
            dev_w: c.dev_w,
        });
        assert_eq!(got, c.want, "{}", c.name);
    }
}
