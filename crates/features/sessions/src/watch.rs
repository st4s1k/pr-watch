use std::num::NonZeroU16;

use prw_core::clock;
use prw_core::session::client::Client;
use prw_core::session::last::LastScreens;
use prw_core::statedir::StateDir;
use serde_json::{json, Value};

const MOST: u64 = 500;

#[derive(Clone, PartialEq)]
struct Run {
    text: String,
    look: Look,
}

#[derive(Clone, Copy, PartialEq)]
enum Hue {
    Text,
    Ground,
    Ansi(u8),
    Rgb(u8, u8, u8),
}

impl Hue {
    fn of(color: vt100::Color, default: Hue) -> Hue {
        match color {
            vt100::Color::Default => default,
            vt100::Color::Idx(n) if n < 16 => Hue::Ansi(n),
            vt100::Color::Idx(n) => {
                let (r, g, b) = Hue::xterm(n);
                Hue::Rgb(r, g, b)
            }
            vt100::Color::Rgb(r, g, b) => Hue::Rgb(r, g, b),
        }
    }

    fn json(self) -> Value {
        match self {
            Hue::Text => json!("text"),
            Hue::Ground => json!("ground"),
            Hue::Ansi(n) => json!({"ansi": n}),
            Hue::Rgb(r, g, b) => json!({"rgb": [r, g, b]}),
        }
    }

    fn xterm(n: u8) -> (u8, u8, u8) {
        const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
        if n >= 232 {
            let grey = 8 + 10 * (n - 232);
            return (grey, grey, grey);
        }
        let cube = n - 16;
        let level = |part: u8| LEVELS[usize::from(part % 6)];
        (level(cube / 36), level(cube / 6), level(cube))
    }
}

pub struct Watched {
    pub live: bool,
    pub ended: String,
    rows: Vec<Vec<Run>>,
}

impl Watched {
    pub fn fits(id: &str) -> bool {
        (1..=120).contains(&id.len())
            && !id.contains("..")
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    }

    pub fn read(state_dir: &StateDir, id: &str) -> Option<Watched> {
        if !Self::fits(id) {
            return None;
        }
        match Client::new(state_dir).screen(id) {
            Ok(screen) => Some(Watched::from(&screen, true, 0)),
            Err(_) => {
                let screen = LastScreens::new(state_dir).of(id)?;
                let ended = screen["ended"].as_str().and_then(clock::parse);
                Some(Watched::from(&screen, false, ended.unwrap_or(0)))
            }
        }
    }

    pub fn context(&self) -> Value {
        let rows: Vec<Vec<Value>> = self
            .rows
            .iter()
            .map(|row| {
                row.iter()
                    .map(|run| json!({"text": run.text, "class": run.look.class(), "style": run.look.style()}))
                    .collect()
            })
            .collect();
        json!({"live": self.live, "ended": self.ended, "rows": rows})
    }

    pub fn answer(&self) -> Value {
        let rows: Vec<Vec<Value>> = self
            .rows
            .iter()
            .map(|row| {
                row.iter()
                    .map(|run| {
                        let look = &run.look;
                        json!({
                            "text": run.text, "fg": look.text.json(), "bg": look.ground.json(), "bold": look.bold,
                            "dim": look.dim, "italic": look.italic, "under": look.under,
                        })
                    })
                    .collect()
            })
            .collect();
        json!({"ok": true, "live": self.live, "ended": self.ended, "rows": rows})
    }

    fn from(screen: &Value, live: bool, ended: i64) -> Watched {
        let size = |name: &str| screen[name].as_u64().unwrap_or(0).clamp(1, MOST) as u16;
        let rows = match screen["ansi"].as_str() {
            Some(ansi) => Watched::paint(ansi, size("cols"), size("rows")),
            None => Watched::plain(screen["lines"].as_array()),
        };
        let ended = if live || ended == 0 {
            String::new()
        } else {
            clock::when(ended, clock::now())
        };
        Watched { live, ended, rows }
    }

