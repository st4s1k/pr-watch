use crate::controls::Controls;
use crate::Board;
use eframe::egui::{Align, Layout, RichText, Ui};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, regular, SMALL};

const PICKS: [&str; 5] = ["4", "6", "8", "10", "all"];

#[derive(Clone, Copy)]
pub struct Page {
    pub from: usize,
    pub count: usize,
    pub total: usize,
}

pub fn footer(ui: &mut Ui, b: &mut Board, key: &str, p: Page, armed: bool) {
    let t = theme::tokens(ui.ctx());
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!(
                "{}–{} of {}",
                p.from + 1,
                p.from + p.count,
                p.total
            ))
            .font(regular(SMALL))
            .color(t.faint),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            let end = p.from + p.count;
            if Controls::quiet(ui, b, Icon::Right, "Next page", key, end < p.total, vec![]) && armed
            {
                b.pages
                    .insert(key.into(), (p.from + p.count).min(p.total - p.count));
            }
            if Controls::quiet(ui, b, Icon::Left, "Previous page", key, p.from > 0, vec![]) && armed
            {
                b.pages.insert(key.into(), p.from.saturating_sub(p.count));
            }
            let face = match b.rows.get(key) {
                Some(&usize::MAX) => "all".to_string(),
                Some(n) => n.to_string(),
                None => p.count.max(1).to_string(),
            };
            if let Some(pick) = Controls::dropdown(ui, &format!("{key} rows"), &face, &PICKS, &[]) {
                b.presses.push(format!("{key} rows: {pick}"));
                b.rows
                    .insert(key.into(), pick.parse().unwrap_or(usize::MAX));
                b.pages.remove(key);
            }
            ui.label(RichText::new("Rows").font(regular(SMALL)).color(t.faint));
        });
    });
}
