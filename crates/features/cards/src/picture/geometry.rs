//! The arithmetic of a picture: where a straight arrow runs between two boxes, where its words sit.
use std::fmt::Write;

use prw_core::html::Html;

pub type Pt = (f64, f64);
/// x, y, width, height.
pub type Rect = (f64, f64, f64, f64);

/// Pixels between the two arrows of a pair.
pub const GAP: f64 = 7.0;
/// A text's width per character.
#[cfg(test)]
pub const CHAR: f64 = 5.7;
/// Characters of an arrow's words per line along a vertical arrow.
const WRAP: usize = 26;
/// Pixels between two lines of words.
pub const LINE: f64 = 13.0;

/// Where an arrow's words are: (x, y), the text-anchor, the lines, and whether they run along a vertical arrow.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub at: Pt,
    pub anchor: &'static str,
    pub lines: Vec<String>,
    pub rotated: bool,
}

impl Label {
    /// The words as data for the native window: where they stand, which way they run and their lines.
    pub fn scene(&self) -> serde_json::Value {
        serde_json::json!({"x": self.at.0, "y": self.at.1, "anchor": self.anchor, "lines": self.lines, "rotated": self.rotated})
    }

    /// The words as SVG text onto `out`, a line per row, turned when they run along a vertical arrow.
    pub fn draw(&self, out: &mut String) {
        let (x, y) = self.at;
        let turn = if self.rotated {
            format!(" transform=\"rotate(90 {} {})\"", num(x), num(y))
        } else {
            String::new()
        };
        let _ = write!(
            out,
            "<text class=\"lbl\" x=\"{}\" y=\"{}\" text-anchor=\"{}\"{turn}>",
            num(x),
            num(y),
            self.anchor
        );
        for (number, line) in self.lines.iter().enumerate() {
            let dy = if number == 0 { 0.0 } else { LINE };
            let _ = write!(
                out,
                "<tspan x=\"{}\" dy=\"{}\">{}</tspan>",
                num(x),
                num(dy),
                Html::escape(line)
            );
        }
        out.push_str("</text>");
    }
}

/// A number as short as it can be: one decimal, none when whole.
pub fn num(value: f64) -> String {
    let text = format!("{value:.1}");
    text.strip_suffix(".0").unwrap_or(&text).to_string()
}

/// The baseline of a box's first note: under the owner line, or where that line would be with none.
pub fn first_note(owner_line: bool) -> f64 {
    if owner_line {
        58.0
    } else {
        42.0
    }
}

/// The middle of where two ranges overlap, or None when they share less than 24 px.
fn overlap(a1: f64, a2: f64, b1: f64, b2: f64) -> Option<f64> {
    let (low, high) = (a1.max(b1), a2.min(b2));
    (high - low >= 24.0).then(|| (low + high) / 2.0)
}

pub fn center(rect: Rect) -> Pt {
    (rect.0 + rect.2 / 2.0, rect.1 + rect.3 / 2.0)
}

/// Where the line from `inside` (a point in the rect) to `outside` leaves the rect.
pub fn clip(rect: Rect, inside: Pt, outside: Pt) -> Pt {
    let (dx, dy) = (outside.0 - inside.0, outside.1 - inside.1);
    let step = |edge_high: f64, edge_low: f64, from: f64, d: f64| {
        if d == 0.0 {
            1e9
        } else {
            (if d > 0.0 { edge_high } else { edge_low } - from) / d
        }
    };
    let t = step(rect.0 + rect.2, rect.0, inside.0, dx).min(step(
        rect.1 + rect.3,
        rect.1,
        inside.1,
        dy,
    ));
    (inside.0 + dx * t, inside.1 + dy * t)
}

/// The point `distance` from `a` toward `b`.
pub fn toward(a: Pt, b: Pt, distance: f64) -> Pt {
    let length = ((b.0 - a.0).powi(2) + (b.1 - a.1).powi(2)).sqrt().max(1.0);
    (
        a.0 + (b.0 - a.0) / length * distance,
        a.1 + (b.1 - a.1) / length * distance,
    )
}

/// Which side of the pair's line an arrow runs: +1 right of a vertical one (down) or below a horizontal one
/// (leftward); -1 left of it (up) or above it (rightward); a diagonal's normal turns with its direction: +1.
pub fn side(a: Rect, b: Rect) -> i32 {
    if overlap(a.0, a.0 + a.2, b.0, b.0 + b.2).is_some() {
        return if a.1 < b.1 { 1 } else { -1 };
    }
    if overlap(a.1, a.1 + a.3, b.1, b.1 + b.3).is_some() {
        return if a.0 < b.0 { -1 } else { 1 };
    }
    1
}

