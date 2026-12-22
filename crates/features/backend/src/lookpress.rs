use std::sync::Arc;

use prw_answers::look::{Look, LookAnswer, LookSaved};
use prw_answers::refusal::Refusal;
use prw_store::keep;
use prw_store::store::{Db, Store};
use prw_types::loads::{Load, Loads};
use prw_types::statedir::StateDir;
use serde_json::Value;

use crate::error::Read;
use crate::keepwrites::LookKept;
use crate::runtime::AppRuntime;

type Keep = (&'static str, fn(&str) -> bool);

const LOOK: [Keep; 7] = [
    ("theme", LookPress::theme_id),
    ("motion", |v| v == "reduce" || v == "full"),
    ("mode", |v| ["dark", "light", "system"].contains(&v)),
    ("darkTheme", LookPress::theme_id),
    ("lightTheme", LookPress::theme_id),
    ("sideWidth", |v| {
        (1..=4).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_digit())
    }),
    ("whatsNewSeen", |v| {
        (1..=40).contains(&v.len())
            && v.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"_.+-".contains(&b))
    }),
];

pub struct LookPress;

impl LookPress {
    fn theme_id(v: &str) -> bool {
        (1..=24).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_lowercase())
    }

    pub fn look_on_typed(conn: &Db) -> Look {
        Loads::note(Load::Look);
        Self::parsed(keep::Keep::on(conn).serve_get("ui").ok().flatten())
    }

    pub(crate) fn parsed(kept: Option<String>) -> Look {
        let saved: Value = kept
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or(Value::Null);
        let read = |at: usize| {
            let (key, fits) = LOOK[at];
            saved[key]
                .as_str()
                .filter(|value| fits(value))
                .map(str::to_string)
        };
        Look {
            theme: read(0),
            motion: read(1),
            mode: read(2),
            dark_theme: read(3),
            light_theme: read(4),
            side_width: read(5),
            whats_new_seen: read(6),
        }
    }

    pub fn look_on(conn: &Db) -> Value {
        serde_json::to_value(Self::look_on_typed(conn)).unwrap_or_else(|_| serde_json::json!({}))
    }

    pub fn look_kept(state_dir: &StateDir) -> Result<Look, Read> {
        let conn = Store::open_read(&state_dir.db())?;
        Ok(Self::parsed(keep::Keep::on(&conn).serve_get("ui")?))
    }

    pub fn look_typed(state_dir: &StateDir) -> Look {
        Self::look_kept(state_dir).unwrap_or_default()
    }

    pub fn read_typed(state_dir: &StateDir) -> LookAnswer {
        LookAnswer {
            ui: Self::look_typed(state_dir),
        }
    }

    pub fn save_typed(runtime: &Arc<AppRuntime>, look: &Look) -> Result<LookSaved, Refusal> {
        let given = [
            &look.theme,
            &look.motion,
            &look.mode,
            &look.dark_theme,
            &look.light_theme,
            &look.side_width,
            &look.whats_new_seen,
        ];
        let mut kept = 0usize;
        let mut wrong: Vec<&str> = Vec::new();
        for ((key, fits), value) in LOOK.iter().zip(given) {
            if let Some(value) = value {
                if fits(value) {
                    kept += 1;
                } else {
                    wrong.push(*key);
                }
            }
        }
        if kept == 0 || !wrong.is_empty() {
            let said = if wrong.is_empty() {
                "nothing given".to_string()
            } else {
                wrong.join(", ")
            };
            return Err(Refusal::bad_input(format!("not kept: {said}")));
        }
        match runtime.write_blocking(LookKept { look: look.clone() }) {
            Ok(Ok(ui)) => {
                runtime.nudge();
                Ok(LookSaved { ok: true, ui })
            }
            Ok(Err(why)) => Err(Refusal::bad_input(format!("not kept: {}", why.line))),
            Err(why) => Err(Refusal::bad_input(format!("not kept: {why}"))),
        }
    }
}

#[cfg(test)]
#[path = "tests/lookpress.rs"]
pub(crate) mod tests;
