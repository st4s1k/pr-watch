pub struct WidthInputs<'a> {
    pub room: f32,
    pub gap: f32,
    pub version_w: f32,
    pub left_text_w: Option<f32>,
    pub left_close_w: f32,
    pub queue_widths: &'a [f32],
    pub cli_w: Option<f32>,
    pub dev_w: Option<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WidthPlan {
    pub left_max_text: f32,
    pub queues_shown: usize,
    pub show_cli: bool,
    pub show_dev: bool,
    pub usage_free: f32,
}

impl WidthPlan {
    pub fn compute(input: &WidthInputs<'_>) -> Self {
        let gap = input.gap;
        let right_reserve = input.version_w + if input.version_w > 0.0 { gap } else { 0.0 };
        let (left_max_text, left_total) = match input.left_text_w {
            Some(raw) => {
                let max_text = (input.room - right_reserve - input.left_close_w).max(0.0);
                (max_text, raw.min(max_text) + input.left_close_w)
            }
            None => (0.0, 0.0),
        };
        let mut free = (input.room - input.version_w).max(0.0);
        if left_total > 0.0 {
            let sep = if input.version_w > 0.0 { gap } else { 0.0 };
            free = (free - left_total - sep).max(0.0);
        }
        let mut right_count = usize::from(input.version_w > 0.0);
        let mut take = |w: f32| -> bool {
            let need = w
                + if right_count > 0 { gap } else { 0.0 }
                + if left_total > 0.0 && right_count == 0 {
                    gap
                } else {
                    0.0
                };
            if need <= free {
                free -= need;
                right_count += 1;
                true
            } else {
                false
            }
        };
        let mut queues_shown = 0;
        for &qw in input.queue_widths {
            if take(qw) {
                queues_shown += 1;
            } else {
                break;
            }
        }
        let show_cli = input.cli_w.is_some_and(&mut take);
        let show_dev = input.dev_w.is_some_and(&mut take);
        let extra = if right_count > 0 { gap } else { 0.0 }
            + if left_total > 0.0 && right_count == 0 {
                gap
            } else {
                0.0
            };
        let usage_free = (free - extra).max(0.0);
        Self {
            left_max_text,
            queues_shown,
            show_cli,
            show_dev,
            usage_free,
        }
    }
}