/// The points of a straight arrow from rect a to rect b: vertical or horizontal where they face each other, else from
/// middle to middle; the two arrows of a pair run GAP apart (`sign`).
pub fn straight(a: Rect, b: Rect, sign: i32, paired: bool) -> Vec<Pt> {
    let shift = if paired {
        f64::from(sign) * GAP / 2.0
    } else {
        0.0
    };
    if let Some(across) = overlap(a.0, a.0 + a.2, b.0, b.0 + b.2) {
        let (start, end) = if a.1 < b.1 {
            (a.1 + a.3, b.1)
        } else {
            (a.1, b.1 + b.3)
        };
        return vec![(across + shift, start), (across + shift, end)];
    }
    if let Some(along) = overlap(a.1, a.1 + a.3, b.1, b.1 + b.3) {
        let (start, end) = if a.0 < b.0 {
            (a.0 + a.2, b.0)
        } else {
            (a.0, b.0 + b.2)
        };
        return vec![(start, along + shift), (end, along + shift)];
    }
    let (ca, cb) = (center(a), center(b));
    let length = ((cb.0 - ca.0).powi(2) + (cb.1 - ca.1).powi(2))
        .sqrt()
        .max(1.0);
    let (nx, ny) = (
        (cb.1 - ca.1) / length * shift,
        -(cb.0 - ca.0) / length * shift,
    );
    let (ca, cb) = ((ca.0 + nx, ca.1 + ny), (cb.0 + nx, cb.1 + ny));
    vec![clip(a, ca, cb), clip(b, cb, ca)]
}

fn wrap(words: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in words.split_whitespace() {
        match lines.last_mut() {
            Some(last) if last.len() + 1 + word.len() <= WRAP => {
                last.push(' ');
                last.push_str(word);
            }
            _ => lines.push(word.to_string()),
        }
    }
    lines
}

/// An arrow's words by its longest stretch: right of a vertical one, over a horizontal one, by the middle of a
/// diagonal. `sign`: the side of a pair's arrow (None: the usual side).
pub fn label(points: &[Pt], words: &str, sign: Option<i32>, routed: bool) -> Option<Label> {
    if words.is_empty() {
        return None;
    }
    let run = |(a, b): (Pt, Pt)| (b.0 - a.0).abs() + (b.1 - a.1).abs();
    let (p1, p2) = points
        .iter()
        .zip(points.iter().skip(1))
        .map(|(a, b)| (*a, *b))
        .reduce(|best, one| if run(one) > run(best) { one } else { best })?;
    let (mx, my) = ((p1.0 + p2.0) / 2.0, (p1.1 + p2.1) / 2.0);
    let toward_sign = f64::from(sign.unwrap_or(1));
    if (p1.0 - p2.0).abs() < 1.0 {
        if routed {
            return Some(Label {
                at: (mx + 14.0 * toward_sign, my),
                anchor: "middle",
                lines: vec![words.to_string()],
                rotated: true,
            });
        }
        let lines = wrap(words);
        let right = sign.unwrap_or(1) > 0;
        return Some(Label {
            at: (
                mx + toward_sign.signum() * 7.0,
                my - (lines.len() as f64 - 1.0) * LINE / 2.0 + 4.0,
            ),
            anchor: if right { "start" } else { "end" },
            lines,
            rotated: false,
        });
    }
    if (p1.1 - p2.1).abs() < 1.0 {
        let below = sign.is_some_and(|sign| sign > 0);
        return Some(Label {
            at: (mx, my + if below { 15.0 } else { -6.0 }),
            anchor: "middle",
            lines: vec![words.to_string()],
            rotated: false,
        });
    }
    let length = ((p2.0 - p1.0).powi(2) + (p2.1 - p1.1).powi(2))
        .sqrt()
        .max(1.0);
    let (nx, ny) = (
        (p2.1 - p1.1) / length * toward_sign,
        -(p2.0 - p1.0) / length * toward_sign,
    );
    Some(Label {
        at: (mx + nx * 10.0, my + ny * 10.0 + 4.0),
        anchor: if nx >= 0.0 { "start" } else { "end" },
        lines: wrap(words),
        rotated: false,
    })
}

/// (left, top, right, bottom) of an arrow's words.
#[cfg(test)]
pub fn label_box(label: &Label) -> Rect {
    let width = label.lines.iter().map(String::len).max().unwrap_or(0) as f64 * CHAR;
    let (x, y) = label.at;
    if label.rotated {
        return (x - 8.0, y - width / 2.0, x + 8.0, y + width / 2.0);
    }
    let height = (label.lines.len() as f64 - 1.0) * LINE + 13.0;
    let left = match label.anchor {
        "middle" => x - width / 2.0,
        "end" => x - width,
        _ => x,
    };
    (left, y - 10.0, left + width, y - 10.0 + height)
}
