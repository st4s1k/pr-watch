use crate::addrepo::AddRepo;
use crate::keys::{Act, DoubleShift, KeyTable, Keys};
use crate::look::Look;
use crate::prw::Prw;
use crate::search::{Search, Sources};
use crate::standalone::Standalone;
use crate::windowsdrawn::WindowsDrawn;
use eframe::egui::{self, Context, Frame, Key, ViewportClass, ViewportCommand};
use prw_ui::theme;
use std::collections::HashMap;

#[derive(Default)]
pub struct WindowHosts {
    pub focus: Option<Standalone>,
    pub add_repo: Option<Standalone>,
    pub search: Option<Standalone>,
    pub raise_main: bool,
    shifts: HashMap<Standalone, DoubleShift>,
}

impl WindowHosts {
    pub fn closed(&mut self, window: Standalone, add_repo: &mut Option<AddRepo>) {
        self.shifts.remove(&window);
        if self.focus == Some(window) {
            self.focus = None;
        }
        if self.search == Some(window) {
            self.search = None;
        }
        if self.add_repo == Some(window) {
            self.add_repo = None;
            if add_repo.as_ref().is_some_and(|dialog| !dialog.is_adding()) {
                *add_repo = None;
            }
        }
    }

    pub fn keep_only(&mut self, windows: &[Standalone]) {
        for host in [&mut self.add_repo, &mut self.search] {
            if host.is_some_and(|window| !windows.contains(&window)) {
                *host = None;
            }
        }
    }

    pub fn draw(
        &mut self,
        ctx: &Context,
        windows: &mut Vec<Standalone>,
        prw: &dyn Prw,
        look: &mut Look<'_>,
    ) -> WindowsDrawn {
        let mut drawn = WindowsDrawn::default();
        let mut closed = Vec::new();
        for window in windows.clone() {
            let focus = self.focus == Some(window);
            if focus {
                self.focus = None;
            }
            let mut close = false;
            ctx.show_viewport_immediate(window.viewport_id(), window.builder(), |ui, class| {
                if focus {
                    ui.ctx()
                        .send_viewport_cmd(ViewportCommand::Minimized(false));
                    ui.ctx().send_viewport_cmd(ViewportCommand::Focus);
                }
                let t = theme::tokens(ui.ctx());
                egui::CentralPanel::default()
                    .frame(Frame::new().fill(t.bg))
                    .show(ui, |ui| look.draw(ui, window.pane()));
                if self.add_repo == Some(window) {
                    if let Some(words) = AddRepo::show(ui.ctx(), &mut look.state.add_repo, prw) {
                        drawn.added = Some(words);
                    }
                    if look.state.add_repo.is_none() {
                        self.add_repo = None;
                    }
                }
                if self.search == Some(window) {
                    let sources = Sources::new(
                        &look.state.settings.keys.table,
                        look.state.my_prs.as_ref(),
                        look.state.read_at,
                        look.state.jira_signed_in,
                    );
                    if let Some(found) =
                        Search::show(ui.ctx(), &mut look.state.search, &sources, prw)
                    {
                        drawn.found = Some(found);
                    }
                    if look.state.search.is_none() {
                        self.search = None;
                    }
                }
                let reads = class != ViewportClass::EmbeddedWindow
                    && !look.state.settings.keys.is_recording()
                    && look.state.search.is_none();
                if reads {
                    let (doubled, acts) =
                        self.read_keys(ui.ctx(), window, &look.state.settings.keys.table);
                    if doubled || !acts.is_empty() {
                        *look.focused = Some(window.pane());
                    }
                    drawn.doubled |= doubled;
                    drawn.acts.extend(acts);
                }
                close = Self::close_asked(ui.ctx(), class);
            });
            if close {
                closed.push(window);
            }
        }
        for window in closed {
            windows.retain(|open| *open != window);
            self.closed(window, &mut look.state.add_repo);
            if *look.focused == Some(window.pane()) {
                *look.focused = None;
            }
        }
        drawn
    }

    pub fn read_keys(
        &mut self,
        ctx: &Context,
        window: Standalone,
        table: &KeyTable,
    ) -> (bool, Vec<Act>) {
        let shift = self.shifts.entry(window).or_default();
        let doubled = Keys::double_shift(ctx, shift);
        (doubled, Keys::pressed(ctx, table))
    }

    pub fn close_asked(ctx: &Context, class: ViewportClass) -> bool {
        ctx.input(|input| {
            let button =
                class != ViewportClass::EmbeddedWindow && input.viewport().close_requested();
            button || (input.modifiers.command && input.key_pressed(Key::W))
        })
    }
}
