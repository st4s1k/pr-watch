use crate::folds::Folds;
use crate::handsteps::HandView;
use crate::merged::{Can, DeployChip, Deployed, MergedList, MergedRow, Which};
use crate::mergedstate::MergedState;
use crate::metaline::Line;
use eframe::egui::{
    self, containers::Sides, Align, CursorIcon, Label, Layout, Pos2, Rect, RichText, Role, Sense,
    Ui, UiBuilder, Vec2, WidgetInfo,
};
use prw_ui::icons::Icon;
use prw_ui::{parts, theme, widgets, widgets::FoldNote};

const BRANCH_GONE: &str = " \u{b7} branch deleted";
const BRANCH_GONE_WORD: &str = "branch deleted";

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
        let was_open = *open;
        let high = if narrow && was_open {
            theme::HEAD_ROW * 2.0
        } else {
            theme::HEAD_ROW
        };
        let (rect, _) =
            ui.allocate_exact_size(Vec2::new(ui.available_width(), high), Sense::hover());
        widgets::head_ground(ui, rect, t.head);
        let inner = rect.shrink2(Vec2::new(theme::PAD, theme::NO_GAP));
        let mut child = ui.new_child(
            UiBuilder::new()
                .max_rect(inner)
                .layout(Layout::top_down(Align::Min)),
        );
        child.spacing_mut().item_spacing.y = theme::NO_GAP;
        let go = if narrow {
            self.heading_over_links(&mut child, count, open, was_open)
        } else {
            self.heading_beside_links(&mut child, count, open, was_open)
        };
        ui.painter().hline(
            rect.x_range(),
            if t.shapes.head_line == theme::HeadLine::Bottom {
                rect.bottom()
            } else {
                rect.top()
            },
            egui::Stroke::new(theme::KIT_STROKE, t.edge),
        );
        go
    }

    fn heading_beside_links(
        &self,
        ui: &mut Ui,
        count: usize,
        open: &mut bool,
        links_open: bool,
    ) -> Option<MergedGo> {
        Sides::new()
            .shrink_left()
            .show(
                ui,
                |ui| self.title_words(ui, count, open),
                |ui| {
                    if !links_open {
                        return None;
                    }
                    ui.spacing_mut().item_spacing.x = theme::WIDE_GAP;
                    let clear = self.clear_link(ui);
                    self.branches_link(ui).or(clear)
                },
            )
            .1
    }

    fn heading_over_links(
        &self,
        ui: &mut Ui,
        count: usize,
        open: &mut bool,
        links_open: bool,
    ) -> Option<MergedGo> {
        ui.horizontal(|ui| {
            ui.set_min_height(theme::HEAD_ROW);
            self.title_words(ui, count, open);
        });
        if !links_open {
            return None;
        }
        ui.horizontal(|ui| {
            ui.set_min_height(theme::HEAD_ROW);
            ui.spacing_mut().item_spacing.x = theme::WIDE_GAP;
            ui.add_space((self.indent - theme::PAD).max(theme::NO_GAP));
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
        ui.spacing_mut().item_spacing.x = theme::TIGHT_GAP;
        let (caret_rect, caret_response) =
            ui.allocate_exact_size(Vec2::new(theme::CARET, theme::HEAD_ROW), Sense::click());
        widgets::caret(ui, caret_rect.center(), *open);
        caret_response.widget_info(|| {
            WidgetInfo::selected(Role::Button, ui.is_enabled(), *open, &self.list.heading)
        });
        ui.spacing_mut().item_spacing.x = theme::SMALL_GAP;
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
        let room = (width - self.indent - theme::PAD).max(theme::NO_GAP);
        let pitch = theme::ROW - theme::ROW_GAP;
        let first_cy = theme::TIGHT_GAP + pitch / 2.0;
        let second_cy = first_cy + pitch;
        let third_cy = second_cy + pitch;
        let refusal_why = self.state.refusal(&row.key).or(row.refused.as_deref());
        let refusal = refusal_why.map(|why| {
            ui.painter()
                .layout(why.to_string(), theme::regular(theme::BODY), t.red, room)
        });
        let height = match &refusal {
            Some(galley) => {
                let first_h = galley.rows.first().map_or(pitch, |r| r.height());
                let refusal_top = third_cy - first_h / 2.0;
                refusal_top + galley.size().y + theme::ROW_GAP + theme::TIGHT_GAP
            }
            None => theme::ROW * 2.0 - theme::TIGHT_GAP,
        };
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, height), Sense::hover());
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
        let acts_shown = hot || deleting;
        let title_room = if acts_shown {
            (room - acts_width).max(theme::NO_GAP)
        } else {
            room
        };
        Self::title(ui, row, left, rect.top() + first_cy, pitch, title_room);
        Self::meta_line(ui, row, left, rect.top() + second_cy, pitch, room);
        if acts_shown {
            let acts = Rect::from_min_max(
                Pos2::new(rect.right() - theme::PAD - acts_width, rect.top()),
                Pos2::new(rect.right() - theme::PAD, rect.top() + theme::ROW),
            );
            go = Self::acts(ui, row, acts, label.as_deref(), deleting).or(go);
        }
        if let (Some(why), Some(galley)) = (refusal_why, refusal) {
            let first_h = galley.rows.first().map_or(pitch, |r| r.height());
            let at = Pos2::new(left, rect.top() + third_cy - first_h / 2.0);
            let refusal_rect = Rect::from_min_size(at, galley.size());
            let id = ui.make_persistent_id(("merged-refusal", &row.key));
            ui.interact(refusal_rect, id, Sense::hover())
                .widget_info(|| WidgetInfo::labeled(Role::Label, true, why));
            ui.painter().galley(at, galley, t.red);
        }
        go
    }

    fn title(ui: &mut Ui, row: &MergedRow, left: f32, cy: f32, pitch: f32, title_room: f32) {
        let t = theme::tokens(ui.ctx());
        let title = widgets::truncated(
            ui,
            &row.title,
            theme::regular(theme::BODY),
            t.text,
            title_room,
        );
        let title_rect = Rect::from_min_size(
            Pos2::new(left, cy - pitch / 2.0),
            Vec2::new(title.size().x, pitch),
        );
        let id = ui.make_persistent_id(("merged-title", &row.key));
        let label = ui.interact(title_rect, id, Sense::hover());
        label.widget_info(|| WidgetInfo::labeled(Role::Label, true, &row.title));
        let cut = title.elided;
        ui.painter()
            .galley(Pos2::new(left, cy - title.size().y / 2.0), title, t.text);
        if cut {
            label.on_hover_text(&row.title);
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
        let mut words = format!("{} #{}", row.repo, row.number);
        if !row.meta.is_empty() {
            words.push_str(" \u{b7} ");
            words.push_str(&row.meta);
        }
        words.extend(row.deploys.iter().map(DeployChip::words));
        if row.gone {
            words.push_str(BRANCH_GONE);
        }
        words
    }

    fn meta_line(ui: &mut Ui, row: &MergedRow, left: f32, cy: f32, pitch: f32, room: f32) {
        let t = theme::tokens(ui.ctx());
        let body = theme::regular(theme::BODY);
        let measure = |text: &str| parts::text_width(ui.ctx(), text, body.clone());
        let has_url = !row.url.is_empty();
        let link_ink = if has_url { t.blue } else { t.muted };
        let num_link = widgets::link_words(&format!("#{}", row.number), has_url);
        let full_link = widgets::link_words(&format!("{} #{}", row.repo, row.number), has_url);
        let meta_parts: Vec<&str> = row
            .meta
            .split(" \u{b7} ")
            .filter(|part| !part.is_empty())
            .collect();
        let dot_w = measure(" \u{b7} ");
        let kept_w = measure(&num_link)
            + meta_parts
                .iter()
                .map(|part| dot_w + measure(part))
                .sum::<f32>();
        let repo_space_w = measure(&format!("{} ", row.repo));
        let meta_rect =
            Rect::from_min_size(Pos2::new(left, cy - pitch / 2.0), Vec2::new(room, pitch));
        let meta_id = ui.make_persistent_id(("merged-meta", &row.key));
        let said = ui.interact(meta_rect, meta_id, Sense::hover());
        said.widget_info(|| WidgetInfo::labeled(Role::Label, true, Self::meta_words(row)));
        let mut line = Line::of(ui, left, left + room, cy);
        let mut meta_cut = false;
        if repo_space_w + kept_w <= room + 0.01 {
            line.link(full_link, &row.url, ("merged-link", &row.key));
        } else {
            let repo_room = (room - kept_w).max(theme::NO_GAP);
            meta_cut |= line.put_repo(&row.repo, body.clone(), link_ink, repo_room);
            line.link(num_link, &row.url, ("merged-link", &row.key));
        }
        for part in meta_parts {
            if !line.dot_put(part, body.clone(), t.muted) {
                meta_cut = true;
            }
        }
        for chip in &row.deploys {
            let color = match chip.state {
                Deployed::Yes => t.green,
                Deployed::No => t.faint,
                Deployed::Unknown => t.muted,
            };
            let words = format!("{} {}", chip.name, chip.mark());
            if !line.dot_put(words, body.clone(), color) {
                meta_cut = true;
            }
        }
        if row.gone && !line.dot_put(BRANCH_GONE_WORD, body, t.faint) {
            meta_cut = true;
        }
        let unread = row
            .deploys
            .iter()
            .filter(|chip| chip.state == Deployed::Unknown)
            .map(|chip| format!("{}: {}", chip.name, chip.why));
        let line_text = if meta_cut {
            Some(Self::meta_words(row))
        } else {
            row.by.clone()
        };
        let hover: Vec<String> = line_text.into_iter().chain(unread).collect();
        if !hover.is_empty() {
            said.on_hover_text(hover.join("\n"));
        }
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
