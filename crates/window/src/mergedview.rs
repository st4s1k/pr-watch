use crate::folds::Folds;
use crate::handsteps::HandView;
use crate::merged::{Can, DeployChip, Deployed, MergedList, MergedRow, Which};
use crate::mergedstate::MergedState;
use eframe::egui::{
    self, containers::Sides, text::LayoutJob, Align, CursorIcon, Frame, Label, Layout, Margin,
    OpenUrl, Pos2, Rect, RichText, Role, Sense, TextFormat, Ui, UiBuilder, Vec2, WidgetInfo,
};
use prw_ui::icons::Icon;
use prw_ui::theme;
use prw_ui::widgets::{self, FoldNote};

const BRANCH_GONE: &str = " \u{b7} branch deleted";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MergedGo {
    Remove(String),
    Clear(Which),
    Branch(String),
    Branches(Which),
    Hand(String, String, bool),
}

pub struct MergedView<'a> {
    pub which: Which,
    pub list: &'a MergedList,
    pub state: &'a MergedState,
    pub folds: &'a mut Folds,
    pub indent: f32,
}

impl MergedView<'_> {
    pub fn ui(&mut self, ui: &mut Ui) -> Option<MergedGo> {
        crate::profile_fn!();
        let state = self.state;
        let (rows, older): (Vec<&MergedRow>, Vec<&MergedRow>) = (
            self.list
                .rows
                .iter()
                .filter(|row| !state.is_removed(&row.key))
                .collect(),
            self.list
                .older
                .iter()
                .filter(|row| !state.is_removed(&row.key))
                .collect(),
        );
        if rows.is_empty() && older.is_empty() {
            return None;
        }
        let heading_id = format!("{}-heading", self.which.key());
        let heading_key = Folds::merged(&heading_id);
        let before = self.folds.open(&heading_key, true);
        let mut open = before;
        let mut go = self.heading(ui, rows.len(), &mut open);
        if open != before {
            self.folds.keep(&heading_key, open);
        }
        if !open {
            return go;
        }
        for row in &rows {
            go = self.entry(ui, row).or(go);
        }
        if let Some(word) = self.list.older_word.as_ref().filter(|_| !older.is_empty()) {
            let key = Folds::merged(self.which.key());
            let before = self.folds.open(&key, false);
            let mut open = before;
            let words = format!(
                "{} more {}",
                older.len(),
                word.split_once("more ")
                    .map_or(word.as_str(), |(_, rest)| rest)
            );
            widgets::fold_header(ui, &words, "", FoldNote::default(), None, &mut open);
            if open != before {
                self.folds.keep(&key, open);
            }
            if open {
                for row in &older {
                    go = self.entry(ui, row).or(go);
                }
            }
        } else {
            for row in &older {
                go = self.entry(ui, row).or(go);
            }
        }
        go
    }

    fn entry(&mut self, ui: &mut Ui, row: &MergedRow) -> Option<MergedGo> {
        let go = self.row(ui, row);
        let Some(hand) = row.hand.as_ref() else {
            return go;
        };
        let ticked = HandView {
            key: &row.key,
            hand,
            indent: self.indent,
            number: Some(row.number),
        }
        .ui(ui, self.folds);
        match ticked {
            Some((step, on)) => Some(MergedGo::Hand(row.key.clone(), step, on)),
            None => go,
        }
    }

    fn heading(&self, ui: &mut Ui, count: usize, open: &mut bool) -> Option<MergedGo> {
        let t = theme::tokens(ui.ctx());
        let narrow = ui.available_width() < theme::ROW_BREAK;
        let shown = Frame::new()
            .fill(t.head)
            .inner_margin(Margin::symmetric(theme::PAD_MARGIN, theme::NO_MARGIN))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.set_min_height(theme::HEAD_ROW);
                if narrow {
                    self.heading_over_links(ui, count, open)
                } else {
                    self.heading_beside_links(ui, count, open)
                }
            });
        let rect = shown.response.rect;
        ui.painter().hline(
            rect.x_range(),
            if t.shapes.head_line == theme::HeadLine::Bottom {
                rect.bottom()
            } else {
                rect.top()
            },
            egui::Stroke::new(theme::KIT_STROKE, t.edge),
        );
        shown.inner
    }

    fn heading_beside_links(&self, ui: &mut Ui, count: usize, open: &mut bool) -> Option<MergedGo> {
        let links_open = *open;
        Sides::new()
            .shrink_left()
            .show(
                ui,
                |ui| self.title_words(ui, count, open),
                |ui| {
                    if !links_open {
                        return None;
                    }
                    let clear = self.clear_link(ui);
                    self.branches_link(ui).or(clear)
                },
            )
            .1
    }

    fn heading_over_links(&self, ui: &mut Ui, count: usize, open: &mut bool) -> Option<MergedGo> {
        ui.horizontal(|ui| {
            ui.set_min_height(theme::HEAD_ROW);
            self.title_words(ui, count, open);
        });
        if !*open {
            return None;
        }
        ui.horizontal(|ui| {
            ui.set_min_height(theme::HEAD_ROW);
            ui.add_space(theme::CARET + theme::SMALL_GAP + theme::ICON + theme::SMALL_GAP);
            let branches = self.branches_link(ui);
            self.clear_link(ui).or(branches)
        })
        .inner
    }

    fn title_words(&self, ui: &mut Ui, count: usize, open: &mut bool) {
        let t = theme::tokens(ui.ctx());
        let name = RichText::new(&self.list.heading)
            .font(theme::semibold(t.head_size()))
            .color(t.text);
        let number = RichText::new(count.to_string())
            .font(theme::regular(theme::BODY))
            .color(t.muted);
        ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
        let (caret_rect, caret_response) =
            ui.allocate_exact_size(Vec2::new(theme::CARET, theme::HEAD_ROW), Sense::click());
        widgets::caret(ui, caret_rect.center(), *open);
        caret_response.widget_info(|| {
            WidgetInfo::selected(Role::Button, ui.is_enabled(), *open, &self.list.heading)
        });
        let icon = ui.add(
            Icon::Merge
                .image(theme::ICON)
                .tint(t.violet)
                .sense(Sense::click()),
        );
        ui.spacing_mut().item_spacing.x = theme::PAD;
        let heading = ui.add(Label::new(name).truncate().sense(Sense::click()));
        let number = ui.add(Label::new(number).sense(Sense::click()));
        heading.widget_info(|| {
            WidgetInfo::labeled(
                Role::Heading,
                true,
                format_args!("{} {count}", self.list.heading),
            )
        });
        let clicked = caret_response
            .on_hover_cursor(CursorIcon::PointingHand)
            .clicked()
            || icon.on_hover_cursor(CursorIcon::PointingHand).clicked()
            || heading.on_hover_cursor(CursorIcon::PointingHand).clicked()
            || number.on_hover_cursor(CursorIcon::PointingHand).clicked();
        if clicked {
            *open = !*open;
        }
    }

    fn clear_link(&self, ui: &mut Ui) -> Option<MergedGo> {
        widgets::link(ui, "Clear all", false)
            .on_hover_text("Takes them all off this page; nothing changes on GitHub")
            .clicked()
            .then_some(MergedGo::Clear(self.which))
    }

    fn branches_link(&self, ui: &mut Ui) -> Option<MergedGo> {
        self.list.bulk.as_ref()?;
        let running = self.state.is_deleting_all(self.which);
        let words = if running {
            "Deleting\u{2026}"
        } else {
            "Delete merged branches\u{2026}"
        };
        let bulk = ui
            .add_enabled_ui(!running, |ui| widgets::link(ui, words, false))
            .inner;
        bulk.clicked().then_some(MergedGo::Branches(self.which))
    }

    fn row(&self, ui: &mut Ui, row: &MergedRow) -> Option<MergedGo> {
        crate::profile_fn!();
        let t = theme::tokens(ui.ctx());
        let mut go = None;
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(width, theme::ROW * 2.0 - theme::TIGHT_GAP),
            Sense::hover(),
        );
        let hot = ui.rect_contains_pointer(rect) || theme::forced_hover(ui.ctx());
        if hot {
            ui.painter().rect_filled(rect, 0.0, t.hover);
        }
        let deleting = self.state.is_deleting(&row.key);
        let label = Self::delete_label(row, deleting);
        let acts_width = theme::SMALL_GAP * 2.0
            + theme::ICON_BUTTON.x
            + label.as_ref().map_or(0.0, |label| {
                ui.painter()
                    .layout_no_wrap(label.clone(), theme::regular(theme::BODY), t.red)
                    .size()
                    .x
            });
        let left = rect.left() + self.indent;
        let top = rect.top() + theme::TIGHT_GAP;
        let room = (rect.width() - self.indent - theme::PAD).max(theme::NO_GAP);
        let acts_shown = hot || deleting;
        let title_room = if acts_shown {
            (room - acts_width).max(theme::NO_GAP)
        } else {
            room
        };
        Self::title(ui, row, Pos2::new(left, top), title_room);
        let meta = Self::meta(ui, row, room);
        let meta_cut = meta.elided;
        let meta_rect = Rect::from_min_size(
            Pos2::new(left, top + theme::ROW - theme::TIGHT_GAP),
            meta.size(),
        );
        let meta_id = ui.make_persistent_id(("merged-meta", &row.key));
        let said = ui.interact(meta_rect, meta_id, Sense::hover());
        said.widget_info(|| WidgetInfo::labeled(Role::Label, true, Self::meta_words(row)));
        ui.painter().galley(meta_rect.min, meta, t.muted);
        let unread = row
            .deploys
            .iter()
            .filter(|chip| chip.state == Deployed::Unknown)
            .map(|chip| format!("{}: {}", chip.name, chip.why));
        let line = if meta_cut {
            Some(Self::meta_words(row))
        } else {
            row.by.clone()
        };
        let hover: Vec<String> = line.into_iter().chain(unread).collect();
        if !hover.is_empty() {
            said.on_hover_text(hover.join("\n"));
        }
        if acts_shown {
            let acts = Rect::from_min_max(
                Pos2::new(rect.right() - theme::PAD - acts_width, rect.top()),
                Pos2::new(rect.right() - theme::PAD, rect.top() + theme::ROW),
            );
            go = Self::acts(ui, row, acts, label.as_deref(), deleting).or(go);
        }
        if let Some(why) = self.state.refusal(&row.key).or(row.refused.as_deref()) {
            ui.horizontal(|ui| {
                ui.set_max_width(width - theme::PAD);
                ui.add_space(self.indent);
                ui.add(Label::new(RichText::new(why).color(t.red)).wrap());
            });
        }
        go
    }

    fn title(ui: &mut Ui, row: &MergedRow, at: Pos2, title_room: f32) {
        let t = theme::tokens(ui.ctx());
        let (left, top) = (at.x, at.y);
        let hovered_title = ui.rect_contains_pointer(Rect::from_min_size(
            Pos2::new(left, top),
            Vec2::new(title_room, theme::ROW - theme::TIGHT_GAP),
        ));
        let ink = if hovered_title { t.blue } else { t.text };
        let title =
            widgets::truncated(ui, &row.title, theme::regular(theme::BODY), ink, title_room);
        let title_rect = Rect::from_min_size(
            Pos2::new(left, top),
            Vec2::new(title.size().x, theme::ROW - theme::TIGHT_GAP),
        );
        let id = ui.make_persistent_id(("merged-title", &row.key));
        let link = ui.interact(title_rect, id, Sense::click());
        link.widget_info(|| WidgetInfo::labeled(Role::Link, true, &row.title));
        let cut = title.elided;
        ui.painter().galley(
            Pos2::new(left, title_rect.center().y - title.size().y / 2.0),
            title,
            ink,
        );
        let link = if cut {
            link.on_hover_text(&row.title)
        } else {
            link
        };
        if link.on_hover_cursor(CursorIcon::PointingHand).clicked() {
            ui.ctx().open_url(OpenUrl::new_tab(&row.url));
        }
    }

    fn delete_label(row: &MergedRow, deleting: bool) -> Option<String> {
        let delete = row.delete.as_ref()?;
        if deleting {
            return Some("Deleting\u{2026}".into());
        }
        (delete.can != Can::No).then(|| delete.label.clone())
    }

    fn meta_words(row: &MergedRow) -> String {
        let mut words = format!("{} {}", row.repo, row.meta);
        words.extend(row.deploys.iter().map(DeployChip::words));
        if row.gone {
            words.push_str(BRANCH_GONE);
        }
        words
    }

    fn meta(ui: &Ui, row: &MergedRow, width: f32) -> std::sync::Arc<egui::Galley> {
        let t = theme::tokens(ui.ctx());
        let mut job = LayoutJob::default();
        job.append(
            &row.repo,
            0.0,
            TextFormat::simple(theme::semibold(theme::BODY), t.muted),
        );
        job.append(
            &format!(" {}", row.meta),
            0.0,
            TextFormat::simple(theme::regular(theme::BODY), t.muted),
        );
        for chip in &row.deploys {
            let color = match chip.state {
                Deployed::Yes => t.green,
                Deployed::No => t.faint,
                Deployed::Unknown => t.muted,
            };
            job.append(
                &chip.words(),
                0.0,
                TextFormat::simple(theme::regular(theme::BODY), color),
            );
        }
        if row.gone {
            job.append(
                BRANCH_GONE,
                0.0,
                TextFormat::simple(theme::regular(theme::BODY), t.faint),
            );
        }
        job.wrap.max_width = width.max(theme::NO_GAP);
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        ui.painter().layout_job(job)
    }

    fn acts(
        ui: &mut Ui,
        row: &MergedRow,
        rect: Rect,
        label: Option<&str>,
        deleting: bool,
    ) -> Option<MergedGo> {
        let mut go = None;
        let mut acts = ui.new_child(
            UiBuilder::new()
                .max_rect(rect)
                .layout(Layout::right_to_left(Align::Center))
                .id_salt(("merged-row-acts", &row.key)),
        );
        let name = format!("Remove {} from this page", row.key);
        if widgets::icon_button(&mut acts, Icon::Cross, &name, false).clicked() {
            go = Some(MergedGo::Remove(row.key.clone()));
        }
        if let (Some(label), Some(delete)) = (label, row.delete.as_ref()) {
            let works = delete.can == Can::Offer && !deleting;
            let response = acts
                .add_enabled_ui(works, |ui| widgets::stop_link(ui, label))
                .inner;
            let response = if deleting {
                response
            } else {
                response.on_hover_text(&delete.tip)
            };
            if works && response.clicked() {
                go = Some(MergedGo::Branch(row.key.clone()));
            }
        }
        go
    }
}
