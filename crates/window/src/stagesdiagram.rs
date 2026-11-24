// The Stages map's picture, drawn from the boxes and arrows `prw` gives (`stages::Picture`), already lit. Every length is in the
// picture's own units and `Place` turns it into screen points: the picture fits its pane, centred, and larger than its own
// size when the pane is larger; the buttons zoom it from the fitted size up to 400 %, a pinch or Cmd/Ctrl + scroll zooms
// where the pointer is, and zoomed in a drag, the wheel or two fingers pan it. A box under the pointer says its when, by
// whom and why; a press on one gives its name to the list. Nothing here decides what is done or to go: the marks say it.
use crate::stages::{ArrowLabel, ArrowMark, BoxMark, Frame, MapArrow, MapBox, Picture, Zoom};
use eframe::egui::{
    self, containers::Sides, epaint::TextShape, Color32, FontId, Pos2, Rect, Role, Sense, Shape,
    Stroke, StrokeKind, Ui, Vec2, WidgetInfo,
};
use prw_ui::icons::Icon;
use prw_ui::theme::{self, Palette};
use prw_ui::widgets;
use std::f32::consts::FRAC_PI_2;

/// How far a baseline stands under the top of a line of words, as a share of its size.
const BASELINE: f32 = 0.82;
/// A box's words stand this far in from its edge, and its title this far down (in picture units).
const TEXT_X: f32 = 12.0;
const TITLE_Y: f32 = 23.0;
const OWNER_Y: f32 = 42.0;
const NOTE_Y: f32 = 58.0;
const NOTE_Y_NO_OWNER: f32 = 42.0;
const NOTE_LINE: f32 = 16.0;
/// A subtask's key stands this far under its box, and the next this far under that one.
const KEY_DROP: f32 = 14.0;
const KEY_LINE: f32 = 13.0;
/// The wrap of an arrow's words, one line to the next.
const LABEL_LINE: f32 = 13.0;
/// The tag in a box's top right corner.
const TAG_X: f32 = 8.0;
const TAG_Y: f32 = 15.0;
/// How many points a corner is drawn with when the edge is dashed.
const ARC: usize = 5;

/// Where the picture stands on the screen: the screen point of its top left corner, and how many points one unit is.
#[derive(Clone, Copy)]
struct Place {
    origin: Pos2,
    scale: f32,
}

impl Place {
    fn at(&self, x: f32, y: f32) -> Pos2 {
        self.origin + Vec2::new(x, y) * self.scale
    }

    fn rect(&self, x: f32, y: f32, w: f32, h: f32) -> Rect {
        Rect::from_min_size(self.at(x, y), Vec2::new(w, h) * self.scale)
    }

    fn len(&self, units: f32) -> f32 {
        units * self.scale
    }

    /// The words of `units` high at this scale, never smaller than a word can be read.
    fn size(&self, units: f32) -> f32 {
        (units * self.scale).max(theme::MAP_MIN_TEXT)
    }
}

/// The picture in its pane, with its zoom.
pub struct Diagram<'a> {
    pub picture: &'a Picture,
    pub zoom: &'a mut Zoom,
}

