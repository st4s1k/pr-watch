use num_traits::ToPrimitive;
use std::fmt::Write;

use prw_core::html::Html;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pt {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

#[cfg(test)]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Edges {
    pub left: f64,
    pub top: f64,
    pub right: f64,
    pub bottom: f64,
}

pub const GAP: f64 = 7.0;
#[cfg(test)]
pub const CHAR: f64 = 5.7;
#[cfg(test)]
pub const LABEL_CHAR: f64 = 6.5;
const WRAP: usize = 26;
pub const LINE: f64 = 13.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub at: Pt,
    pub anchor: &'static str,
    pub lines: Vec<String>,
    pub rotated: bool,
}

impl Label {
    pub fn scene(&self) -> serde_json::Value {
        serde_json::json!({"x": self.at.x, "y": self.at.y, "anchor": self.anchor, "lines": self.lines, "rotated": self.rotated})
    }

    pub fn draw(&self, out: &mut String) {
        let Pt { x, y } = self.at;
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

pub fn num(value: f64) -> String {
    let text = format!("{value:.1}");
    text.strip_suffix(".0").unwrap_or(&text).to_string()
}

pub fn first_note(owner_line: bool) -> f64 {
    if owner_line {
        58.0
    } else {
        42.0
    }
}

fn overlap(a1: f64, a2: f64, b1: f64, b2: f64) -> Option<f64> {
    let (low, high) = (a1.max(b1), a2.min(b2));
    (high - low >= 24.0).then(|| f64::midpoint(low, high))
}

pub fn center(rect: Rect) -> Pt {
    Pt {
        x: rect.x + rect.w / 2.0,
        y: rect.y + rect.h / 2.0,
    }
}

pub fn clip(rect: Rect, inside: Pt, outside: Pt) -> Pt {
    let (dx, dy) = (outside.x - inside.x, outside.y - inside.y);
    let step = |edge_high: f64, edge_low: f64, from: f64, d: f64| {
        if d == 0.0 {
            1e9
        } else {
            (if d > 0.0 { edge_high } else { edge_low } - from) / d
        }
    };
    let t = step(rect.x + rect.w, rect.x, inside.x, dx).min(step(
        rect.y + rect.h,
        rect.y,
        inside.y,
        dy,
    ));
    Pt {
        x: inside.x + dx * t,
        y: inside.y + dy * t,
    }
}

pub fn toward(a: Pt, b: Pt, distance: f64) -> Pt {
    let length = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2)).sqrt().max(1.0);
    Pt {
        x: a.x + (b.x - a.x) / length * distance,
        y: a.y + (b.y - a.y) / length * distance,
    }
}

pub fn side(a: Rect, b: Rect) -> i32 {
    if overlap(a.x, a.x + a.w, b.x, b.x + b.w).is_some() {
        return if a.y < b.y { 1 } else { -1 };
    }
    if overlap(a.y, a.y + a.h, b.y, b.y + b.h).is_some() {
        return if a.x < b.x { -1 } else { 1 };
    }
    1
}

pub fn straight(a: Rect, b: Rect, sign: i32, paired: bool) -> Vec<Pt> {
    let shift = if paired {
        f64::from(sign) * GAP / 2.0
    } else {
        0.0
    };
    if let Some(across) = overlap(a.x, a.x + a.w, b.x, b.x + b.w) {
        let (start, end) = if a.y < b.y {
            (a.y + a.h, b.y)
        } else {
            (a.y, b.y + b.h)
        };
        let x = across + shift;
        return vec![Pt { x, y: start }, Pt { x, y: end }];
    }
    if let Some(along) = overlap(a.y, a.y + a.h, b.y, b.y + b.h) {
        let (start, end) = if a.x < b.x {
            (a.x + a.w, b.x)
        } else {
            (a.x, b.x + b.w)
        };
        let y = along + shift;
        return vec![Pt { x: start, y }, Pt { x: end, y }];
    }
    let (ca, cb) = (center(a), center(b));
    let length = ((cb.x - ca.x).powi(2) + (cb.y - ca.y).powi(2))
        .sqrt()
        .max(1.0);
    let (nx, ny) = (
        (cb.y - ca.y) / length * shift,
        -(cb.x - ca.x) / length * shift,
    );
    let (ca, cb) = (
        Pt {
            x: ca.x + nx,
            y: ca.y + ny,
        },
        Pt {
            x: cb.x + nx,
            y: cb.y + ny,
        },
    );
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

pub fn label(points: &[Pt], words: &str, sign: Option<i32>, routed: bool) -> Option<Label> {
    if words.is_empty() {
        return None;
    }
    let run = |(a, b): (Pt, Pt)| (b.x - a.x).abs() + (b.y - a.y).abs();
    let (p1, p2) = points
        .iter()
        .zip(points.iter().skip(1))
        .map(|(a, b)| (*a, *b))
        .reduce(|best, one| if run(one) > run(best) { one } else { best })?;
    let (mx, my) = (f64::midpoint(p1.x, p2.x), f64::midpoint(p1.y, p2.y));
    let toward_sign = f64::from(sign.unwrap_or(1));
    if (p1.x - p2.x).abs() < 1.0 {
        if routed {
            return Some(Label {
                at: Pt {
                    x: mx + 14.0 * toward_sign,
                    y: my,
                },
                anchor: "middle",
                lines: vec![words.to_string()],
                rotated: true,
            });
        }
        let lines = wrap(words);
        let right = sign.unwrap_or(1) > 0;
        return Some(Label {
            at: Pt {
                x: mx + toward_sign.signum() * 7.0,
                y: my - (lines.len().to_f64().unwrap_or_default() - 1.0) * LINE / 2.0 + 4.0,
            },
            anchor: if right { "start" } else { "end" },
            lines,
            rotated: false,
        });
    }
    if (p1.y - p2.y).abs() < 1.0 {
        let below = sign.is_some_and(|sign| sign > 0);
        return Some(Label {
            at: Pt {
                x: mx,
                y: my + if below { 15.0 } else { -6.0 },
            },
            anchor: "middle",
            lines: vec![words.to_string()],
            rotated: false,
        });
    }
    let length = ((p2.x - p1.x).powi(2) + (p2.y - p1.y).powi(2))
        .sqrt()
        .max(1.0);
    let (nx, ny) = (
        (p2.y - p1.y) / length * toward_sign,
        -(p2.x - p1.x) / length * toward_sign,
    );
    Some(Label {
        at: Pt {
            x: mx + nx * 10.0,
            y: my + ny * 10.0 + 4.0,
        },
        anchor: if nx >= 0.0 { "start" } else { "end" },
        lines: wrap(words),
        rotated: false,
    })
}

#[cfg(test)]
pub fn label_box(label: &Label) -> Edges {
    let width = label.lines.iter().map(String::len).max().unwrap_or(0);
    let width = width.to_f64().unwrap_or_default() * LABEL_CHAR;
    let Pt { x, y } = label.at;
    if label.rotated {
        return Edges {
            left: x - 8.0,
            top: y - width / 2.0,
            right: x + 8.0,
            bottom: y + width / 2.0,
        };
    }
    let height = (label.lines.len().to_f64().unwrap_or_default() - 1.0) * LINE + 13.0;
    let left = match label.anchor {
        "middle" => x - width / 2.0,
        "end" => x - width,
        _ => x,
    };
    Edges {
        left,
        top: y - 10.0,
        right: left + width,
        bottom: y - 10.0 + height,
    }
}
