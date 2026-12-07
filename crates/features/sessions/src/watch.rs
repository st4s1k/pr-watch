use std::num::NonZeroU16;

use prw_core::session::last::LastScreens;
use prw_core::sessions::Sessions;
use prw_types::clock;
use prw_types::statedir::StateDir;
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
    history: usize,
    cursor: String,
    adds: bool,
    kept: u64,
}

impl Watched {
    pub fn fits(id: &str) -> bool {
        (1..=120).contains(&id.len())
            && !id.contains("..")
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"-_.".contains(&b))
    }

    pub fn read(
        state_dir: &StateDir,
        sessions: &dyn Sessions,
        id: &str,
        since: &str,
    ) -> Option<Watched> {
        if !Self::fits(id) {
            return None;
        }
        let session_id: prw_types::SessionId = id.parse().ok()?;
        if let Ok(screen) = sessions.screen_since(&session_id, since) {
            Some(Watched::from(&screen, true, 0))
        } else {
            let screen = LastScreens::new(state_dir).of(&session_id)?;
            let ended = screen["ended"].as_str().and_then(clock::parse);
            Some(Watched::from(&screen, false, ended.unwrap_or(0)))
        }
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
                            "text": run.text, "fg": look.text.json(), "bg": look.ground.json(), "bold": look.weight.bold,
                            "dim": look.weight.dim, "italic": look.italic, "under": look.under,
                        })
                    })
                    .collect()
            })
            .collect();
        json!({
            "ok": true, "live": self.live, "ended": self.ended, "history": self.history, "rows": rows,
            "cursor": self.cursor, "adds": self.adds, "kept": self.kept,
        })
    }

    fn from(screen: &Value, live: bool, ended: i64) -> Watched {
        let size = |name: &str| screen[name].as_u64().unwrap_or(0).clamp(1, MOST) as u16;
        let mut rows = Watched::history(&screen["history"], size("cols"), size("rows"));
        let history = rows.len();
        rows.extend(match screen["ansi"].as_str() {
            Some(ansi) => Watched::paint(ansi, size("cols"), size("rows")),
            None => Watched::plain(screen["lines"].as_array()),
        });
        let ended = if live || ended == 0 {
            String::new()
        } else {
            clock::when(ended, clock::now())
        };
        Watched {
            live,
            ended,
            rows,
            history,
            cursor: screen["cursor"].as_str().unwrap_or_default().to_string(),
            adds: screen["adds"].as_bool().unwrap_or(false),
            kept: screen["kept"].as_u64().unwrap_or(0),
        }
    }

    fn history(pages: &Value, cols: u16, rows: u16) -> Vec<Vec<Run>> {
        pages
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|page| {
                let kept = page["rows"].as_u64().and_then(|n| usize::try_from(n).ok());
                let ansi = page["ansi"].as_str().unwrap_or_default();
                Watched::paint_rows(ansi, cols, rows)
                    .into_iter()
                    .take(kept.unwrap_or(0))
            })
            .collect()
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
        let mut painted = Watched::paint_rows(ansi, cols, rows);
        while painted.last().is_some_and(Vec::is_empty) {
            painted.pop();
        }
        painted
    }

    fn paint_rows(ansi: &str, cols: u16, rows: u16) -> Vec<Vec<Run>> {
        let (rows, cols) = (rows.max(1), cols.max(1));
        let nonzero = |n: u16| NonZeroU16::new(n).unwrap_or(NonZeroU16::MIN);
        let mut parser = vt100::Parser::new(nonzero(rows), nonzero(cols), 0);
        parser.process(ansi.as_bytes());
        let screen = parser.screen();
        (0..rows)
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
            .collect()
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

#[derive(Clone, Default, PartialEq)]
struct Weight {
    bold: bool,
    dim: bool,
}

#[derive(Clone, PartialEq)]
struct Look {
    text: Hue,
    ground: Hue,
    weight: Weight,
    italic: bool,
    under: bool,
}

impl Default for Look {
    fn default() -> Look {
        Look {
            text: Hue::Text,
            ground: Hue::Ground,
            weight: Weight::default(),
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
            weight: Weight {
                bold: cell.bold(),
                dim: cell.dim(),
            },
            italic: cell.italic(),
            under: cell.underline(),
        }
    }
}

#[cfg(test)]
#[path = "tests/watch.rs"]
mod tests;