impl Diagram<'_> {
    /// The zoom buttons, then the picture filling what is left of `ui`. Gives the id of the box pressed.
    pub fn ui(&mut self, ui: &mut Ui) -> Option<String> {
        crate::profile_fn!();
        self.controls(ui);
        let size = ui.available_size();
        let (pane, response) = ui.allocate_exact_size(size, Sense::click_and_drag());
        let place = self.place(ui, pane, &response);
        let painter = ui.painter_at(pane);
        let t = theme::tokens(ui.ctx());
        let picture = self.picture;
        for frame in &picture.groups {
            Self::frame(&painter, &place, t, frame);
        }
        for start in &picture.starts {
            painter.circle_filled(
                place.at(start[0], start[1]),
                place.len(5.0),
                t.muted.gamma_multiply(0.7),
            );
        }
        for arrow in &picture.arrows {
            Self::arrow(&painter, &place, t, arrow);
        }
        let tone = picture.tone.as_str();
        let mut picked = None;
        for one in &picture.boxes {
            Self::draw_box(ui, &painter, &place, t, one, tone);
            let area = place.rect(one.x, one.y, one.w, one.h).intersect(pane);
            if area.is_positive() && Self::touch(ui, one, area).clicked() {
                picked = Some(one.id.clone());
            }
        }
        picked
    }

    /// −, the zoom in percent, + and Fit, at the top right of the picture.
    fn controls(&mut self, ui: &mut Ui) {
        let t = theme::tokens(ui.ctx());
        Sides::new().show(
            ui,
            |_| {},
            |ui| {
                if widgets::link(ui, "Fit", false).clicked() {
                    self.zoom.fit();
                }
                if widgets::icon_button(ui, Icon::Plus, "Zoom in", false).clicked() {
                    self.zoom.by(theme::ZOOM_STEP);
                }
                ui.label(egui::RichText::new(format!("{} %", self.zoom.percent())).color(t.muted));
                if widgets::icon_button(ui, Icon::Minus, "Zoom out", false).clicked() {
                    self.zoom.by(1.0 / theme::ZOOM_STEP);
                }
            },
        );
    }

    /// Where the picture stands in `pane`: fitted and centred at the zoom's level, moved by its pan. A pinch or Cmd/Ctrl + scroll
    /// zooms about the pointer; when zoomed in, a drag or the wheel moves it.
    fn place(&mut self, ui: &Ui, pane: Rect, response: &egui::Response) -> Place {
        let [left, top, width, height] = self.picture.view;
        let room = pane.shrink(theme::MAP_PAD);
        let fit = Self::fitted(self.picture.view, room);
        let aim = ui
            .input(|i| i.pointer.hover_pos())
            .filter(|at| response.hovered() && pane.contains(*at));
        let before = Self::stand(self.zoom, fit, room, [left, top, width, height]);
        let pinch = if response.hovered() {
            ui.input(|i| i.zoom_delta())
        } else {
            1.0
        };
        if (pinch - 1.0).abs() > f32::EPSILON {
            self.zoom.by(pinch);
        } else if response.hovered() && self.zoom.level > 1.0 {
            let wheel = ui.input(|i| i.smooth_scroll_delta);
            self.zoom.pan += wheel;
        }
        if response.dragged() && self.zoom.level > 1.0 {
            self.zoom.pan += response.drag_delta();
        }
        let mut place = Self::stand(self.zoom, fit, room, [left, top, width, height]);
        if let (Some(at), true) = (aim, (pinch - 1.0).abs() > f32::EPSILON) {
            let under = (at - before.origin) / before.scale.max(f32::EPSILON);
            let wanted = at - under * place.scale;
            self.zoom.pan += wanted - place.origin;
            place = Self::stand(self.zoom, fit, room, [left, top, width, height]);
        }
        place
    }

    /// The place at the zoom's level and pan, the pan held so the picture never leaves its pane.
    fn stand(zoom: &mut Zoom, fit: f32, room: Rect, view: [f32; 4]) -> Place {
        let scale = fit * zoom.level;
        let size = Vec2::new(view[2], view[3]) * scale;
        let spare = (size - room.size()).max(Vec2::ZERO) / 2.0;
        zoom.pan = zoom.pan.clamp(-spare, spare);
        let origin = room.center() - size / 2.0 + zoom.pan;
        Place {
            origin: origin - Vec2::new(view[0], view[1]) * scale,
            scale,
        }
    }

    fn frame(painter: &egui::Painter, place: &Place, t: &Palette, frame: &Frame) {
        let rect = place.rect(frame.x, frame.y, frame.w, frame.h);
        let radius = place.len(14.0);
        painter.rect_filled(rect, radius, t.muted.gamma_multiply(0.05));
        let edge = Stroke::new(place.len(1.2).max(1.0), t.hair);
        painter.extend(Shape::dashed_line(
            &Self::rounded(rect, radius),
            edge,
            place.len(3.0),
            place.len(4.0),
        ));
        let font = theme::semibold(place.size(theme::MAP_GROUP));
        let galley = painter.layout_no_wrap(frame.name.clone(), font, t.muted);
        let at = place.at(frame.x, frame.y - 8.0) - Vec2::new(0.0, galley.size().y * BASELINE);
        painter.galley(at, galley, t.muted);
    }

    /// The outline of `rect` with corners of `radius`, as points a dashed line follows.
    fn rounded(rect: Rect, radius: f32) -> Vec<Pos2> {
        let r = radius.min(rect.width() / 2.0).min(rect.height() / 2.0);
        let corners = [
            (rect.right_top() + Vec2::new(-r, r), -FRAC_PI_2),
            (rect.right_bottom() + Vec2::new(-r, -r), 0.0),
            (rect.left_bottom() + Vec2::new(r, -r), FRAC_PI_2),
            (rect.left_top() + Vec2::new(r, r), 2.0 * FRAC_PI_2),
        ];
        let mut points = Vec::new();
        for (centre, from) in corners {
            for step in 0..=ARC {
                let angle = from + FRAC_PI_2 * step as f32 / ARC as f32;
                points.push(centre + Vec2::new(angle.cos(), angle.sin()) * r);
            }
        }
        points.push(points[0]);
        points
    }

    /// The colours of an arrow: its line, and how much of it shows.
    fn arrow(painter: &egui::Painter, place: &Place, t: &Palette, arrow: &MapArrow) {
        let line = t.muted.gamma_multiply(0.7);
        let (colour, width, dashed, fade) = match arrow.mark {
            ArrowMark::Done => (t.green, theme::MAP_TAKEN, false, 1.0),
            ArrowMark::Go => (t.muted, 2.0, true, 1.0),
            ArrowMark::Off => (line, theme::MAP_LINE, false, theme::MAP_ARROW_OFF),
            ArrowMark::Plain => (line, theme::MAP_LINE, false, 1.0),
        };
        let colour = colour.gamma_multiply(fade);
        let stroke = Stroke::new(place.len(width).max(1.0), colour);
        let points: Vec<Pos2> = arrow.points.iter().map(|p| place.at(p[0], p[1])).collect();
        let tip = match points.as_slice() {
            [.., before, last] => Some((*before, *last)),
            _ => None,
        };
        if dashed {
            painter.extend(Shape::dashed_line(
                &points,
                stroke,
                place.len(6.0),
                place.len(5.0),
            ));
        } else {
            painter.add(Shape::line(points, stroke));
        }
        if let Some((before, last)) = tip {
            Self::head(painter, place, before, last, colour);
        }
        if let Some(label) = &arrow.label {
            let ink = if arrow.mark == ArrowMark::Off {
                t.text.gamma_multiply(theme::MAP_LABEL_OFF)
            } else {
                t.text
            };
            Self::words(painter, place, label, ink);
        }
    }

    /// The arrowhead: a small triangle at `end`, pointing the way the last stretch runs.
    fn head(painter: &egui::Painter, place: &Place, before: Pos2, end: Pos2, colour: Color32) {
        let run = end - before;
        if run.length() < 1.0 {
            return;
        }
        let way = run.normalized();
        let side = Vec2::new(-way.y, way.x);
        let length = place.len(theme::MAP_HEAD).max(5.0);
        let base = end - way * length;
        let half = side * length * 0.45;
        painter.add(Shape::convex_polygon(
            vec![end, base + half, base - half],
            colour,
            Stroke::NONE,
        ));
    }

    /// An arrow's words, a line each, anchored as `prw` says; turned to run down a vertical arrow.
    fn words(painter: &egui::Painter, place: &Place, label: &ArrowLabel, ink: Color32) {
        let font = theme::regular(place.size(theme::MAP_SMALL));
        for (n, line) in label.lines.iter().enumerate() {
            let galley = painter.layout_no_wrap(line.clone(), font.clone(), ink);
            let width = galley.size().x;
            let drop = if label.rotated {
                0.0
            } else {
                LABEL_LINE * n as f32
            };
            let (x, y) = (label.x, label.y + drop);
            if label.rotated {
                let ascent = galley.size().y * BASELINE;
                let at = place.at(x, y) + Vec2::new(ascent, -width / 2.0);
                painter.add(TextShape::new(at, galley, ink).with_angle(FRAC_PI_2));
                continue;
            }
            let left = match label.anchor.as_str() {
                "middle" => place.at(x, y).x - width / 2.0,
                "end" => place.at(x, y).x - width,
                _ => place.at(x, y).x,
            };
            let top = place.at(x, y).y - galley.size().y * BASELINE;
            painter.galley(Pos2::new(left, top), galley, ink);
        }
    }

    /// A box: its edge and fill by how it is lit, its title, its owner and notes, and the subtask keys under it.
    fn draw_box(
        ui: &Ui,
        painter: &egui::Painter,
        place: &Place,
        t: &Palette,
        one: &MapBox,
        tone: &str,
    ) {
        let rect = place.rect(one.x, one.y, one.w, one.h);
        let radius = place.len(theme::MAP_CORNER);
        let lit = Self::lit(t, one, tone);
        let fade = if one.mark == BoxMark::Off {
            theme::MAP_OFF
        } else {
            1.0
        };
        let stroke = Stroke::new(place.len(lit.width).max(1.0), lit.edge.gamma_multiply(fade));
        painter.rect_filled(rect, radius, lit.fill.gamma_multiply(fade));
        if lit.dashed {
            painter.extend(Shape::dashed_line(
                &Self::rounded(rect, radius),
                stroke,
                place.len(theme::MAP_DASH),
                place.len(theme::MAP_GAP),
            ));
        } else {
            painter.rect_stroke(rect, radius, stroke, StrokeKind::Inside);
        }
        if one.end {
            let inner = place.rect(one.x + 4.0, one.y + 4.0, one.w - 8.0, one.h - 8.0);
            painter.rect_stroke(
                inner,
                place.len(7.0),
                Stroke::new(stroke.width, t.blue.gamma_multiply(fade)),
                StrokeKind::Inside,
            );
        }
        let text =
            |painter: &egui::Painter, font: FontId, words: &str, x: f32, y: f32, ink: Color32| {
                let galley =
                    painter.layout_no_wrap(words.to_string(), font, ink.gamma_multiply(fade));
                let top = place.at(one.x + x, one.y + y).y - galley.size().y * BASELINE;
                painter.galley(Pos2::new(place.at(one.x + x, one.y).x, top), galley, ink);
            };
        text(
            painter,
            theme::semibold(place.size(theme::MAP_TITLE)),
            &one.title,
            TEXT_X,
            TITLE_Y,
            t.text,
        );
        if let Some(owner) = &one.owner {
            text(
                painter,
                theme::semibold(place.size(theme::MAP_SMALL)),
                owner,
                TEXT_X,
                OWNER_Y,
                t.text,
            );
        }
        let first = if one.owner.is_some() {
            NOTE_Y
        } else {
            NOTE_Y_NO_OWNER
        };
        for (n, note) in one.notes.iter().enumerate() {
            text(
                painter,
                theme::regular(place.size(theme::MAP_SMALL)),
                note,
                TEXT_X,
                first + NOTE_LINE * n as f32,
                t.muted,
            );
        }
        Self::tag(ui, painter, place, t, one, tone);
        for (n, key) in one.keys.iter().enumerate() {
            let galley = painter.layout_no_wrap(
                key.clone(),
                theme::semibold(place.size(theme::MAP_KEY)),
                t.text,
            );
            let y = one.y + one.h + KEY_DROP + KEY_LINE * n as f32;
            let at = place.at(one.x + one.w / 2.0, y);
            painter.galley(
                Pos2::new(
                    at.x - galley.size().x / 2.0,
                    at.y - galley.size().y * BASELINE,
                ),
                galley,
                t.text,
            );
        }
    }

    /// The mark in a box's top right corner: a tick on a done one, "now" on the one it is in.
    fn tag(ui: &Ui, painter: &egui::Painter, place: &Place, t: &Palette, one: &MapBox, tone: &str) {
        let right = one.x + one.w - TAG_X;
        match one.mark {
            BoxMark::Done => {
                let size = Vec2::splat(place.size(theme::MAP_SMALL));
                let at =
                    place.at(right, one.y + TAG_Y) - Vec2::new(size.x, size.y * BASELINE + 2.0);
                Icon::Check.paint(ui, Rect::from_min_size(at, size), t.green);
            }
            BoxMark::Now => {
                let ink = Self::tone(t, tone);
                let galley = painter.layout_no_wrap(
                    "now".into(),
                    theme::semibold(place.size(theme::MAP_SMALL)),
                    ink,
                );
                let at = place.at(right, one.y + TAG_Y);
                painter.galley(
                    Pos2::new(at.x - galley.size().x, at.y - galley.size().y * BASELINE),
                    galley,
                    ink,
                );
            }
            BoxMark::Plain | BoxMark::Holds | BoxMark::Go | BoxMark::Off => {}
        }
    }

    /// The press on a box: its name is the stage, its tooltip says what it did or what comes.
    fn touch(ui: &mut Ui, one: &MapBox, area: Rect) -> egui::Response {
        let id = ui.make_persistent_id(("stage-box", &one.id));
        let response = ui.interact(area, id, Sense::click());
        response.widget_info(|| {
            WidgetInfo::labeled(Role::Button, true, format!("Stage {}", one.title))
        });
        if one.say.is_empty() {
            response
        } else {
            response.on_hover_text(one.say.as_str())
        }
    }

    /// The colour of the box it is in: amber while it waits, blue while it runs, green once it ended.
    fn tone(t: &Palette, tone: &str) -> Color32 {
        match tone {
            "run" => t.blue,
            "merged" => t.green,
            _ => t.amber,
        }
    }

    /// How a box is lit: its fill, the colour and width of its edge, and whether the edge is dashed.
    fn lit(t: &Palette, one: &MapBox, tone: &str) -> Lit {
        let edge = if one.kind == "session" {
            t.blue
        } else {
            t.muted
        };
        let dashed = one.dashed || one.kind == "github";
        match one.mark {
            BoxMark::Done => Lit::new(
                t.green.gamma_multiply(theme::MAP_DONE_WASH),
                t.green,
                theme::MAP_LINE,
                false,
            ),
            BoxMark::Now => {
                let ink = Self::tone(t, tone);
                Lit::new(
                    ink.gamma_multiply(theme::MAP_WASH),
                    ink,
                    theme::MAP_NOW,
                    false,
                )
            }
            BoxMark::Go => Lit::new(Color32::TRANSPARENT, t.muted, theme::MAP_LINE, true),
            BoxMark::Holds => Lit::new(
                t.blue.gamma_multiply(theme::MAP_WASH),
                t.blue,
                theme::MAP_NOW,
                false,
            ),
            BoxMark::Plain | BoxMark::Off => {
                Lit::new(Color32::TRANSPARENT, edge, theme::MAP_LINE, dashed)
            }
        }
    }

    /// How many points one unit of the picture is when it fits `room`, whole.
    fn fitted(view: [f32; 4], room: Rect) -> f32 {
        (room.width() / view[2].max(1.0))
            .min(room.height() / view[3].max(1.0))
            .max(0.0)
    }
}

/// How a box is painted: fill, edge, edge width in picture units and whether the edge is dashed.
struct Lit {
    fill: Color32,
    edge: Color32,
    width: f32,
    dashed: bool,
}

impl Lit {
    fn new(fill: Color32, edge: Color32, width: f32, dashed: bool) -> Lit {
        Lit {
            fill,
            edge,
            width,
            dashed,
        }
    }
}
