#[cfg(target_os = "macos")]
use crate::macpanel::MacPanel;
use crate::panelhandover::{Handed, PanelHandover, PanelSaid};
use crate::panelstate::PanelState;
use crate::tray::Click;
use eframe::egui::mutex::Mutex;
use eframe::egui::{Context, Pos2, Vec2, ViewportBuilder, ViewportCommand, ViewportId};
use prw_ui::theme;
use std::sync::Arc;

pub struct PanelWindow {
    spot: Pos2,
    handover: Arc<Mutex<PanelHandover>>,
    #[cfg(target_os = "macos")]
    mac: MacPanel,
}

impl Default for PanelWindow {
    fn default() -> Self {
        #[cfg(target_os = "macos")]
        {
            Self::with_mac_panel(MacPanel::new(Self::TITLE))
        }
        #[cfg(not(target_os = "macos"))]
        {
            PanelWindow {
                spot: Pos2::ZERO,
                handover: Arc::default(),
            }
        }
    }
}

impl PanelWindow {
    pub const TITLE: &'static str = "PR Watch Panel";

    #[cfg(target_os = "macos")]
    pub fn with_mac_panel(mac: MacPanel) -> Self {
        let handover = Arc::new(Mutex::new(PanelHandover::default()));
        handover.lock().set_status_pressing(mac.status_pressing());
        PanelWindow {
            spot: Pos2::ZERO,
            handover,
            mac,
        }
    }

    fn id() -> ViewportId {
        ViewportId::from_hash_of("prw menu-bar panel")
    }

    #[cfg(target_os = "macos")]
    pub fn set_status_window(&mut self, window: Option<isize>) {
        self.mac.set_status_window(window);
    }

    pub fn closed(&mut self) {
        #[cfg(target_os = "macos")]
        self.mac.close();
    }

    pub fn place(&mut self, click: Click, ctx: &Context) {
        let scale = click
            .display
            .map(|display| display.scale)
            .filter(|scale| scale.is_finite() && *scale > 0.0)
            .unwrap_or_else(|| ctx.pixels_per_point());
        let icon_middle = (click.x + click.width / 2.0) / scale;
        let x = icon_middle - theme::PANEL_WIDTH / 2.0;
        let clamped_x = if let Some(display) = click.display {
            let left = display.x / scale + theme::PANEL_EDGE;
            let right =
                (display.x + display.width) / scale - theme::PANEL_WIDTH - theme::PANEL_EDGE;
            x.min(right).max(left)
        } else {
            let mut x = x;
            if let Some(screen) = ctx.input(|i| i.viewport().monitor_size) {
                x = x.min(screen.x - theme::PANEL_WIDTH - theme::PANEL_EDGE);
            }
            x.max(theme::PANEL_EDGE)
        };
        self.spot = Pos2::new(
            clamped_x,
            (click.y + click.height) / scale + theme::PANEL_GAP,
        );
    }

    pub fn said(&mut self) -> PanelSaid {
        let mut handover = self.handover.lock();
        #[cfg(target_os = "macos")]
        if self.mac.take_dismissed() {
            handover.dismiss_outside();
        }
        handover.take()
    }

    pub fn show(&mut self, ctx: &Context, state: &PanelState, checking: bool) {
        crate::profile_fn!();
        if ctx.cumulative_pass_nr() == 0 || (!state.open && ctx.embed_viewports()) {
            return;
        }
        let handed = self.handover.lock().hand(state, checking);
        let builder = ViewportBuilder::default()
            .with_title(Self::TITLE)
            .with_inner_size(Vec2::splat(theme::PANEL_WIDTH))
            .with_decorations(false)
            .with_resizable(false)
            .with_always_on_top()
            .with_taskbar(false)
            .with_visible(state.open);
        #[cfg(target_os = "macos")]
        let builder = builder.with_active(false);
        let handover = Arc::clone(&self.handover);
        ctx.show_viewport_deferred(Self::id(), builder, move |ui, _| {
            handover.lock().draw(ui);
        });
        #[cfg(target_os = "macos")]
        {
            if state.open {
                if handed == Handed::Opened {
                    ctx.send_viewport_cmd_to(Self::id(), ViewportCommand::OuterPosition(self.spot));
                    self.mac.open(ctx);
                    ctx.request_repaint_of(ViewportId::ROOT);
                } else {
                    self.mac.sync_open(ctx);
                }
            } else if self.mac.is_active() {
                self.mac.close();
            }
        }
        #[cfg(not(target_os = "macos"))]
        if handed == Handed::Opened {
            ctx.send_viewport_cmd_to(Self::id(), ViewportCommand::OuterPosition(self.spot));
            ctx.send_viewport_cmd_to(Self::id(), ViewportCommand::Focus);
        }
        if handed != Handed::Same {
            ctx.request_repaint_of(Self::id());
        }
    }
}
