use crate::controls::{Controls, Kind};
use crate::read;
use crate::reader::flight::InFlight;
use crate::reader::runner::Runner;
use crate::reader::shipping::StageState;
use crate::run::Cmd;
use crate::{Board, Error};
use eframe::egui::Ui;
use prw_ui::icons::Icon;
use serde_json::Value;

pub struct NoSession;

#[derive(Clone, Copy)]
pub struct ActionFace<'a> {
    pub icon: Icon,
    pub words: &'a str,
    pub kind: Kind,
}

impl NoSession {
    pub fn action_why(
        ui: &mut Ui,
        b: &mut Board,
        face: &ActionFace,
        owner: &str,
        why: Option<&str>,
        cmd: Cmd,
    ) -> bool {
        let ActionFace { icon, words, kind } = *face;
        match why {
            None => Controls::action(ui, b, icon, words, owner, kind, cmd),
            Some(why) => {
                ui.add_enabled_ui(false, |ui| Controls::plain_button(ui, icon, words, kind))
                    .inner
                    .on_disabled_hover_text(why);
                false
            }
        }
    }

    pub fn flight_why(r: &Value, lane: &str, flight: &Result<InFlight, Error>) -> Option<String> {
        if read::runner_session(r, lane).is_some() {
            return None;
        }
        if let Some(ps) = read::sessions(r).ps {
            return Some(ps);
        }
        if let Ok(InFlight::Item(f)) = flight {
            if let Some(s) = f.stages.iter().find(|s| s.state != StageState::Done) {
                return Some(format!("No session runs in {}.", s.name.word()));
            }
        }
        Some("No session runs now.".into())
    }

    pub fn row_why(
        r: &Value,
        lane: &str,
        runner: &Result<Runner, Error>,
        building: bool,
    ) -> Option<String> {
        if let Err(e) = runner {
            return Some(e.to_string());
        }
        if !building {
            return Some("Nothing builds, so no session runs to open.".into());
        }
        Self::flight_why(r, lane, &read::flight(r, lane))
    }
}
