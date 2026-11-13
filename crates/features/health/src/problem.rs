//! One thing wrong the health check found: its rule, what is wrong, since when, and the line that says it.
use prw_core::checkouts::Refused;
use prw_core::door::Machine;
use prw_core::prkey::PrKey;
use prw_core::statedir::StateDir;
use prw_core::{clock, store};
use prw_pr::pr::Pr;
/// One thing wrong: a stable id (its rule first, `rule:what`), what is wrong, since when and the detail if any.
pub struct Problem {
    pub id: String,
    pub text: String,
    pub since: Option<i64>,
    pub detail: String,
    /// A fix of its own, where the rule's fix does not fit this one.
    pub fix: Option<&'static str>,
}

impl Problem {
    pub fn new(id: &str, text: String) -> Problem {
        Problem {
            id: id.into(),
            text,
            since: None,
            detail: String::new(),
            fix: None,
        }
    }

    pub fn with_fix(self, fix: &'static str) -> Problem {
        Problem {
            fix: Some(fix),
            ..self
        }
    }

    pub fn since(self, at: i64, detail: &str) -> Problem {
        Problem {
            since: Some(at),
            detail: detail.into(),
            ..self
        }
    }

    /// The rule that found it: the id before its first colon.
    pub fn rule(&self) -> &str {
        self.id.split(':').next().unwrap_or_default()
    }

    /// Who must act: you for a login, else the app.
    pub fn owner(&self) -> &'static str {
        if self.rule() == "login" {
            "you"
        } else {
            "app"
        }
    }

    /// `<what>[ since HH:MM UTC][: <detail>] · <owner> · <rule>`
    pub fn line(&self) -> String {
        let since = self
            .since
            .map(|at| format!(" since {}", since_words(at)))
            .unwrap_or_default();
        let detail = if self.detail.is_empty() {
            String::new()
        } else {
            format!(": {}", self.detail)
        };
        format!(
            "{}{since}{detail} · {} · {}",
            self.text,
            self.owner(),
            self.rule()
        )
    }

    /// Each PR whose rebase or conflict session checks refused twice in a row or more, while it still waits for it:
    /// the PR and the reason, which names who holds it.
    pub fn refused(state_dir: &StateDir) -> Vec<Problem> {
        let Ok(conn) = store::open(&state_dir.db()) else {
            return Vec::new();
        };
        let waits = |key: &str| {
            let state = Machine::<Pr>::read(&conn, key)
                .ok()
                .and_then(|machine| machine.state());
            matches!(state, Some(Pr::BehindMain | Pr::ConflictsWithMain))
        };
        Refused::listed(&conn)
            .iter()
            .filter(|(key, one)| one.count >= 2 && waits(key))
            .map(|(key, one)| {
                Problem::new(
                    &format!("refused:{key}"),
                    format!("{} is not rebased: {}", PrKey::shown_of(key), one.why),
                )
                .since(one.since, "")
            })
            .collect()
    }
}

/// `HH:MM UTC` for today, `YYYY-MM-DD HH:MM UTC` for another day.
pub(crate) fn since_words(at: i64) -> String {
    let stamp = clock::stamp(at);
    let time = &stamp[11..16];
    if clock::day(at) == clock::day(clock::now()) {
        format!("{time} UTC")
    } else {
        format!("{} {time} UTC", &stamp[..10])
    }
}
