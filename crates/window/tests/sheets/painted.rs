use eframe::egui::{self, RichText, Ui};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use image::RgbaImage;
use prw_ui::theme;
use prw_ui::themes::Scheme;
use prw_window::window::Window;

const CELL_WIDE: f32 = 420.0;
const CELL_HIGH: f32 = 2000.0;

pub struct Draw(pub Box<dyn FnMut(&mut Ui)>);

struct CellApp {
    scheme: &'static Scheme,
    draw: Option<Draw>,
    content: egui::Rect,
}

impl eframe::App for CellApp {
    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let t = theme::tokens(ui.ctx());
        let pad = f32::from(theme::KIT_CARD_PAD);
        let inner = egui::CentralPanel::default()
            .frame(
                egui::Frame::NONE
                    .fill(t.bg)
                    .inner_margin(theme::KIT_CARD_PAD),
            )
            .show(ui, |ui| {
                ui.vertical(|ui| {
                    ui.set_width(CELL_WIDE);
                    ui.label(RichText::new(self.scheme.name).color(t.muted));
                    ui.add_space(theme::KIT_ROW_GAP);
                    if let Some(Draw(draw)) = &mut self.draw {
                        draw(ui);
                    }
                })
                .response
                .rect
            })
            .inner;
        let mut rect = egui::Rect::from_min_max(
            egui::Pos2::ZERO,
            egui::pos2(inner.right() + pad, inner.bottom() + pad),
        );
        ui.ctx().memory(|mem| {
            for layer_id in mem.areas().visible_layer_ids() {
                if layer_id.order != egui::Order::Background {
                    if let Some(area_rect) = mem.area_rect(layer_id.id) {
                        rect |= area_rect;
                    }
                }
            }
        });
        self.content = rect;
    }
}

pub struct Painted {
    pub scheme: &'static Scheme,
    harness: Harness<'static, CellApp>,
}

impl Painted {
    pub fn new(scheme: &'static Scheme) -> Self {
        let palette = scheme.palette;
        let pad = f32::from(theme::KIT_CARD_PAD);
        let shade = if scheme.dark {
            egui::Theme::Dark
        } else {
            egui::Theme::Light
        };
        let harness = Harness::builder()
            .with_size(egui::vec2(CELL_WIDE + pad * 2.0, CELL_HIGH))
            .with_theme(shade)
            .with_context_setup(move |ctx| {
                Window::setup(ctx);
                theme::install(ctx, palette);
            })
            .with_render_cursor(false)
            .build_eframe(move |_cc| CellApp {
                scheme,
                draw: None,
                content: egui::Rect::ZERO,
            });
        Painted { scheme, harness }
    }

    pub fn cell(&mut self, render: bool, draw: Draw) -> Result<Option<RgbaImage>, String> {
        let pad = f32::from(theme::KIT_CARD_PAD);
        self.harness.state_mut().draw = Some(draw);
        self.harness
            .set_size(egui::vec2(CELL_WIDE + pad * 2.0, CELL_HIGH));
        self.harness.run_ok();
        let size = self.harness.state().content.size().ceil();
        self.harness.set_size(size);
        self.harness.run_ok();
        if theme::tokens(&self.harness.ctx) != self.scheme.palette {
            return Err(format!("{} did not take its theme", self.scheme.name));
        }
        if render {
            self.harness.render().map(Some)
        } else {
            Ok(None)
        }
    }

    pub fn content_rect(&self) -> egui::Rect {
        self.harness.ctx.content_rect()
    }

    pub fn label_rect(&self, text: &str) -> egui::Rect {
        self.harness.get_by_label(text).rect()
    }

    pub fn inspect(
        &mut self,
        draw: Draw,
        check: impl FnOnce(&egui::Context, &egui::FullOutput, egui::Rect, &[crate::guard::AccessNode]),
    ) -> Result<(), String> {
        self.cell(false, draw)?;
        let nodes = crate::guard::nodes_of(&self.harness);
        check(
            &self.harness.ctx,
            self.harness.output(),
            self.content_rect(),
            &nodes,
        );
        Ok(())
    }
}
