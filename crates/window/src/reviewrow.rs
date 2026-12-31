use crate::lastread::{fit_review_row, KeptAge, LastReadUi, ReviewRowWidths};
use crate::metaline::Line;
use crate::reviews::{CardToneUi, Checks, ReviewRow, RowKindUi, Said};
use crate::rowactions::{allocate_detail, paint_detail};
use eframe::egui::{
    self, Pos2, Rect, Response, Role, Sense, Stroke, Ui, UiBuilder, Vec2, WidgetInfo,
};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Tone};
use prw_ui::{parts, widgets};

const LINES: f32 = 2.0;

pub struct ReviewRowView<'a> {
    pub row: &'a ReviewRow,
    pub now: i64,
    pub picked: bool,
}

pub struct ReviewRowDrawn {
    pub response: Response,
    pub detail: bool,
}

impl ReviewRowView<'_> {
    pub fn text_left() -> f32 {
        theme::PAD + theme::CARET + theme::CARET + theme::SMALL_GAP
    }

    pub fn blocker(row: &ReviewRow) -> Option<&'static str> {
        let has_conflict = row.words.to_ascii_lowercase().contains("conflict")
            || row.card.as_ref().is_some_and(|card| {
                card.pills
                    .iter()
                    .any(|pill| pill.words.to_ascii_lowercase().contains("conflict"))
            });
        if has_conflict {
            Some("Conflict")
        } else if row.checks == Checks::Red {
            Some("CI failed")
        } else {
            None
        }
    }

    pub fn show(&self, ui: &mut Ui) -> ReviewRowDrawn {
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        let high = theme::REVIEW_ROW;
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(ui.available_width(), high), Sense::click());
        response.widget_info(|| WidgetInfo::selected(Role::Button, true, self.picked, row.label()));
        let row_hovered =
            response.hovered() || ui.rect_contains_pointer(rect) || theme::forced_hover(ui.ctx());
        if self.picked {
            ui.painter()
                .add(prw_ui::widgets::picked_shape_in(ui, rect, theme::NO_GAP));
        } else if row_hovered {
            ui.painter().rect_filled(rect, 0.0, t.hover);
        }
        ui.painter().hline(
            rect.x_range(),
            rect.bottom(),
            Stroke::new(theme::KIT_STROKE, t.hair),
        );
        let pad_y = (high - theme::ROW * LINES) / 2.0;
        let first = rect.top() + pad_y + theme::ROW / 2.0;
        let second = first + theme::ROW;
        let mark_at = rect.left() + theme::PAD + theme::CARET + theme::CARET / 2.0;
        widgets::mark(ui, Pos2::new(mark_at, first), row.mark.mark());
        let left = rect.left() + Self::text_left();
        let detail_cell = Rect::from_center_size(
            Pos2::new(
                rect.right() - theme::PAD - theme::ICON_BUTTON.x / 2.0,
                rect.center().y,
            ),
            theme::ICON_BUTTON,
        );
        let detail_slot = {
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(detail_cell)
                    .id_salt(("review-detail", &row.key)),
            );
            allocate_detail(&mut child, &row.key)
        };
        let reveal = self.picked || row_hovered || response.has_focus() || detail_slot.focused();
        let detail = {
            let mut child = ui.new_child(
                UiBuilder::new()
                    .max_rect(detail_cell)
                    .id_salt(("review-detail-paint", &row.key)),
            );
            paint_detail(&mut child, detail_slot, &row.key, reveal).clicked()
        };
        let right = detail_cell.left() - theme::WIDE_GAP;
        let title_right = self.tag_strip(ui, left, right, first);
        let title_cut = self.title(ui, left, title_right, first);
        let details_cut = self.details(ui, left, right, second);
        let mut hover_lines: Vec<String> = Vec::new();
        if title_cut {
            hover_lines.push(row.title.clone());
        }
        if details_cut {
            let whose = row
                .by()
                .map_or_else(String::new, |by| format!(" \u{b7} {by}"));
            hover_lines.push(format!("{} #{}{whose}", row.repo, row.number));
        }
        if let Some(size) = row.size() {
            hover_lines.push(size);
        }
        let on_tag = Self::tag(row).is_some_and(|tag| tag.words == row.words);
        if !row.words.is_empty() && !on_tag {
            hover_lines.push(row.words.clone());
        }
        let response = widgets::tooltip(response, &hover_lines.join("\n"));
        ReviewRowDrawn { response, detail }
    }

    pub(crate) fn tag(row: &ReviewRow) -> Option<&Said> {
        row.tag.as_ref().filter(|tag| !tag.words.is_empty())
    }

    pub(crate) fn tag_pill(ui: &mut Ui, tag: &Said) {
        let drawn = parts::pill(ui, &tag.words, tag.tone.pill(), false);
        if !tag.tip.is_empty() {
            widgets::tooltip(drawn, &tag.tip);
        }
    }

    fn tag_strip(&self, ui: &mut Ui, left: f32, right: f32, cy: f32) -> f32 {
        let Some(tag) = Self::tag(self.row) else {
            return right;
        };
        let room = (right - left).max(0.0);
        if room <= 0.0 {
            return right;
        }
        let t = theme::tokens(ui.ctx());
        let colour = tag.tone.tone().colour(t);
        let galley = widgets::truncated(ui, &tag.words, theme::semibold(theme::BODY), colour, room);
        let size = galley.size();
        let cut = galley.elided;
        let x = (right - size.x).max(left);
        let rect = Rect::from_min_size(Pos2::new(x, cy - size.y / 2.0), size);
        ui.painter().galley(rect.min, galley, colour);
        let resp = ui.interact(
            rect,
            ui.scope_id().with(("review-tag", &self.row.key)),
            Sense::hover(),
        );
        resp.widget_info(|| WidgetInfo::labeled(Role::Label, ui.is_enabled(), tag.words.as_str()));
        let tip = if !tag.tip.is_empty() {
            Some(tag.tip.as_str())
        } else if cut {
            Some(tag.words.as_str())
        } else {
            None
        };
        if let Some(tip) = tip {
            widgets::tooltip(resp, tip);
        }
        (x - theme::WIDE_GAP).max(left)
    }

    fn title(&self, ui: &mut Ui, left: f32, right: f32, cy: f32) -> bool {
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        let mark = match row.checks {
            Checks::Green => Some((Icon::Check, t.green)),
            Checks::Red => Some((Icon::Cross, t.red)),
            Checks::None => None,
        };
        let taken = mark.map_or(0.0, |_| theme::ICON + theme::SMALL_GAP);
        let galley = widgets::truncated(
            ui,
            &row.title,
            theme::semibold(theme::BODY),
            t.text,
            right - left - taken,
        );
        let width = galley.size().x;
        let cut = galley.elided;
        ui.painter()
            .galley(Pos2::new(left, cy - galley.size().y / 2.0), galley, t.text);
        if let Some((icon, colour)) = mark {
            let at = Pos2::new(left + width + theme::SMALL_GAP + theme::ICON / 2.0, cy);
            icon.paint(
                ui,
                Rect::from_center_size(at, Vec2::splat(theme::ICON)),
                colour,
            );
        }
        cut
    }

    fn details(&self, ui: &mut Ui, left: f32, right: f32, cy: f32) -> bool {
        let t = theme::tokens(ui.ctx());
        let row = self.row;
        let body = theme::regular(theme::BODY);
        let measure = |text: &str| parts::text_width(ui.ctx(), text, body.clone());
        let own_age = row.age(self.now);
        let last_read = row.last_read.as_ref().filter(|lr| lr.active());
        let link_words = format!("#{} \u{2197}", row.number);
        let blocker = Self::blocker(row);
        let own_w = own_age.as_deref().map(measure);
        let kept_age = match last_read {
            Some(lr) => Some(KeptAge {
                long: measure(&lr.long()),
                short: measure(&lr.short()),
            }),
            None => own_w.map(|wide| KeptAge {
                long: wide,
                short: wide,
            }),
        };
        let fit = fit_review_row(&ReviewRowWidths {
            room: (right - left).max(0.0),
            dot: measure(" \u{b7} "),
            repo: measure(&format!("{} ", row.repo)),
            link: measure(&link_words),
            author: row.by().map(measure),
            own_age: own_w.filter(|_| last_read.is_some()),
            kept_age,
            blocker: blocker.map_or(0.0, |b| theme::SMALL_GAP + parts::pill_width(ui.ctx(), b)),
        });

        let mut line = Line::of(ui, left, right, cy);
        let repo_cut = line.put_repo(&row.repo, body.clone(), t.muted, fit.repo_room);
        line.link(link_words, &row.url, ("review-link", &row.key));
        if let Some(by) = row.by().filter(|_| fit.show_author) {
            let tip = (!row.author.is_empty()).then_some(row.author.as_str());
            line.dot_hover(by, body.clone(), t.muted, tip);
        }
        if let Some(age) = own_age.filter(|_| last_read.is_none() || fit.show_own_age) {
            let colour = if row.old { t.amber } else { t.muted };
            line.dot_put(age, body.clone(), colour);
        }
        let read = last_read.map(|lr| {
            let words = lr.text(fit.form);
            (lr, line.dot_put_rect(&words, body, t.muted), words)
        });
        if let Some(badge) = blocker {
            line.pill(badge, Tone::Red, &row.key);
        }
        if let Some((lr, rect, words)) = read {
            lr.paint_hover(
                ui,
                &crate::lastread::HoverTarget {
                    rect,
                    words: &words,
                    repo: &row.repo,
                    kind: "review-last-read",
                    key: &row.key,
                },
            );
        }
        repo_cut || (row.by().is_some() && !fit.show_author)
    }
}
