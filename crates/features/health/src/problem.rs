use prw_pr::pr::Pr;
use prw_store::checkouts::Refused;
use prw_store::door::Machine;
use prw_store::store;
use prw_types::clock;
use prw_types::failure::Failure;
use prw_types::prkey::PrKey;
use prw_types::statedir::StateDir;

#[derive(Debug, thiserror::Error)]
pub(crate) enum Error {
    #[error("{0}")]
    Store(#[from] prw_store::StoreError),
    #[error("{0}")]
    Sessions(#[from] prw_sessions::Error),
    #[error("{0}")]
    Errors(#[from] prw_errors::Error),
    #[error("{0}")]
    Read(Failure),
}

impl From<Failure> for Error {
    fn from(why: Failure) -> Error {
        Error::Read(why)
    }
}

pub struct Problem {
    pub id: String,
    pub text: String,
    pub since: Option<i64>,
    pub detail: String,
    pub fix: Option<String>,
    pub sign_in: Option<String>,
    pub command: Option<String>,
}

impl Problem {
    pub fn new(id: &str, text: String) -> Problem {
        Problem {
            id: id.into(),
            text,
            since: None,
            detail: String::new(),
            fix: None,
            sign_in: None,
            command: None,
        }
    }

    #[must_use]
    pub fn with_fix(self, fix: impl Into<String>) -> Problem {
        Problem {
            fix: Some(fix.into()),
            ..self
        }
    }

    #[must_use]
    pub fn with_sign_in(self, target: impl Into<String>, command: impl Into<String>) -> Problem {
        Problem {
            sign_in: Some(target.into()),
            command: Some(command.into()),
            ..self
        }
    }

    #[must_use]
    pub fn since(self, at: i64, detail: &str) -> Problem {
        Problem {
            since: Some(at),
            detail: detail.into(),
            ..self
        }
    }

    pub fn rule(&self) -> &str {
        self.id.split(':').next().unwrap_or_default()
    }

    pub fn owner(&self) -> &'static str {
        if self.rule() == "login" {
            "you"
        } else {
            "app"
        }
    }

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

    pub(crate) fn refused(state_dir: &StateDir) -> Result<Vec<Problem>, Error> {
        let conn = store::open(&state_dir.db())?;
        let waits = |key: &str| {
            let state = Machine::<Pr>::read(&conn, key)
                .ok()
                .and_then(|machine| machine.state());
            matches!(state, Some(Pr::BehindMain | Pr::ConflictsWithMain))
        };
        Ok(Refused::listed(&conn)
            .iter()
            .filter(|(key, one)| one.count >= 2 && waits(key))
            .map(|(key, one)| {
                Problem::new(
                    &format!("refused:{key}"),
                    format!("{} is not rebased: {}", PrKey::shown_of(key), one.why),
                )
                .since(one.since, "")
            })
            .collect())
    }
}

pub(crate) fn since_words(at: i64) -> String {
    let stamp = clock::stamp(at);
    let time = &stamp[11..16];
    if clock::day(at) == clock::day(clock::now()) {
        format!("{time} UTC")
    } else {
        format!("{} {time} UTC", &stamp[..10])
    }
}
