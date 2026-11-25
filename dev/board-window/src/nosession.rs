// A Session or Clean up that cannot act yet: greyed, its reason on hover, no note and no command when pressed.
use crate::controls::{Controls, Kind};
use crate::icons::Icon;
use crate::read;
use crate::reader::flight::InFlight;
use crate::reader::runner::Runner;
use crate::reader::shipping::StageState;
use crate::run::Cmd;
use crate::{Board, Error};
use eframe::egui::Ui;
use serde_json::Value;

/// The Session actions that cannot act yet
pub struct NoSession;

impl NoSession {
    /// An action that is greyed with `why` on hover while it has one, else the plain action; true when pressed
    #[allow(clippy::too_many_arguments)]
    pub fn action_why(
        ui: &mut Ui,
        b: &mut Board,
        icon: Icon,
        words: &str,
        owner: &str,
        kind: Kind,
        why: Option<&str>,
        cmd: Cmd,
    ) -> bool {
        match why {
            None => Controls::action(ui, b, icon, words, owner, kind, cmd),
            Some(why) => {
                ui.add_enabled(false, Controls::button_face(icon, words, kind))
                    .on_disabled_hover_text(why);
                false
            }
        }
    }

    /// Why a lane's Session is greyed: none while a session of the lane runs; else the ps error, or the step that runs none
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

    /// Why a runner row's Session is greyed: the runner's own error, nothing building, or what its lane's flight says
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
