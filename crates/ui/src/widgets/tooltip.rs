use crate::theme;
use egui::{self, Color32, Rect, Response};

#[derive(Clone, Default)]
struct RecordedHeaders {
    frame: u64,
    current: Vec<Rect>,
    prev: Vec<Rect>,
}

fn recorded_headers_id() -> egui::Id {
    egui::Id::unique("prw recorded headers")
}

fn dismissed_tooltip_id() -> egui::Id {
    egui::Id::unique("prw dismissed tooltip")
}

pub fn record_header(ctx: &egui::Context, rect: Rect) {
    let now = ctx.cumulative_frame_nr();
    ctx.data_mut(|d| {
        let state = d.get_temp_mut_or_default::<RecordedHeaders>(recorded_headers_id());
        if state.frame != now {
            state.prev = std::mem::take(&mut state.current);
            state.frame = now;
        }
        state.current.push(rect);
    });
}

fn recorded_headers(ctx: &egui::Context) -> Vec<Rect> {
    let now = ctx.cumulative_frame_nr();
    ctx.data(|d| d.get_temp::<RecordedHeaders>(recorded_headers_id()))
        .map_or_else(Vec::new, |state| {
            if state.frame == now {
                let mut all = state.current;
                all.extend(state.prev);
                all
            } else if state.frame + 1 == now {
                state.current
            } else {
                Vec::new()
            }
        })
}

struct TooltipPlace {
    outside: bool,
    overlaps_header: bool,
    overlap: f32,
    align: egui::RectAlign,
}

impl TooltipPlace {
    fn cmp_rank(&self, other: &Self) -> std::cmp::Ordering {
        self.outside
            .cmp(&other.outside)
            .then_with(|| self.overlaps_header.cmp(&other.overlaps_header))
            .then_with(|| self.overlap.total_cmp(&other.overlap))
    }
}

fn tooltip_aligns(ctx: &egui::Context, anchor: Rect, text: &str) -> [egui::RectAlign; 8] {
    let style = ctx.global_style();
    let galley = ctx.fonts_mut(|fonts| {
        fonts.layout(
            text.to_owned(),
            theme::regular(theme::BODY),
            Color32::TRANSPARENT,
            style.spacing.tooltip_width,
        )
    });
    let size =
        galley.size() + style.spacing.menu_margin.sum() + egui::Vec2::splat(theme::TIGHT_GAP);
    let headers = recorded_headers(ctx);
    let viewport = ctx.viewport_rect();
    let candidates = [
        egui::RectAlign::BOTTOM_START,
        egui::RectAlign::BOTTOM_END,
        egui::RectAlign::TOP_START,
        egui::RectAlign::TOP_END,
        egui::RectAlign::LEFT,
        egui::RectAlign::RIGHT,
        egui::RectAlign::LEFT_START,
        egui::RectAlign::RIGHT_START,
    ];
    let mut ranked = candidates.map(|align| {
        let rect = align.align_rect(&anchor, size, theme::TIGHT_GAP);
        let inside = viewport.contains_rect(rect);
        let overlap: f32 = headers
            .iter()
            .filter_map(|header| {
                let cut = rect.intersect(*header);
                cut.is_positive().then(|| cut.width() * cut.height())
            })
            .sum();
        TooltipPlace {
            outside: !inside,
            overlaps_header: overlap > 0.0,
            overlap,
            align,
        }
    });
    ranked.sort_by(TooltipPlace::cmp_rank);
    ranked.map(|place| place.align)
}

#[derive(Clone, Copy)]
enum TooltipWhen {
    Enabled,
    Disabled,
}

impl TooltipWhen {
    fn matches(self, response: &Response) -> bool {
        match self {
            Self::Enabled => response.enabled(),
            Self::Disabled => !response.enabled(),
        }
    }

    fn pointer_over(self, response: &Response) -> bool {
        match self {
            Self::Enabled => response.hovered() || response.container_contains_pointer(),
            Self::Disabled => response
                .ctx
                .rect_contains_pointer(response.layer_id, response.rect),
        }
    }

    fn open(self, response: &Response) -> egui::Tooltip<'_> {
        match self {
            Self::Enabled => egui::Tooltip::for_enabled(response),
            Self::Disabled => egui::Tooltip::for_disabled(response),
        }
    }

    fn describe(ctx: &egui::Context, id: egui::Id, text: &str) {
        if ctx.has_accesskit_node(id) {
            ctx.accesskit_node_builder(id, |node| {
                if node.description().is_none() {
                    node.set_description(text);
                }
                if node.role() != egui::accesskit::Role::Label
                    && node.role() != egui::accesskit::Role::GenericContainer
                    && node.labelled_by().is_empty()
                    && node.label().is_none_or(str::is_empty)
                {
                    node.set_label(text);
                }
            });
        }
    }

    fn show(self, response: Response, text: &str) -> Response {
        if text.is_empty() || !self.matches(&response) {
            return response;
        }
        let ctx = response.ctx.clone();
        Self::describe(&ctx, response.id, text);
        let dismissed = ctx
            .data(|d| d.get_temp::<Option<egui::Id>>(dismissed_tooltip_id()))
            .flatten();
        if dismissed == Some(response.id) {
            if self.pointer_over(&response) {
                return response;
            }
            ctx.data_mut(|d| d.remove::<Option<egui::Id>>(dismissed_tooltip_id()));
        }
        let mut tip = self.open(&response).gap(theme::TIGHT_GAP);
        if !tip.popup.is_open() {
            return response;
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            ctx.data_mut(|d| d.insert_temp(dismissed_tooltip_id(), Some(response.id)));
            return response;
        }
        let ordered = tooltip_aligns(&ctx, response.rect, text);
        let [first, ref rest @ ..] = ordered;
        tip.popup = tip.popup.align(first).align_alternatives(rest);
        tip.show(|ui| {
            let t = theme::tokens(ui.ctx());
            ui.label(egui::RichText::new(text).color(t.text));
        });
        response
    }
}

pub fn tooltip(response: Response, text: &str) -> Response {
    TooltipWhen::Enabled.show(response, text)
}

pub fn disabled_tooltip(response: Response, text: &str) -> Response {
    TooltipWhen::Disabled.show(response, text)
}
