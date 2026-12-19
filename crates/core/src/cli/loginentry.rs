use crate::cli::login::Login;
use crate::cli::loginstatus::LoginStatus;
use crate::cli::noanswer::NoAnswer;
use crate::cli::Cli;

const KEPT_IN: i64 = 600;
const KEPT_OUT: i64 = 60;
const KEPT_NO_ANSWER: i64 = 600;

pub(crate) struct LoginEntry {
    pub cli: Cli,
    pub login: Login,
    pub at: i64,
    pub again: bool,
    pub running: Option<u64>,
}

impl LoginEntry {
    pub fn new(cli: Cli) -> Self {
        Self {
            cli,
            login: Login::default(),
            at: 0,
            again: false,
            running: None,
        }
    }

    pub fn due(&self, now: i64) -> bool {
        self.again || now - self.at >= self.kept()
    }

    fn kept(&self) -> i64 {
        if self.login.no_answer.is_some() {
            return KEPT_NO_ANSWER;
        }
        match self.login.known {
            Some(LoginStatus::SignedOut(_)) => KEPT_OUT,
            _ => KEPT_IN,
        }
    }

    pub fn finish(&mut self, status: LoginStatus, now: i64) {
        self.at = now;
        self.again = false;
        self.running = None;
        match status {
            LoginStatus::NoAnswer(why) => {
                let since = self.login.no_answer.as_ref().map_or(now, |miss| miss.since);
                self.login.no_answer = Some(NoAnswer { since, why });
            }
            answer => {
                self.login.known = Some(answer);
                self.login.no_answer = None;
            }
        }
    }
}
