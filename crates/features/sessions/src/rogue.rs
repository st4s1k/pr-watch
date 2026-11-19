//! The rogue sessions in Errors: hosts nothing of PR Watch owns. Those that two checks in a row found are one warning
//! while they are still there, closed when none is left (a session that only just started is not yet one).
use prw_core::check::Round;
use prw_core::keep;
use prw_errors::Report;

use crate::view::View;

/// The check of the rogue sessions.
pub(crate) struct Rogue;

impl Rogue {
    const SOURCE: &str = "rogue sessions";
    /// The ids the last check found, joined.
    const SEEN: &str = "rogue-seen";

    pub(crate) fn check(round: &mut Round) {
        let (conn, state_dir) = (&mut *round.conn, round.state_dir);
        let Ok(sheet) = View::of(state_dir, conn).sheet() else {
            return;
        };
        let mut found: Vec<String> = sheet
            .iter()
            .filter(|one| one["rogue"] == true)
            .filter_map(|one| one["id"].as_str().map(String::from))
            .collect();
        found.sort();
        let before = keep::Keep::on(conn)
            .note_get(Self::SEEN, "all")
            .ok()
            .flatten()
            .unwrap_or_default();
        let _ = keep::Keep::on(conn).note_put(Self::SEEN, "all", &found.join(","));
        let shown: Vec<&String> = found
            .iter()
            .filter(|id| before.split(',').any(|seen| seen == id.as_str()))
            .collect();
        if shown.is_empty() {
            prw_errors::Record::recovered(state_dir, Self::SOURCE);
            return;
        }
        let names = shown.iter().map(|id| id.as_str()).collect::<Vec<_>>();
        let plural = if names.len() == 1 { "" } else { "s" };
        let mut error = Report::new(
            Self::SOURCE,
            "warning",
            &format!(
                "{} rogue session{plural}: {}",
                names.len(),
                names.join("; ")
            ),
        );
        error.fix_hint =
            Some("Sessions (beside Activity) shows each as a red row: End it closes it.".into());
        error.send(state_dir);
    }
}
