use eframe::egui::{
    pos2, text::LayoutJob, vec2, Align, Color32, CornerRadius, CursorIcon, Image, ImageSource,
    Rect, Role, Sense, Stroke, StrokeKind, TextFormat, Ui, Vec2, WidgetInfo,
};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Palette};
use prw_ui::widgets;

const READING: &str = "Reading Jira\u{2026}";
const LOADING: &str = "Loading\u{2026}";
const JIRA_ONLY: &str = "Jira only";
const COULD_NOT_LOAD: &str = "Couldn't load";

pub enum Tile {
    Loaded {
        id: String,
        name: String,
        source: ImageSource<'static>,
    },
    Loading {
        name: String,
    },
    Unasked {
        id: String,
        name: String,
    },
}

pub enum Chip {
    Unsupported { name: String, tip: String },
    Failed { name: String, why: String },
}

pub struct OpenPicture {
    pub id: String,
    pub name: String,
    pub source: ImageSource<'static>,
}

#[derive(Default)]
pub struct GridAction {
    pub open: Option<OpenPicture>,
    pub ask: Vec<String>,
}

struct ChipLook {
    icon: Icon,
    fill: Color32,
    border: Color32,
    icon_ink: Color32,
    name_ink: Color32,
    suffix_ink: Color32,
}

pub struct PictureGrid;

impl PictureGrid {
    pub fn columns(avail: f32) -> usize {
        if !avail.is_finite() {
            return 1;
        }
        let step = theme::PIC_CARD_WIDTH + theme::SECTION_GAP;
        let mut left = avail - theme::PIC_CARD_WIDTH;
        let mut cols = 1usize;
        while left >= step {
            left -= step;
            cols += 1;
        }
        cols
    }

