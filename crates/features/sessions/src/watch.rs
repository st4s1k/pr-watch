use prw_core::session::last::LastScreens;
use prw_core::session::{TermHue, TermRun, TermSize};
use prw_core::sessions::Sessions;
use prw_types::clock;
use prw_types::statedir::StateDir;
use serde_json::{json, Value};

const MOST: u64 = 500;

pub struct Watched {
    pub live: bool,
    pub ended: String,
    rows: Vec<Vec<TermRun>>,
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
            Some(Watched::from(sessions, &screen, true, 0))
        } else {
            let screen = LastScreens::new(state_dir).of(&session_id)?;
            let ended = screen["ended"].as_str().and_then(clock::parse);
            Some(Watched::from(sessions, &screen, false, ended.unwrap_or(0)))
        }
    }

    pub fn answer(&self) -> Value {
        let rows: Vec<Vec<Value>> = self
            .rows
            .iter()
            .map(|row| {
                row.iter()
                    .map(|run| {
                        json!({
                            "text": run.text,
                            "fg": Self::hue_json(run.fg),
                            "bg": Self::hue_json(run.bg),
                            "bold": run.style.bold(),
                            "dim": run.style.dim(),
                            "italic": run.style.italic(),
                            "under": run.style.under(),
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

    fn hue_json(hue: TermHue) -> Value {
        match hue {
            TermHue::Text => json!("text"),
            TermHue::Ground => json!("ground"),
            TermHue::Ansi(n) => json!({"ansi": n}),
            TermHue::Rgb { r, g, b } => json!({"rgb": [r, g, b]}),
        }
    }

    fn from(sessions: &dyn Sessions, screen: &Value, live: bool, ended: i64) -> Watched {
        let size = |name: &str| {
            u16::try_from(screen[name].as_u64().unwrap_or(0).clamp(1, MOST)).unwrap_or(1)
        };
        let term_size = TermSize::new(size("cols"), size("rows"));
        let mut rows = Watched::history(sessions, &screen["history"], term_size);
        let history = rows.len();
        rows.extend(match screen["ansi"].as_str() {
            Some(ansi) => Watched::paint(sessions, ansi, term_size),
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

    fn history(sessions: &dyn Sessions, pages: &Value, size: TermSize) -> Vec<Vec<TermRun>> {
        pages
            .as_array()
            .into_iter()
            .flatten()
            .flat_map(|page| {
                let kept = page["rows"].as_u64().and_then(|n| usize::try_from(n).ok());
                let ansi = page["ansi"].as_str().unwrap_or_default();
                sessions
                    .paint_screen(ansi, size)
                    .into_iter()
                    .take(kept.unwrap_or(0))
            })
            .collect()
    }

    fn plain(lines: Option<&Vec<Value>>) -> Vec<Vec<TermRun>> {
        lines
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .map(|line| vec![TermRun::plain(line.to_string())])
            .collect()
    }

    fn paint(sessions: &dyn Sessions, ansi: &str, size: TermSize) -> Vec<Vec<TermRun>> {
        let mut painted = sessions.paint_screen(ansi, size);
        while painted.last().is_some_and(Vec::is_empty) {
            painted.pop();
        }
        painted
    }
}

#[cfg(test)]
#[path = "tests/watch.rs"]
mod tests;
