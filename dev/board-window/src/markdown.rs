use eframe::egui::{vec2, Align, Frame, Grid, Label, Layout, RichText, TextWrapMode, Ui};
use egui_commonmark::{CommonMarkCache, CommonMarkViewer};
use prw_ui::theme::{self, regular, BODY, NO_GAP};

pub struct Markdown;

enum Block<'a> {
    Prose(String),
    Table(Table<'a>),
}

struct Table<'a> {
    header: Vec<&'a str>,
    rows: Vec<Vec<&'a str>>,
}

impl Markdown {
    pub fn show(ui: &mut Ui, marks: &mut CommonMarkCache, md: &str) {
        for block in Self::split(md) {
            match block {
                Block::Prose(text) => {
                    ui.scope(|ui| {
                        ui.style_mut().wrap_mode = Some(TextWrapMode::Wrap);
                        ui.spacing_mut().interact_size.y =
                            ui.text_style_height(&eframe::egui::TextStyle::Body);
                        CommonMarkViewer::new().show(ui, marks, &Self::line_breaks(&text));
                    });
                }
                Block::Table(table) => Self::show_table(ui, &table),
            }
        }
    }

    pub(crate) fn line_breaks(md: &str) -> String {
        let mut code = false;
        let mut out = String::with_capacity(md.len());
        for line in md.lines() {
            code ^= line.trim_start().starts_with("```");
            out.push_str(line);
            out.push_str(if code || line.trim().is_empty() {
                "\n"
            } else {
                "  \n"
            });
        }
        out
    }

    fn split(md: &str) -> Vec<Block<'_>> {
        let lines: Vec<&str> = md.lines().collect();
        let mut blocks = Vec::new();
        let mut prose = Vec::new();
        let mut i = 0;
        let mut code = false;

        while i < lines.len() {
            let line = lines[i];
            if line.trim_start().starts_with("```") {
                code = !code;
                prose.push(line);
                i += 1;
                continue;
            }
            if !code && i + 1 < lines.len() && Self::is_separator(lines[i + 1]) {
                let header = Self::cells(line);
                let sep = Self::cells(lines[i + 1]);
                if !header.is_empty() && header.len() == sep.len() {
                    if !prose.is_empty() {
                        blocks.push(Block::Prose(prose.join("\n")));
                        prose.clear();
                    }
                    let cols = header.len();
                    let mut rows = Vec::new();
                    i += 2;
                    while i < lines.len() && !lines[i].trim().is_empty() && lines[i].contains('|') {
                        let mut row = Self::cells(lines[i]);
                        row.resize(cols, "");
                        rows.push(row);
                        i += 1;
                    }
                    blocks.push(Block::Table(Table { header, rows }));
                    continue;
                }
            }
            prose.push(line);
            i += 1;
        }
        if !prose.is_empty() {
            blocks.push(Block::Prose(prose.join("\n")));
        }
        blocks
    }

    fn is_separator(line: &str) -> bool {
        let cells = Self::cells(line);
        !cells.is_empty()
            && cells.iter().all(|c| {
                !c.is_empty()
                    && c.contains('-')
                    && c.chars().all(|ch| matches!(ch, '-' | ':' | ' '))
            })
    }

    fn cells(line: &str) -> Vec<&str> {
        let trimmed = line.trim();
        if !trimmed.contains('|') {
            return Vec::new();
        }
        let inner = trimmed
            .strip_prefix('|')
            .unwrap_or(trimmed)
            .strip_suffix('|')
            .unwrap_or(trimmed.strip_prefix('|').unwrap_or(trimmed));
        inner.split('|').map(str::trim).collect()
    }

    fn column_widths(ui: &Ui, table: &Table<'_>, inner_w: f32) -> Vec<f32> {
        let t = theme::tokens(ui.ctx());
        let cols = table.header.len();
        let font = regular(BODY);
        let measure = |s: &str| {
            ui.ctx()
                .fonts_mut(|f| f.layout_no_wrap(s.into(), font.clone(), t.text).size().x)
        };
        let mut nat = vec![0.0_f32; cols];
        let mut min_w = vec![0.0_f32; cols];
        for (c, &h) in table.header.iter().enumerate() {
            nat[c] = nat[c].max(measure(h) + 8.0);
            for w in h.split_whitespace() {
                min_w[c] = min_w[c].max(measure(w) + 8.0);
            }
        }
        for row in &table.rows {
            for (c, &cell) in row.iter().enumerate() {
                nat[c] = nat[c].max(measure(cell) + 8.0);
                for w in cell.split_whitespace() {
                    min_w[c] = min_w[c].max(measure(w) + 8.0);
                }
            }
        }
        let sum_nat: f32 = nat.iter().sum();
        if sum_nat <= inner_w {
            let extra = inner_w - sum_nat;
            let total = sum_nat.max(1.0);
            return nat.iter().map(|&w| w + extra * (w / total)).collect();
        }
        let sum_min: f32 = min_w.iter().sum();
        if sum_min >= inner_w {
            let scale = inner_w / sum_min.max(1.0);
            return min_w.iter().map(|&w| (w * scale).max(1.0)).collect();
        }
        let mut widths = min_w;
        let spare = inner_w - sum_min;
        let wants: Vec<f32> = nat
            .iter()
            .zip(&widths)
            .map(|(&n, &m)| (n - m).max(0.0))
            .collect();
        let sum_wants: f32 = wants.iter().sum();
        if sum_wants > 0.0 {
            for (w, want) in widths.iter_mut().zip(wants) {
                *w += spare * (want / sum_wants);
            }
        }
        widths
    }

    fn show_table(ui: &mut Ui, table: &Table<'_>) {
        let t = theme::tokens(ui.ctx());
        let cols = table.header.len();
        if cols == 0 {
            return;
        }
        let frame = Frame::group(ui.style());
        let pad_x = f32::from(frame.inner_margin.left) + f32::from(frame.inner_margin.right);
        let gap_x = ui.spacing().item_spacing.x;
        let cols_f = f32::from(u16::try_from(cols).unwrap_or(u16::MAX));
        let inner_w = (ui.available_width() - pad_x - gap_x * (cols_f - 1.0)).max(cols_f * 20.0);
        let widths = Self::column_widths(ui, table, inner_w);
        let id = ui.scope_id().with("md_table").with(table.header.join("|"));
        frame.show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            Grid::new(id)
                .striped(true)
                .num_columns(cols)
                .min_col_width(NO_GAP)
                .show(ui, |ui| {
                    for (c, &h) in table.header.iter().enumerate() {
                        Self::cell(ui, widths[c], RichText::new(h).strong().color(t.text));
                    }
                    ui.end_row();
                    for row in &table.rows {
                        for (c, &text) in row.iter().enumerate() {
                            Self::cell(ui, widths[c], RichText::new(text).color(t.muted));
                        }
                        ui.end_row();
                    }
                });
        });
    }

    fn cell(ui: &mut Ui, width: f32, text: RichText) {
        ui.allocate_ui_with_layout(vec2(width, NO_GAP), Layout::top_down(Align::Min), |ui| {
            ui.set_min_width(width);
            ui.set_max_width(width);
            ui.add(Label::new(text).wrap());
        });
    }
}
