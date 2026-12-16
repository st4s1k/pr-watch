use crate::accounts::{Access, Accounts};
use crate::activity::{ActivityAnswer, ActivityAsk};
use crate::addrepo::SeenRepo;
use crate::appearance::Appearance;
use crate::claimask::ClaimQuestion;
use crate::errors::{Acknowledge, ErrorsAnswer, Reveal};
use crate::expand::Comments;
use crate::fields::Fields;
use crate::health::Health;
use crate::history::HistoryAnswer;
use crate::logs::{LogsAnswer, LogsAsk};
use crate::merged::{MergedAnswer, MergedPress};
use crate::minepress::MinePress;
use crate::myprs::MyPrs;
use crate::panel::{PanelAnswer, PanelPress};
use crate::pending::{Control, Flight, Intent, Listed};
use crate::queue::QueueAnswer;
use crate::queuepress::QueuePress;
use crate::rebaseask::RebaseFacts;
use crate::recent::{RecentAnswer, RecentAsk};
use crate::reviewnow::Pressed;
use crate::reviews::Reviews;
use crate::sessions::{Screen, ScreenSize, SessionsAnswer};
use crate::stages::StagesAnswer;
use crate::tickets::{Tickets, TicketsRead};
use crate::updateline::{InstallDone, UpdateLine};
use crate::usage::UsageAnswer;
use crate::welcome::Welcome;
use crate::whatsnew::WhatsNew;
use prw_types::prkey::{PrKey, PrNumber};
use std::collections::BTreeMap;
use std::sync::mpsc::Receiver;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CardAction {
    AutoFix {
        key: String,
        repo: String,
        number: PrNumber,
        on: bool,
    },
    AutoPush {
        key: String,
        repo: String,
        number: PrNumber,
        on: bool,
    },
    Press {
        key: String,
        repo: String,
        number: PrNumber,
        word: String,
    },
    Start {
        key: String,
        repo: String,
        number: PrNumber,
    },
    Approve {
        key: String,
        repo: String,
        number: PrNumber,
        head: String,
    },
    Session {
        id: String,
        repo: Option<String>,
        pr: Option<PrNumber>,
        key: String,
        word: String,
    },
    Busy {
        key: String,
        repo: String,
        number: PrNumber,
        how: String,
        always: bool,
    },
    HeldMine {
        key: String,
    },
    ReviewNow {
        key: String,
        repo: String,
        number: PrNumber,
    },
    ReviewResume {
        key: String,
        repo: String,
        number: PrNumber,
        force: bool,
    },
    PrAutoReview {
        key: String,
        repo: String,
        number: PrNumber,
        on: bool,
    },
    Ticket {
        key: String,
        version: String,
        press: TicketPress,
    },
    Mine {
        key: String,
        repo: String,
        number: PrNumber,
        press: MinePress,
    },
    RepoAutoReview {
        repo: String,
        on: bool,
    },
    AutoReview {
        on: bool,
    },
    Queue {
        press: QueuePress,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TicketPress {
    Stop,
    Start {
        full: Option<bool>,
    },
    Unclaim,
    Mine,
    JiraMove {
        point: String,
        yes: bool,
    },
    Auto {
        on: bool,
    },
    Build,
    Answer {
        text: String,
    },
    Choose {
        id: String,
        question: usize,
        choice: usize,
    },
    Steps {
        does: String,
        step: String,
    },
    QuestionDismiss {
        id: String,
    },
}

impl TicketPress {
    pub fn control(&self) -> Control {
        let word = match self {
            TicketPress::Auto { .. } => return Control::TicketAuto,
            TicketPress::Choose {
                question, choice, ..
            } => return Control::Ticket(format!("choose:{question}:{choice}")),
            TicketPress::Stop => "stop",
            TicketPress::Start { .. } => "start",
            TicketPress::Unclaim => "unclaim",
            TicketPress::Mine => "mine",
            TicketPress::JiraMove { yes: true, .. } => "move",
            TicketPress::JiraMove { yes: false, .. } => "not-now",
            TicketPress::Build => "build",
            TicketPress::Answer { .. } => "answer",
            TicketPress::Steps { does, step } => {
                return Control::Ticket(match does.as_str() {
                    "done" => "steps-done".into(),
                    "give" => format!("step-give:{step}"),
                    _ => format!("step-tick:{step}"),
                })
            }
            TicketPress::QuestionDismiss { id } => {
                return Control::Ticket(format!("question-dismiss:{id}"));
            }
        };
        Control::Ticket(word.to_string())
    }

    pub fn intent(&self) -> Intent {
        let words = match self {
            TicketPress::Auto { on } => return Intent::On(*on),
            TicketPress::Answer { text } => return Intent::Picked(text.clone()),
            TicketPress::Stop => "Stopping\u{2026}",
            TicketPress::Start { full: Some(_) } | TicketPress::Mine => "Starting\u{2026}",
            TicketPress::Start { full: None } => "Resuming\u{2026}",
            TicketPress::Unclaim => "Claiming\u{2026}",
            TicketPress::JiraMove { yes: true, .. } => "Moving\u{2026}",
            TicketPress::Steps { does, .. } if does == "done" => "Moving\u{2026}",
            TicketPress::Build => "Building\u{2026}",
            TicketPress::JiraMove { yes: false, .. }
            | TicketPress::Choose { .. }
            | TicketPress::Steps { .. } => "Sending\u{2026}",
            TicketPress::QuestionDismiss { .. } => "Dismissing\u{2026}",
        };
        Intent::Words(words)
    }
}

impl CardAction {
    pub fn keys(&self) -> Vec<(Control, String)> {
        let word = |word: &str, target: &String| (Control::Word(word.to_string()), target.clone());
        let in_each_list = |word: &str, target: &String| {
            [Control::Word, Control::Review, Control::Queue]
                .map(|control| (control(word.to_string()), target.clone()))
                .to_vec()
        };
        let one = match self {
            CardAction::AutoFix { key, .. } => (Control::AutoFix, key.clone()),
            CardAction::AutoPush { key, .. } => (Control::AutoPush, key.clone()),
            CardAction::RepoAutoReview { repo, .. } => (Control::RepoAutoReview, repo.clone()),
            CardAction::AutoReview { .. } => (Control::AutoReview, String::new()),
            CardAction::PrAutoReview { key, .. } => {
                return [Listed::MyPrs, Listed::Reviews]
                    .map(|list| (Control::PrAutoReview(list), key.clone()))
                    .to_vec()
            }
            CardAction::Press { key, word: w, .. } => return in_each_list(w, key),
            CardAction::Session { id, word: w, .. } => (Control::Session(w.clone()), id.clone()),
            CardAction::Busy { key, .. } => (Control::Review("busy".into()), key.clone()),
            CardAction::HeldMine { key } => return in_each_list("held-mine", key),
            CardAction::ReviewNow { key, .. } => {
                (Control::Review("review-now".into()), key.clone())
            }
            CardAction::ReviewResume { key, .. } => {
                (Control::Review("review-resume".into()), key.clone())
            }
            CardAction::Start { key, .. } => word("start", key),
            CardAction::Approve { key, .. } => (Control::Review("approve".into()), key.clone()),
            CardAction::Mine {
                press: MinePress::Rebase { keys },
                ..
            } => {
                return keys
                    .iter()
                    .map(|key| (Control::Rebase, key.clone()))
                    .collect()
            }
            CardAction::Mine { key, press, .. } => (press.control(), key.clone()),
            CardAction::Ticket { key, press, .. } => {
                let mut keys = vec![(press.control(), key.clone())];
                if *press == TicketPress::Stop {
                    keys.push(word("ticket-stop", key));
                } else if *press == TicketPress::Unclaim {
                    keys.push(word("ticket-unclaim", key));
                }
                return keys;
            }
            CardAction::Queue { press } => return press.keys(),
        };
        vec![one]
    }

    pub fn intent(&self) -> Option<Intent> {
        match self {
            CardAction::AutoFix { on, .. }
            | CardAction::AutoPush { on, .. }
            | CardAction::RepoAutoReview { on, .. }
            | CardAction::AutoReview { on }
            | CardAction::PrAutoReview { on, .. } => Some(Intent::On(*on)),
            CardAction::Ticket { press, .. } => Some(press.intent()),
            CardAction::Mine { press, .. } => press.intent(),
            CardAction::Press { word, .. } | CardAction::Session { word, .. } => {
                Some(Intent::Words(Self::pressing(word)))
            }
            CardAction::Start { .. } => Some(Intent::Words("Starting\u{2026}")),
            CardAction::Approve { .. } => Some(Intent::Words("Approving\u{2026}")),
            CardAction::Busy { how, .. } if how == "wait" => Some(Intent::Words("Queuing\u{2026}")),
            CardAction::Busy { .. } => Some(Intent::Words(Self::pressing("review-now"))),
            CardAction::HeldMine { .. } => Some(Intent::Words("Opening\u{2026}")),
            CardAction::ReviewNow { .. } => Some(Intent::Words("Queuing\u{2026}")),
            CardAction::ReviewResume { .. } => Some(Intent::Words("Resuming\u{2026}")),
            CardAction::Queue { press } => Some(press.intent()),
        }
    }

    pub fn send(self, prw: &dyn Prw) -> Box<dyn Flight> {
        match self {
            CardAction::ReviewNow { repo, number, .. } => {
                let pr = repo
                    .parse()
                    .map_or_else(|_| PrKey::empty(number), |name| PrKey::new(name, number));
                Box::new(prw.review_now(pr))
            }
            CardAction::Queue { press } => {
                let (path, body) = press.wire();
                Box::new(prw.tool_post(path.into(), body))
            }
            action => Box::new(prw.card_action(action)),
        }
    }

    fn pressing(word: &str) -> &'static str {
        match word {
            "conflict-solve" => "Solving\u{2026}",
            "review-now" | "review-mine" => "Starting the review\u{2026}",
            "merge-again" => "Merging\u{2026}",
            "check-again" => "Trying the fix again\u{2026}",
            "pr-push" => "Pushing\u{2026}",
            "pr-ready" => "Marking it ready\u{2026}",
            "review-stop" | "pr-stop" | "ticket-stop" => "Stopping\u{2026}",
            "review-pause" => "Pausing\u{2026}",
            "review-resume" | "pr-resume" => "Resuming\u{2026}",
            "quiet-move" => "Moving\u{2026}",
            "review-close" | "end-rogue" | "session-end" => "Ending\u{2026}",
            "export" => "Exporting\u{2026}",
            _ => "Sending\u{2026}",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Told {
    pub ok: bool,
    pub body: serde_json::Value,
}

impl Told {
    pub fn failed(why: &str) -> Told {
        Told {
            ok: false,
            body: serde_json::json!({"message": why}),
        }
    }

    pub fn message(&self) -> String {
        self.body["message"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    }

    pub fn read<T: serde::de::DeserializeOwned>(&self, key: &str) -> Result<T, ToldError> {
        let part = if key.is_empty() {
            &self.body
        } else {
            &self.body[key]
        };
        serde_json::from_value(part.clone()).map_err(|why| ToldError::Unread {
            what: if key.is_empty() { "tool" } else { key }.to_string(),
            why,
        })
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ToldError {
    #[error("could not read the {what} answer: {why}")]
    Unread {
        what: String,
        why: serde_json::Error,
    },
}
pub trait Prw {
    fn check_now(&self) -> Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    fn my_prs(&self) -> Receiver<Result<MyPrs, String>> {
        std::sync::mpsc::channel().1
    }

    fn reviews(&self) -> Receiver<Result<Reviews, String>> {
        std::sync::mpsc::channel().1
    }

    fn queue(&self) -> Receiver<Result<QueueAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    fn panel(&self) -> Receiver<Result<PanelAnswer, String>> {
        let (send, receive) = std::sync::mpsc::channel();
        let _ = send.send(Err("no answer".into()));
        receive
    }

    fn panel_press(&self, _press: PanelPress) -> Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    fn usage(&self) -> Receiver<Result<UsageAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    fn card_action(&self, _action: CardAction) -> Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    fn review_now(&self, _pr: PrKey) -> Receiver<Result<Pressed, String>> {
        std::sync::mpsc::channel().1
    }

    fn seen_repos(&self) -> Receiver<Result<Vec<SeenRepo>, String>> {
        std::sync::mpsc::channel().1
    }

    fn add_repo(&self, _repo: String) -> Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    fn accounts(&self) -> Receiver<Result<Accounts, String>> {
        std::sync::mpsc::channel().1
    }

    fn fields(&self) -> Receiver<Result<Fields, String>> {
        std::sync::mpsc::channel().1
    }

    fn fields_found(&self, _find: String) -> Receiver<Result<Fields, String>> {
        self.fields()
    }

    fn set_setting(&self, _key: String, _value: String) -> Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    fn sign_in_target(&self, _target: String) -> Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    fn save_github_token(&self, _host: String, _token: String) -> Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    fn send_sign_in_code(
        &self,
        _target: String,
        _code: String,
    ) -> Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    fn send_sign_in_enter(&self, _target: String) -> Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    fn cancel_sign_in(&self, _target: String) -> Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    fn check_access(&self) -> Receiver<Result<Access, String>> {
        std::sync::mpsc::channel().1
    }

    fn test_jira(
        &self,
        _site: String,
        _email: String,
        _token: String,
    ) -> Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    fn save_jira_login(&self, _email: String, _token: String) -> Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    fn keys(&self) -> Receiver<Result<BTreeMap<String, String>, String>> {
        std::sync::mpsc::channel().1
    }

    fn keep_keys(&self, _keys: BTreeMap<String, String>) -> Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    fn look(&self) -> Receiver<Result<Appearance, String>> {
        std::sync::mpsc::channel().1
    }

    fn keep_look(&self, _look: Appearance) -> Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    fn welcome(&self) -> Receiver<Result<Welcome, String>> {
        std::sync::mpsc::channel().1
    }

    fn tickets(&self, _read: TicketsRead) -> Receiver<Result<Tickets, String>> {
        std::sync::mpsc::channel().1
    }

    fn errors(&self) -> Receiver<Result<ErrorsAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    fn acknowledge_errors(&self, _which: Acknowledge) -> Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    fn health(&self, _fresh: bool) -> Receiver<Result<Health, String>> {
        std::sync::mpsc::channel().1
    }

    fn activity(&self, _ask: ActivityAsk) -> Receiver<Result<ActivityAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    fn logs(&self, _ask: LogsAsk) -> Receiver<Result<LogsAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    fn sessions(&self, _page: usize) -> Receiver<Result<SessionsAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    fn session_screen(&self, _id: String, _since: String) -> Receiver<Result<Screen, String>> {
        std::sync::mpsc::channel().1
    }

    fn session_size(
        &self,
        _id: String,
        _cols: u16,
        _rows: u16,
    ) -> Receiver<Result<ScreenSize, String>> {
        std::sync::mpsc::channel().1
    }

    fn session_keys(&self, _id: String, _keys: String) -> Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    fn update_line(&self) -> Receiver<Result<UpdateLine, String>> {
        std::sync::mpsc::channel().1
    }

    fn merged(&self, _repo: Option<String>) -> Receiver<Result<MergedAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    fn history(&self, _open: bool) -> Receiver<Result<HistoryAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    fn merged_press(&self, _press: MergedPress) -> Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    fn recent(&self, _ask: RecentAsk) -> Receiver<Result<RecentAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    fn update_now(&self) -> Receiver<Result<InstallDone, String>> {
        std::sync::mpsc::channel().1
    }

    fn update_now_edition(
        &self,
        _edition: Option<String>,
    ) -> Receiver<Result<InstallDone, String>> {
        self.update_now()
    }

    fn install_plus(&self) -> Receiver<Result<InstallDone, String>> {
        std::sync::mpsc::channel().1
    }

    fn update_check(&self) -> Receiver<Result<String, String>> {
        let (send, receive) = std::sync::mpsc::channel();
        let _ = send.send(Err("no answer".into()));
        receive
    }

    fn whats_new(&self, _version: String) -> Receiver<Result<WhatsNew, String>> {
        let (send, receive) = std::sync::mpsc::channel();
        let _ = send.send(Err("no answer".into()));
        receive
    }

    fn stages(&self, _key: String) -> Receiver<Result<StagesAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    fn rebase_ask(&self, _keys: Vec<String>) -> Receiver<Result<RebaseFacts, String>> {
        std::sync::mpsc::channel().1
    }

    fn claim_ask(&self, _key: String) -> Receiver<Result<ClaimQuestion, String>> {
        std::sync::mpsc::channel().1
    }

    fn comments(&self, _key: String) -> Receiver<Result<Comments, String>> {
        std::sync::mpsc::channel().1
    }

    fn reveal(&self, _reveal: Reveal) -> Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    fn tool_read(&self, _path: String) -> Receiver<Told> {
        std::sync::mpsc::channel().1
    }

    fn tool_post(&self, _path: String, _body: serde_json::Value) -> Receiver<Told> {
        std::sync::mpsc::channel().1
    }

    fn changes(&self) -> Option<Receiver<()>> {
        None
    }

    fn draw_lag(&self, _key: &str, _state: &str, _gap_secs: i64) {}
}
