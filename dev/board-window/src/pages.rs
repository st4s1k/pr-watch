// Under a long list: which rows show, the page before and after, how many rows a page has (4, 6, 8, 10, all).
use crate::controls::Controls;
use crate::icons::Icon;
use crate::theme::{regular, SMALL, TEXT3};
use crate::Board;
use eframe::egui::{Align, Layout, RichText, Ui};

const PICKS: [&str; 5] = ["4", "6", "8", "10", "all"];

/// The rows a table shows: its first, how many, of how many
pub struct Page {
    pub from: usize,
    pub count: usize,
    pub total: usize,
}

pub fn footer(ui: &mut Ui, b: &mut Board, key: &str, p: Page, armed: bool) {
    ui.horizontal(|ui| {
        ui.label(
            RichText::new(format!(
                "{}–{} of {}",
                p.from + 1,
                p.from + p.count,
                p.total
            ))
            .font(regular(SMALL))
            .color(TEXT3),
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
            ui.label(RichText::new("Rows").font(regular(SMALL)).color(TEXT3));
        });
    });
}
