use eframe::egui::{vec2, Align, Layout, Response, Ui};
use prw_ui::parts::text_width;
use prw_ui::theme;
use prw_ui::widgets;

const REMOVE: &str = "Remove";

pub struct ListRow;

pub struct RowLinks<const N: usize> {
    pub own: [Response; N],
    pub remove: bool,
}

impl ListRow {
    pub fn show(ui: &mut Ui, links: impl FnOnce(&mut Ui), words: impl FnOnce(&mut Ui)) {
        let line = vec2(ui.available_width(), theme::ROW);
        ui.allocate_ui_with_layout(line, Layout::right_to_left(Align::Min), |ui| {
            ui.allocate_ui_with_layout(line, Layout::right_to_left(Align::Center), links);
            let room = vec2(ui.available_width(), theme::ROW);
            let wrapped = Layout::left_to_right(Align::Center).with_main_wrap(true);
            ui.allocate_ui_with_layout(room, wrapped, |ui| {
                ui.spacing_mut().interact_size.y = theme::ROW;
                words(ui);
            });
        });
    }

    pub fn links<const N: usize>(ui: &mut Ui, own: [&str; N], asking: bool) -> RowLinks<N> {
        let wide = |words: &str| text_width(ui.ctx(), words, theme::regular(theme::BODY));
        let gap = ui.spacing().item_spacing.x;
        let own_wide: f32 = own.iter().map(|words| wide(words) + gap).sum();
        let line = vec2(own_wide + wide(REMOVE), theme::ROW);
        ui.allocate_ui_with_layout(line, Layout::left_to_right(Align::Center), |ui| {
            ui.set_min_width(line.x);
            RowLinks {
                own: own.map(|words| widgets::link(ui, words, false)),
                remove: !asking && widgets::stop_link(ui, REMOVE).clicked(),
            }
        })
        .inner
    }

    pub fn edited<'a>(was: &str, mut names: impl Iterator<Item = &'a str>) -> Option<usize> {
        names.position(|name| !was.is_empty() && name == was)
    }
}
