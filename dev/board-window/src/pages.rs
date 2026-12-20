use crate::controls::Controls;
use crate::Board;
use eframe::egui::{RichText, Ui};
use prw_ui::icons::Icon;
use prw_ui::splitrow::SplitRow;
use prw_ui::theme::{self, regular, CONTROL_HIGH, SMALL};

const PICKS: [&str; 5] = ["4", "6", "8", "10", "all"];

#[derive(Clone, Copy)]
pub struct Page {
    pub from: usize,
    pub count: usize,
    pub total: usize,
}

pub fn footer(ui: &mut Ui, b: &mut Board, key: &str, p: Page, armed: bool) {
    let t = theme::tokens(ui.ctx());
    let range_text = format!("{}–{} of {}", p.from + 1, p.from + p.count, p.total);
    let face = match b.rows.get(key) {
        Some(&usize::MAX) => "all".to_string(),
        Some(n) => n.to_string(),
        None => p.count.max(1).to_string(),
    };
    let left_min = SplitRow::small_w(ui, &range_text);
    let right_w = SplitRow::sum_w(
        ui,
        &[
            SplitRow::small_w(ui, "Rows"),
            Controls::dropdown_w(ui, &face),
            Controls::quiet_w(),
            Controls::quiet_w(),
        ],
    );
    SplitRow::wrap(right_w, left_min)
        .min_height(CONTROL_HIGH)
        .show(
            ui,
            |ui| {
                ui.label(
                    RichText::new(&range_text)
                        .font(regular(SMALL))
                        .color(t.faint),
                );
            },
            |ui| {
                ui.label(RichText::new("Rows").font(regular(SMALL)).color(t.faint));
                if let Some(pick) =
                    Controls::dropdown(ui, &format!("{key} rows"), &face, &PICKS, &[])
                {
                    b.presses.push(format!("{key} rows: {pick}"));
                    b.rows
                        .insert(key.into(), pick.parse().unwrap_or(usize::MAX));
                    b.pages.remove(key);
                    clear_opened(b, key);
                }
                if Controls::quiet(ui, b, Icon::Left, "Previous page", key, p.from > 0, vec![])
                    && armed
                {
                    b.pages.insert(key.into(), p.from.saturating_sub(p.count));
                    clear_opened(b, key);
                }
                let end = p.from + p.count;
                if Controls::quiet(ui, b, Icon::Right, "Next page", key, end < p.total, vec![])
                    && armed
                {
                    b.pages
                        .insert(key.into(), (p.from + p.count).min(p.total - p.count));
                    clear_opened(b, key);
                }
            },
        );
}

fn clear_opened(b: &mut Board, key: &str) {
    if b.opened.as_ref().is_some_and(|(k, _)| k == key) {
        b.opened = None;
    }
}
