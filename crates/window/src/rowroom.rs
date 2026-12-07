use eframe::egui::Rangef;
use prw_ui::theme;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowRoom {
    pub left: f32,
    pub right: f32,
    pub calls: f32,
    pub state: f32,
    pub spin: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RowSplit {
    pub title: Rangef,
    pub state: Rangef,
    pub calls: Rangef,
}

impl RowRoom {
    pub fn split(&self) -> RowSplit {
        let total = (self.right - self.left).max(0.0);
        let half = total * 0.5;
        let has_calls = self.calls > 0.0;
        let has_state = self.state > 0.0;

        let calls_w = if has_calls { self.calls.min(half) } else { 0.0 };
        let calls_min = self.right - calls_w;
        let calls = Rangef::new(calls_min, self.right);

        let (state_right, state_cap) = if has_calls {
            (
                (calls_min - theme::WIDE_GAP).max(self.left),
                (half - calls_w - theme::WIDE_GAP).max(0.0),
            )
        } else {
            (self.right, half)
        };
        let spin = if has_state { self.spin } else { 0.0 };
        let state_w = if has_state {
            self.state.min((state_cap - spin).max(0.0))
        } else {
            0.0
        };
        let state_min = (state_right - state_w).max(self.left);
        let state = Rangef::new(state_min, state_right);

        let right_start = if has_state && state_w > 0.0 {
            state_min - spin
        } else if has_calls {
            calls_min
        } else {
            self.right
        };
        let title_max = if has_state || has_calls {
            (right_start - theme::WIDE_GAP).max(self.left)
        } else {
            self.right
        };
        let title = if title_max - self.left < theme::BODY {
            Rangef::new(self.left, self.left)
        } else {
            Rangef::new(self.left, title_max)
        };

        RowSplit {
            title,
            state,
            calls,
        }
    }
}