    fn plain(lines: Option<&Vec<Value>>) -> Vec<Vec<Run>> {
        lines
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|line| {
                vec![Run {
                    text: line.to_string(),
                    look: Look::default(),
                }]
            })
            .collect()
    }

    fn paint(ansi: &str, cols: u16, rows: u16) -> Vec<Vec<Run>> {
        let (rows, cols) = (rows.max(1), cols.max(1));
        let nonzero = |n: u16| NonZeroU16::new(n).unwrap_or(NonZeroU16::MIN);
        let mut parser = vt100::Parser::new(nonzero(rows), nonzero(cols), 0);
        parser.process(ansi.as_bytes());
        let screen = parser.screen();
        let mut painted: Vec<Vec<Run>> = (0..rows)
            .map(|row| {
                let mut runs: Vec<Run> = Vec::new();
                for cell in (0..cols).filter_map(|col| screen.cell(row, col)) {
                    if cell.is_wide_continuation() {
                        continue;
                    }
                    let text = if cell.has_contents() {
                        cell.contents()
                    } else {
                        " "
                    };
                    let look = Look::of(cell);
                    match runs.last_mut() {
                        Some(last) if last.look == look => last.text.push_str(text),
                        _ => runs.push(Run {
                            text: text.to_string(),
                            look,
                        }),
                    }
                }
                Watched::trim_end(&mut runs);
                runs
            })
            .collect();
        while painted.last().is_some_and(Vec::is_empty) {
            painted.pop();
        }
        painted
    }

    fn trim_end(runs: &mut Vec<Run>) {
        if let Some(last) = runs.last_mut().filter(|run| run.look == Look::default()) {
            last.text.truncate(last.text.trim_end().len());
        }
        if runs.last().is_some_and(|run| run.text.is_empty()) {
            runs.pop();
        }
    }
}

#[derive(Clone, PartialEq)]
struct Look {
    text: Hue,
    ground: Hue,
    bold: bool,
    dim: bool,
    italic: bool,
    under: bool,
}

impl Default for Look {
    fn default() -> Look {
        Look {
            text: Hue::Text,
            ground: Hue::Ground,
            bold: false,
            dim: false,
            italic: false,
            under: false,
        }
    }
}

impl Look {
    fn of(cell: &vt100::Cell) -> Look {
        let (mut text, mut ground) = (
            Hue::of(cell.fgcolor(), Hue::Text),
            Hue::of(cell.bgcolor(), Hue::Ground),
        );
        if cell.inverse() {
            std::mem::swap(&mut text, &mut ground);
        }
        Look {
            text,
            ground,
            bold: cell.bold(),
            dim: cell.dim(),
            italic: cell.italic(),
            under: cell.underline(),
        }
    }

    fn class(&self) -> String {
        let mut classes = Vec::new();
        match self.text {
            Hue::Text | Hue::Rgb(..) => {}
            Hue::Ground => classes.push("fg-ground".to_string()),
            Hue::Ansi(n) => classes.push(format!("fg{n}")),
        }
        match self.ground {
            Hue::Ground | Hue::Rgb(..) => {}
            Hue::Text => classes.push("bg-text".to_string()),
            Hue::Ansi(n) => classes.push(format!("bg{n}")),
        }
        let marks = [
            (self.bold, "bold"),
            (self.dim, "dim"),
            (self.italic, "italic"),
            (self.under, "under"),
        ];
        classes.extend(
            marks
                .iter()
                .filter(|(on, _)| *on)
                .map(|(_, mark)| (*mark).to_string()),
        );
        classes.join(" ")
    }

    fn style(&self) -> String {
        let mut style = Vec::new();
        if let Hue::Rgb(r, g, b) = self.text {
            style.push(format!("color:#{r:02x}{g:02x}{b:02x}"));
        }
        if let Hue::Rgb(r, g, b) = self.ground {
            style.push(format!("background:#{r:02x}{g:02x}{b:02x}"));
        }
        style.join(";")
    }
}

#[cfg(test)]
#[path = "tests/watch.rs"]
mod tests;
