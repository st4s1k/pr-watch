use crate::theme;
use crate::widgets;
use egui::{
    Align, Color32, FontId, Layout, Pos2, Rect, TextStyle, TextWrapMode, Ui, UiBuilder, Vec2,
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum SplitMode {
    SingleLine,
    Wrap { left_min: f32 },
}

#[derive(Clone, Copy, Debug)]
pub struct SplitRow {
    mode: SplitMode,
    right_width: f32,
    gap: f32,
    min_height: f32,
    align: Align,
}

impl SplitRow {
    pub fn single(right_width: f32) -> Self {
        Self {
            mode: SplitMode::SingleLine,
            right_width: right_width.max(0.0),
            gap: theme::SMALL_GAP,
            min_height: theme::NO_GAP,
            align: Align::Center,
        }
    }

    pub fn wrap(right_width: f32, left_min: f32) -> Self {
        Self {
            mode: SplitMode::Wrap {
                left_min: left_min.max(0.0),
            },
            right_width: right_width.max(0.0),
            gap: theme::SMALL_GAP,
            min_height: theme::NO_GAP,
            align: Align::Center,
        }
    }

    #[must_use]
    pub fn gap(mut self, gap: f32) -> Self {
        self.gap = gap.max(0.0);
        self
    }

    #[must_use]
    pub fn min_height(mut self, min_height: f32) -> Self {
        self.min_height = min_height.max(0.0);
        self
    }

    #[must_use]
    pub fn align(mut self, align: Align) -> Self {
        self.align = align;
        self
    }

    pub fn text_w(ui: &Ui, text: &str, font: FontId) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        ui.painter()
            .layout_no_wrap(text.to_owned(), font, Color32::TRANSPARENT)
            .size()
            .x
    }

    pub fn label_w(ui: &Ui, text: &str) -> f32 {
        Self::text_w(ui, text, theme::regular(theme::BODY))
    }

    pub fn small_w(ui: &Ui, text: &str) -> f32 {
        let font = TextStyle::Small.resolve(ui.style());
        Self::text_w(ui, text, font)
    }

    pub fn main_button_w(ui: &Ui, words: &str) -> f32 {
        Self::text_w(ui, words, theme::semibold(theme::BODY)) + theme::SMALL_GAP * 2.0
    }

    pub fn button_w(ui: &Ui, words: &str, has_icon: bool) -> f32 {
        let font = TextStyle::Button.resolve(ui.style());
        let spacing = ui.spacing();
        let icon = if has_icon {
            theme::ICON + spacing.icon_spacing
        } else {
            0.0
        };
        Self::text_w(ui, words, font) + icon + 2.0 * spacing.button_padding.x
    }

    pub fn link_w(ui: &Ui, text: &str, external: bool) -> f32 {
        Self::label_w(ui, &widgets::link_words(text, external))
    }

    pub fn icon_button_w() -> f32 {
        theme::ICON_BUTTON.x
    }

    pub fn switch_w() -> f32 {
        theme::SWITCH_WIDTH
    }

    pub fn sum_w(ui: &Ui, widths: &[f32]) -> f32 {
        let spacing = ui.spacing().item_spacing.x;
        let mut total = 0.0;
        let mut count = 0usize;
        for &w in widths {
            if w > 0.0 {
                if count > 0 {
                    total += spacing;
                }
                total += w;
                count += 1;
            }
        }
        total
    }

    pub fn show<L, R>(
        self,
        ui: &mut Ui,
        left: impl FnOnce(&mut Ui) -> L,
        right: impl FnOnce(&mut Ui) -> R,
    ) -> (L, R) {
        let avail = ui.available_width().max(0.0);
        let row_h = self.min_height.max(ui.spacing().interact_size.y);
        let wraps = matches!(
            self.mode,
            SplitMode::Wrap { left_min }
                if self.right_width > 0.0 && left_min + self.gap + self.right_width > avail
        );
        if wraps {
            return self.show_wrapped(ui, avail, row_h, left, right);
        }
        self.show_single(ui, avail, row_h, left, right)
    }

    fn show_wrapped<L, R>(
        self,
        ui: &mut Ui,
        avail: f32,
        row_h: f32,
        left: impl FnOnce(&mut Ui) -> L,
        right: impl FnOnce(&mut Ui) -> R,
    ) -> (L, R) {
        let line1_top = ui.cursor().min;
        let line1_rect = Rect::from_min_size(line1_top, Vec2::new(avail, row_h));
        let mut left_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(line1_rect)
                .layout(Layout::left_to_right(self.align).with_main_wrap(true)),
        );
        let line1_clip = Rect::from_min_max(
            Pos2::new(line1_top.x, line1_top.y - 1.0),
            Pos2::new(line1_top.x + avail, f32::INFINITY),
        );
        left_ui.set_clip_rect(line1_clip.intersect(ui.clip_rect()));
        let left_out = left(&mut left_ui);
        let line1_h = left_ui.min_rect().height().max(self.min_height);
        ui.advance_cursor_after_rect(Rect::from_min_size(line1_top, Vec2::new(avail, line1_h)));

        let line2_top = ui.cursor().min;
        let line2_rect = Rect::from_min_size(line2_top, Vec2::new(avail, row_h));
        let mut right_ui = ui.new_child(
            UiBuilder::new()
                .max_rect(line2_rect)
                .layout(Layout::left_to_right(self.align).with_main_wrap(true)),
        );
        let line2_clip = Rect::from_min_max(
            Pos2::new(line2_top.x, line2_top.y - 1.0),
            Pos2::new(line2_top.x + avail, f32::INFINITY),
        );
        right_ui.set_clip_rect(line2_clip.intersect(ui.clip_rect()));
        let right_out = right(&mut right_ui);
        let line2_h = right_ui.min_rect().height();
        ui.advance_cursor_after_rect(Rect::from_min_size(line2_top, Vec2::new(avail, line2_h)));

        (left_out, right_out)
    }

    fn show_single<L, R>(
        self,
        ui: &mut Ui,
        avail: f32,
        row_h: f32,
        left: impl FnOnce(&mut Ui) -> L,
        right: impl FnOnce(&mut Ui) -> R,
    ) -> (L, R) {
        let top_left = ui.cursor().min;
        let row_right = top_left.x + avail;
        let right_alloc = self.right_width.min(avail);
        let left_alloc = if right_alloc > 0.0 {
            (avail - right_alloc - self.gap).max(0.0)
        } else {
            avail
        };

        let (row_layout, left_wrap) = match self.mode {
            SplitMode::SingleLine => (Layout::left_to_right(self.align), TextWrapMode::Truncate),
            SplitMode::Wrap { .. } => (
                Layout::left_to_right(self.align).with_main_wrap(true),
                TextWrapMode::Wrap,
            ),
        };
        let left_rect = Rect::from_min_size(top_left, Vec2::new(left_alloc, row_h));
        let mut left_ui = ui.new_child(UiBuilder::new().max_rect(left_rect).layout(row_layout));
        left_ui.style_mut().wrap_mode = Some(left_wrap);
        let left_clip = Rect::from_min_max(
            Pos2::new(top_left.x, top_left.y - 1.0),
            Pos2::new(top_left.x + left_alloc, f32::INFINITY),
        );
        left_ui.set_clip_rect(left_clip.intersect(ui.clip_rect()));
        let left_out = left(&mut left_ui);

        let right_left = (row_right - right_alloc).max(top_left.x);
        let right_room = match self.mode {
            SplitMode::SingleLine => right_alloc,
            SplitMode::Wrap { .. } => right_alloc + egui::emath::GUI_ROUNDING,
        };
        let right_rect = Rect::from_min_size(
            Pos2::new(right_left, top_left.y),
            Vec2::new(right_room, row_h),
        );
        let mut right_ui = ui.new_child(UiBuilder::new().max_rect(right_rect).layout(row_layout));
        right_ui.style_mut().wrap_mode = Some(TextWrapMode::Extend);
        let right_clip = Rect::from_min_max(
            Pos2::new(right_left, top_left.y - 1.0),
            Pos2::new(row_right, f32::INFINITY),
        );
        right_ui.set_clip_rect(right_clip.intersect(ui.clip_rect()));
        let right_out = right(&mut right_ui);

        let used_h = left_ui
            .min_rect()
            .height()
            .max(right_ui.min_rect().height())
            .max(self.min_height);
        ui.advance_cursor_after_rect(Rect::from_min_size(top_left, Vec2::new(avail, used_h)));
        (left_out, right_out)
    }
}