    pub fn show(ui: &mut Ui, tiles: &[Tile], chips: &[Chip]) -> GridAction {
        let mut action = GridAction::default();
        if !tiles.is_empty() {
            let cols = Self::columns(ui.available_width());
            for (row_idx, row) in tiles.chunks(cols).enumerate() {
                if row_idx > 0 {
                    ui.add_space(theme::SECTION_GAP);
                }
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = theme::SECTION_GAP;
                    for tile in row {
                        Self::tile(ui, tile, &mut action);
                    }
                });
            }
        }
        if !chips.is_empty() {
            if !tiles.is_empty() {
                ui.add_space(theme::SECTION_GAP);
            }
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = vec2(theme::SECTION_GAP, theme::SECTION_GAP);
                for chip in chips {
                    Self::chip(ui, chip);
                }
            });
        }
        action
    }

    fn tile(ui: &mut Ui, tile: &Tile, action: &mut GridAction) {
        match tile {
            Tile::Loaded { id, name, source } => {
                if Self::loaded_card(ui, name, source) {
                    action.open = Some(OpenPicture {
                        id: id.clone(),
                        name: name.clone(),
                        source: source.clone(),
                    });
                }
            }
            Tile::Loading { name } => {
                Self::loading_card(ui, name);
            }
            Tile::Unasked { id, name } => {
                let rect = Self::loading_card(ui, name);
                if ui.is_rect_visible(rect) {
                    action.ask.push(id.clone());
                }
            }
        }
    }

    fn card_rects(rect: Rect) -> (Rect, f32, Rect) {
        let preview = Rect::from_min_size(rect.min, vec2(rect.width(), theme::PIC_PREVIEW_HEIGHT));
        let divider_y = preview.bottom();
        let footer = Rect::from_min_max(pos2(rect.left(), divider_y + 1.0), rect.max);
        (preview, divider_y, footer)
    }

    fn loaded_card(ui: &mut Ui, name: &str, source: &ImageSource<'static>) -> bool {
        let t = theme::tokens(ui.ctx());
        let (rect, response) = ui.allocate_exact_size(
            vec2(theme::PIC_CARD_WIDTH, theme::PIC_CARD_HEIGHT),
            Sense::click(),
        );
        let tip = format!("Open {name}");
        response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), &tip));
        let response = response.on_hover_cursor(CursorIcon::PointingHand);
        let hovered = response.hovered() || theme::forced_hover(ui.ctx());
        if ui.is_rect_visible(rect) {
            let (preview, divider_y, footer) = Self::card_rects(rect);
            let r = theme::CARD_CORNER;
            let painter = ui.painter();
            painter.rect_filled(
                preview,
                CornerRadius {
                    nw: r,
                    ne: r,
                    sw: 0,
                    se: 0,
                },
                t.well,
            );
            Self::paint_preview(ui, preview, source);
            painter.line_segment(
                [
                    pos2(rect.left(), divider_y + 0.5),
                    pos2(rect.right(), divider_y + 0.5),
                ],
                Stroke::new(1.0, t.hair),
            );
            let footer_fill = if hovered { t.hovered_fill } else { t.raised };
            painter.rect_filled(
                footer,
                CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: r,
                    se: r,
                },
                footer_fill,
            );
            let icon_size = theme::SPINNER_SMALL;
            let icon_rect = Rect::from_center_size(
                pos2(
                    footer.right() - theme::PIC_CARD_PAD - icon_size / 2.0,
                    footer.center().y,
                ),
                Vec2::splat(icon_size),
            );
            Icon::Expand.paint(ui, icon_rect, if hovered { t.blue } else { t.muted });
            let max_text =
                (icon_rect.left() - footer.left() - theme::PIC_CARD_PAD - theme::ROW_GAP).max(0.0);
            let galley =
                widgets::truncated(ui, name, theme::regular(theme::CAPTION), t.text, max_text);
            let text_pos = pos2(
                footer.left() + theme::PIC_CARD_PAD,
                footer.center().y - galley.size().y / 2.0,
            );
            ui.painter().galley(text_pos, galley, t.text);
            let stroke = if hovered {
                Stroke::new(theme::PIC_HOVER_STROKE, t.blue)
            } else {
                Stroke::new(1.0, t.raised_edge)
            };
            ui.painter()
                .rect_stroke(rect, CornerRadius::same(r), stroke, StrokeKind::Inside);
        }
        widgets::tooltip(response, &tip).clicked()
    }

    fn paint_preview(ui: &Ui, preview: Rect, source: &ImageSource<'static>) {
        let inner = preview.shrink(theme::TIGHT_GAP);
        let img = Image::new(source.clone());
        let natural = img
            .load_for_size(ui.ctx(), inner.size())
            .ok()
            .and_then(|poll| poll.size());
        let drawn = match natural {
            Some(nat) if nat.x > 0.0 && nat.y > 0.0 => {
                let scale = (inner.width() / nat.x).min(inner.height() / nat.y);
                nat * scale
            }
            _ => inner.size(),
        };
        let fitted = Rect::from_center_size(inner.center(), drawn);
        img.paint_at(ui, fitted);
    }

    fn loading_card(ui: &mut Ui, name: &str) -> Rect {
        let t = theme::tokens(ui.ctx());
        let (rect, response) = ui.allocate_exact_size(
            vec2(theme::PIC_CARD_WIDTH, theme::PIC_CARD_HEIGHT),
            Sense::hover(),
        );
        let label = format!("Loading {name}");
        response.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), &label));
        if ui.is_rect_visible(rect) {
            let (preview, divider_y, footer) = Self::card_rects(rect);
            let r = theme::CARD_CORNER;
            let painter = ui.painter();
            painter.rect_filled(
                preview,
                CornerRadius {
                    nw: r,
                    ne: r,
                    sw: 0,
                    se: 0,
                },
                t.well,
            );
            let galley = ui.painter().layout_no_wrap(
                LOADING.to_string(),
                theme::regular(theme::CAPTION),
                t.muted,
            );
            let icon_size = theme::SPINNER_SMALL;
            let total_w = icon_size + theme::ROW_GAP + galley.size().x;
            let start_x = preview.center().x - total_w / 2.0;
            let icon_rect = Rect::from_center_size(
                pos2(start_x + icon_size / 2.0, preview.center().y),
                Vec2::splat(icon_size),
            );
            Icon::Pending.paint(ui, icon_rect, t.muted);
            let text_pos = pos2(
                icon_rect.right() + theme::ROW_GAP,
                preview.center().y - galley.size().y / 2.0,
            );
            ui.painter().galley(text_pos, galley, t.muted);
            ui.painter().line_segment(
                [
                    pos2(rect.left(), divider_y + 0.5),
                    pos2(rect.right(), divider_y + 0.5),
                ],
                Stroke::new(1.0, t.hair),
            );
            ui.painter().rect_filled(
                footer,
                CornerRadius {
                    nw: 0,
                    ne: 0,
                    sw: r,
                    se: r,
                },
                t.raised,
            );
            let max_text = (footer.width() - 2.0 * theme::PIC_CARD_PAD).max(0.0);
            let name_galley =
                widgets::truncated(ui, name, theme::regular(theme::CAPTION), t.muted, max_text);
            let name_pos = pos2(
                footer.left() + theme::PIC_CARD_PAD,
                footer.center().y - name_galley.size().y / 2.0,
            );
            ui.painter().galley(name_pos, name_galley, t.muted);
            ui.painter().rect_stroke(
                rect,
                CornerRadius::same(r),
                Stroke::new(1.0, t.hair),
                StrokeKind::Inside,
            );
        }
        widgets::tooltip(response, &format!("{name} \u{2014} {READING}"));
        rect
    }

    fn chip(ui: &mut Ui, chip: &Chip) {
        let t = theme::tokens(ui.ctx());
        let (name, suffix, tip, look) = match chip {
            Chip::Unsupported { name, tip } => (
                name.as_str(),
                JIRA_ONLY,
                tip.as_str(),
                Self::unsupported_look(t),
            ),
            Chip::Failed { name, why } => (
                name.as_str(),
                COULD_NOT_LOAD,
                why.as_str(),
                Self::failed_look(t),
            ),
        };
        let mut job = LayoutJob::default();
        let format = |ink| TextFormat {
            valign: Align::Center,
            ..TextFormat::simple(theme::regular(theme::CAPTION), ink)
        };
        job.append(name, 0.0, format(look.name_ink));
        job.append(" \u{b7} ", 0.0, format(look.suffix_ink));
        job.append(suffix, 0.0, format(look.suffix_ink));
        let galley = ui.painter().layout_job(job);
        let icon_size = theme::SPINNER_SMALL;
        let width = theme::PIC_CHIP_PAD
            + icon_size
            + theme::ROW_GAP
            + galley.size().x
            + theme::PIC_CHIP_PAD;
        let (rect, response) =
            ui.allocate_exact_size(vec2(width, theme::PIC_CHIP_HEIGHT), Sense::hover());
        let label = format!("{name} \u{b7} {suffix}");
        response.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), &label));
        if ui.is_rect_visible(rect) {
            let radius = CornerRadius::same(theme::CARD_CORNER);
            ui.painter().rect_filled(rect, radius, look.fill);
            ui.painter().rect_stroke(
                rect,
                radius,
                Stroke::new(1.0, look.border),
                StrokeKind::Inside,
            );
            let icon_rect = Rect::from_center_size(
                pos2(
                    rect.left() + theme::PIC_CHIP_PAD + icon_size / 2.0,
                    rect.center().y,
                ),
                Vec2::splat(icon_size),
            );
            look.icon.paint(ui, icon_rect, look.icon_ink);
            let text_pos = pos2(
                icon_rect.right() + theme::ROW_GAP,
                rect.center().y - galley.size().y / 2.0,
            );
            ui.painter().galley(text_pos, galley, look.name_ink);
        }
        widgets::tooltip(response, tip);
    }

    fn unsupported_look(t: &Palette) -> ChipLook {
        ChipLook {
            icon: Icon::Notebook,
            fill: t.raised,
            border: t.raised_edge,
            icon_ink: t.muted,
            name_ink: t.text,
            suffix_ink: t.muted,
        }
    }

    fn failed_look(t: &Palette) -> ChipLook {
        ChipLook {
            icon: Icon::Failed,
            fill: t.red_wash,
            border: t.red,
            icon_ink: t.red,
            name_ink: t.text,
            suffix_ink: t.red,
        }
    }
}
