// The menu-bar panel's window: a second egui viewport of the same app, no frame, over the other windows, under the icon that was
// clicked and kept on its screen. It shuts on Escape and when another window takes the focus, as the Swift panel did. Its
// picture is `PanelView`; this only places it and watches it.
use crate::panelstate::{PanelGo, PanelState};
use crate::panelview::PanelView;
use crate::tray::Click;
use eframe::egui::{self, Context, Key, Pos2, Vec2, ViewportBuilder, ViewportCommand, ViewportId};
use prw_ui::theme;

/// A press of the icon within this many seconds of the panel shutting is the press that shut it (a click outside the panel
/// takes its focus away first): it opens nothing.
const REOPEN_AFTER: f64 = 0.3;

/// What the panel's window gave in one frame.
pub struct PanelShown {
    pub go: Option<PanelGo>,
    pub close: bool,
}

/// Where the panel stands and what it has seen of its focus.
pub struct PanelWindow {
    spot: Pos2,
    height: f32,
    seen_focus: bool,
    closed_at: f64,
}

impl Default for PanelWindow {
    fn default() -> Self {
        PanelWindow {
            spot: Pos2::ZERO,
            height: theme::PANEL_WIDTH,
            seen_focus: false,
            closed_at: f64::NEG_INFINITY,
        }
    }
}

impl PanelWindow {
    /// Whether a click on the icon at `now` is the one that shut the panel.
    pub fn just_closed(&self, now: f64) -> bool {
        now - self.closed_at < REOPEN_AFTER
    }

    /// The panel shut at `now`.
    pub fn closed(&mut self, now: f64) {
        self.closed_at = now;
        self.seen_focus = false;
    }

    /// Stands under the icon `click` names, centred on it and kept `PANEL_EDGE` inside the screen.
    pub fn place(&mut self, click: Click, ctx: &Context) {
        let scale = ctx.pixels_per_point();
        let screen = ctx.input(|i| i.viewport().monitor_size);
        let icon_middle = (click.x + click.width / 2.0) / scale;
        let mut x = icon_middle - theme::PANEL_WIDTH / 2.0;
        if let Some(screen) = screen {
            x = x.min(screen.x - theme::PANEL_WIDTH - theme::PANEL_EDGE);
        }
        self.spot = Pos2::new(
            x.max(theme::PANEL_EDGE),
            (click.y + click.height) / scale + theme::PANEL_GAP,
        );
        self.seen_focus = false;
    }

    /// Draws the panel in its window for this frame.
    pub fn show(&mut self, ctx: &Context, state: &PanelState, checking: bool) -> PanelShown {
        crate::profile_fn!();
        let builder = ViewportBuilder::default()
            .with_title("PR Watch")
            .with_inner_size(Vec2::new(theme::PANEL_WIDTH, self.height))
            .with_position(self.spot)
            .with_decorations(false)
            .with_resizable(false)
            .with_always_on_top()
            .with_taskbar(false);
        let (mut seen, mut height) = (self.seen_focus, self.height);
        let mut close = false;
        let mut go = None;
        ctx.show_viewport_immediate(
            ViewportId::from_hash_of("prw menu-bar panel"),
            builder,
            |ui, _| {
                go = PanelView::show(ui, state, checking);
                let (focused, escape, asked) = ui.input(|i| {
                    (
                        i.viewport().focused,
                        i.key_pressed(Key::Escape),
                        i.viewport().close_requested(),
                    )
                });
                match focused {
                    Some(true) => seen = true,
                    Some(false) if seen => close = true,
                    _ => {}
                }
                close |= escape || asked;
                let wanted = ui.min_rect().height();
                if (wanted - height).abs() > 0.5 {
                    height = wanted;
                    ui.ctx()
                        .send_viewport_cmd(ViewportCommand::InnerSize(egui::vec2(
                            theme::PANEL_WIDTH,
                            wanted,
                        )));
                }
            },
        );
        self.seen_focus = seen;
        self.height = height;
        PanelShown { go, close }
    }
}
