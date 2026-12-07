use eframe::egui::Galley;

#[derive(Clone, Copy, Default)]
pub(crate) struct Column {
    least: f32,
    natural: f32,
}

impl Column {
    pub(crate) fn fit(&mut self, unwrapped: &Galley) {
        self.natural = self.natural.max(unwrapped.size().x.ceil() + 1.0);
        for row in &unwrapped.rows {
            let mut start = None;
            for glyph in &row.glyphs {
                if glyph.chr.is_whitespace() {
                    start = None;
                } else {
                    let from = *start.get_or_insert(glyph.pos.x);
                    self.least = self.least.max((glyph.max_x() - from).ceil() + 1.0);
                }
            }
        }
    }

    pub(crate) fn widths(columns: &[Column], room: f32) -> Vec<f32> {
        let least: f32 = columns.iter().map(|column| column.least).sum();
        let natural: f32 = columns.iter().map(|column| column.natural).sum();
        columns
            .iter()
            .map(|column| {
                if natural > 0.0 && natural <= room {
                    column.natural * room / natural
                } else if least < room && natural > least {
                    column.least
                        + (room - least) * (column.natural - column.least) / (natural - least)
                } else {
                    column.least
                }
            })
            .collect()
    }
}
