// What the window asks of `prw`: the one door to it. The window works nothing out itself; a call here reads a pane's
// JSON from `prw serve` or presses a button of the page (Check now, card switches, the presses a row offers).
use crate::accounts::{Access, Accounts};
use crate::activity::{ActivityAnswer, ActivityAsk};
use crate::addrepo::SeenRepo;
use crate::appearance::Appearance;
use crate::errors::{Acknowledge, ErrorsAnswer, Reveal};
use crate::expand::Comments;
use crate::fields::Fields;
use crate::health::Health;
use crate::logs::{LogsAnswer, LogsAsk};
use crate::merged::{MergedAnswer, MergedPress};
use crate::minepress::MinePress;
use crate::myprs::MyPrs;
use crate::panel::{PanelAnswer, PanelPress};
use crate::pending::{Control, Intent};
use crate::queue::QueueAnswer;
use crate::rebaseask::RebaseFacts;
use crate::recent::{RecentAnswer, RecentAsk};
use crate::reviewnow::Pressed;
use crate::reviews::Reviews;
use crate::sessions::{Screen, ScreenSize, SessionsAnswer};
use crate::stages::StagesAnswer;
use crate::tickets::{Tickets, TicketsRead};
use crate::updateline::UpdateLine;
use crate::usage::UsageAnswer;
use crate::welcome::Welcome;
use crate::whatsnew::WhatsNew;
use std::collections::BTreeMap;
use std::sync::mpsc::Receiver;

/// A press on My PRs (a switch of an opened card's bar or a press a row offers), on PR reviews, on My tickets or on a
/// Sessions row, posted to `prw serve`. A fold is no press: the window keeps what is open.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CardAction {
    AutoFix {
        key: String,
        repo: String,
        number: u32,
        on: bool,
    },
    AutoPush {
        key: String,
        repo: String,
        number: u32,
        on: bool,
    },
    /// A press `prw` offers on a fold row's owner cell (Push, Mark it ready on GitHub, Try the merge again): `word` is
    /// the button word `prw` gave it.
    Press {
        key: String,
        repo: String,
        number: u32,
        word: String,
    },
    /// Start a fix session on the PR, which `prw` offers on a call row that no session holds.
    Start {
        key: String,
        repo: String,
        number: u32,
    },
    /// Approve (or Approve again) on a PR reviews card: your approval of the PR `repo` #`number` at `head`, the one `prw`
    /// named.
    Approve {
        key: String,
        repo: String,
        number: u32,
        head: String,
    },
    /// A press on a Sessions row (Stop, End session, Export, End it): `word` is the button word `prw` gave it, `repo` and
    /// `pr` the review it is for, `id` the session.
    Session {
        id: String,
        repo: Option<String>,
        pr: Option<u32>,
        word: String,
    },
    /// The busy question's answer on a PR reviews card: `how` is `pause`, `add` or `wait`, and `always` keeps it for next
    /// time. The PR is `repo` #`number`, `key` its name.
    Busy {
        key: String,
        repo: String,
        number: u32,
        how: String,
        always: bool,
    },
    /// Open in my session, on a queued line a limit holds: your own session on the PR `key`, started with the line the held
    /// pass would run.
    HeldMine { key: String },
    /// A press on a My tickets row or its opened card: `version` is the ticket's kept step's, from the answer, so `prw`
    /// can tell a stale press. The press is the page's own, posted to `/api/tickets/<act>`.
    Ticket {
        key: String,
        version: String,
        press: TicketPress,
    },
    /// A press of an opened My PRs card that is the page's own and names its PR: a finding's mark or Send, a move of the
    /// telling row, Rebase, Re-run, a comment's mark or Post, a wait's set or clear (`MinePress`).
    Mine {
        key: String,
        repo: String,
        number: u32,
        press: MinePress,
    },
    /// The Auto review switch of a watched repo in the sidebar: `repo` is its GitHub name ("acme/orders").
    RepoAutoReview { repo: String, on: bool },
}

/// What a press on a ticket says. Each is one of the page's ticket presses, as `tickettab.js` sent it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TicketPress {
    /// Stop, after the question it asks: ends the session of the ticket (or of a story's subtasks).
    Stop,
    /// Start (`full` is how far PR Watch goes, picked in Start's dialog) or Resume (`full` is None).
    Start { full: Option<bool> },
    /// Give back: your claim goes.
    Unclaim,
    /// Start in my session: your own session opens on the ticket.
    Mine,
    /// Move (`yes`) or Not now (not `yes`) on the Jira move `prw` asked of you, at `point`.
    JiraMove { point: String, yes: bool },
    /// The card's Fully automatic switch.
    Auto { on: bool },
    /// Build it, on a plan that is ready: the plan session goes on as the build.
    Build,
    /// Send your answer under the question the ticket asks.
    Answer { text: String },
    /// A choice of the dialog open in the ticket's session window: the dialog `id`, its question `question` and the choice
    /// `choice`, both by their place.
    Choose {
        id: String,
        question: usize,
        choice: usize,
    },
}

impl CardAction {
    pub fn keys(&self) -> Vec<(Control, String)> {
        let word = |word: &str, target: &String| (Control::Word(word.to_string()), target.clone());
        let one = match self {
            CardAction::AutoFix { key, .. } => (Control::AutoFix, key.clone()),
            CardAction::AutoPush { key, .. } => (Control::AutoPush, key.clone()),
            CardAction::RepoAutoReview { repo, .. } => (Control::RepoAutoReview, repo.clone()),
            CardAction::Press { key, word: w, .. } => word(w, key),
            CardAction::Session { id, word: w, .. } => (Control::Session(w.clone()), id.clone()),
            CardAction::Busy { key, .. } => (Control::Review("busy".into()), key.clone()),
            CardAction::HeldMine { key } => word("held-mine", key),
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
            CardAction::Ticket {
                key,
                press: TicketPress::Auto { .. },
                ..
            } => (Control::TicketAuto, key.clone()),
            CardAction::Ticket { key, press, .. } => word(&format!("ticket:{press:?}"), key),
        };
        vec![one]
    }

    pub fn intent(&self) -> Option<Intent> {
        match self {
            CardAction::AutoFix { on, .. }
            | CardAction::AutoPush { on, .. }
            | CardAction::RepoAutoReview { on, .. }
            | CardAction::Ticket {
                press: TicketPress::Auto { on },
                ..
            } => Some(Intent::On(*on)),
            CardAction::Mine { press, .. } => press.intent(),
            CardAction::Press { word, .. } | CardAction::Session { word, .. } => {
                Some(Intent::Words(Self::pressing(word)))
            }
            CardAction::Start { .. } => Some(Intent::Words("Starting\u{2026}")),
            CardAction::Approve { .. } => Some(Intent::Words("Approving\u{2026}")),
            CardAction::Busy { how, .. } if how == "wait" => Some(Intent::Words("Queuing\u{2026}")),
            CardAction::Busy { .. } => Some(Intent::Words(Self::pressing("review-now"))),
            CardAction::HeldMine { .. } | CardAction::Ticket { .. } => None,
        }
    }

    fn pressing(word: &str) -> &'static str {
        match word {
            "conflict-solve" => "Solving\u{2026}",
            "review-now" => "Starting the review\u{2026}",
            "merge-again" => "Merging\u{2026}",
            "check-again" => "Trying the fix again\u{2026}",
            "pr-push" => "Pushing\u{2026}",
            "pr-ready" => "Marking it ready\u{2026}",
            "review-stop" => "Stopping\u{2026}",
            "review-close" | "end-rogue" => "Ending\u{2026}",
            "export" => "Exporting\u{2026}",
            _ => "Sending\u{2026}",
        }
    }
}

/// What `prw serve` answered to a Settings tool: `ok` when it did what was asked (a 200 that says `ok`, or a read), and the
/// JSON of the answer. A failure to reach `prw serve` is `{"message": <why>}` with `ok` false.
#[derive(Clone, Debug, PartialEq)]
pub struct Told {
    pub ok: bool,
    pub body: serde_json::Value,
}

impl Told {
    /// An answer that did not come: `why`, in the place of its `message`.
    pub fn failed(why: String) -> Told {
        Told {
            ok: false,
            body: serde_json::json!({"message": why}),
        }
    }

    /// What `prw` said: its `message`, else nothing.
    pub fn message(&self) -> String {
        self.body["message"]
            .as_str()
            .unwrap_or_default()
            .to_string()
    }

    /// The answer as the tool's own type, or why it did not read.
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

/// Why a tool's answer did not read as the type the window asked for.
#[derive(Debug, thiserror::Error)]
pub enum ToldError {
    #[error("could not read the {what} answer: {why}")]
    Unread {
        what: String,
        why: serde_json::Error,
    },
}
pub trait Prw {
    /// Runs a check of everything now, as the page's Check now does. The receiver gets the answer's words, once: what
    /// `prw run` says, or why it could not.
    fn check_now(&self) -> Receiver<String>;

    /// Reads `/api/my-prs` from `prw serve`: the My PRs band and its optional offline cover, or why the read failed.
    fn my_prs(&self) -> Receiver<Result<MyPrs, String>>;

    /// Reads `GET /api/reviews` from `prw serve`: the open PRs of others in their bands, with the offline cover, or why the
    /// read failed.
    fn reviews(&self) -> Receiver<Result<Reviews, String>>;

    /// Reads `GET /api/queue` from `prw serve`: the Review queue's two queues, the reviews that run and the PRs that wait,
    /// or why the read failed. It never answers by default, for a `Prw` that does not read it.
    fn queue(&self) -> Receiver<Result<QueueAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    /// Reads `GET /api/panel` from `prw serve`: the menu-bar icon's look and count and the panel's state, tiles and switches,
    /// or why the read failed. By default it says at once that it does not read it: the top bar reads the answer in every
    /// window, so a read that never came back would keep the window repainting.
    fn panel(&self) -> Receiver<Result<PanelAnswer, String>> {
        let (send, receive) = std::sync::mpsc::channel();
        let _ = send.send(Err("no answer".into()));
        receive
    }

    /// Posts a press of the menu-bar panel (Power on, Shut down, the check interval, a switch) to `prw serve`: `prw`'s words,
    /// or why it did not do it. It never answers by default, for a `Prw` that does not press it.
    fn panel_press(&self, _press: PanelPress) -> Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    /// Reads `GET /api/usage` from `prw serve`: how much of your plan PR Watch uses, the plan's numbers with the read on, the
    /// limits and the chart, or why the read failed. It never answers by default, for a `Prw` that does not read it.
    fn usage(&self) -> Receiver<Result<UsageAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    /// Posts a card action (a switch, or a press `prw` offered) to `prw serve`.
    fn card_action(&self, action: CardAction) -> Receiver<Result<String, String>>;

    /// Posts Review now (and Go first) for the PR `repo` #`number`: a full review, at the front. The receiver gets what `prw`
    /// says (its words, and the question when every worker is busy), or why it did not do it. It never answers by default,
    /// for a `Prw` that does not press it.
    fn review_now(&self, _repo: String, _number: u32) -> Receiver<Result<Pressed, String>> {
        std::sync::mpsc::channel().1
    }

    /// Reads `GET /api/repos/seen` from `prw serve`: your GitHub repos, each marked watched or not, or why the read failed.
    fn seen_repos(&self) -> Receiver<Result<Vec<SeenRepo>, String>>;

    /// Posts `POST /api/repos/add`: watches `repo` (owner/name) with the defaults. The receiver gets `prw`'s words, or why
    /// it refused.
    fn add_repo(&self, repo: String) -> Receiver<Result<String, String>>;

    /// Reads `GET /api/settings` from `prw serve`: GitHub and Credentials, or why the read failed.
    fn accounts(&self) -> Receiver<Result<Accounts, String>>;

    /// Reads `GET /api/settings/fields` from `prw serve`: the plain settings of Settings' other sections, with their values,
    /// or why the read failed. It never answers by default, for a `Prw` that does not read it.
    fn fields(&self) -> Receiver<Result<Fields, String>> {
        std::sync::mpsc::channel().1
    }

    /// Reads `GET /api/settings/fields?find=` from `prw serve`: only the settings Search keeps for `find` (all with none). A `Prw`
    /// that does not search gives all of them.
    fn fields_found(&self, _find: String) -> Receiver<Result<Fields, String>> {
        self.fields()
    }

    /// Posts `POST /api/settings/set`: saves one setting (`key` = `value`, empty clears it to its default). The receiver
    /// gets `prw`'s words, or the key's rule when it is refused.
    fn set_setting(&self, key: String, value: String) -> Receiver<Result<String, String>>;

    /// Posts `POST /api/settings/github/sign-in`: starts `gh auth login --web` for the saved GitHub host.
    fn sign_in(&self) -> Receiver<Result<String, String>>;

    /// Posts `POST /api/settings/github/access`: asks GitHub who you are and whether each watched repo reads.
    fn check_access(&self) -> Receiver<Result<Access, String>>;

    /// Posts `POST /api/settings/jira/test`: asks Jira who the email and token belong to, without saving.
    fn test_jira(
        &self,
        site: String,
        email: String,
        token: String,
    ) -> Receiver<Result<String, String>>;

    /// Posts `POST /api/settings/jira/login`: saves the Jira work email and API token (an empty token keeps the saved one).
    fn save_jira_login(&self, email: String, token: String) -> Receiver<Result<String, String>>;

    /// Reads `GET /api/keys` from `prw serve`: the keys changed from the defaults (action name to key text, `""` for no
    /// key), or why the read failed.
    fn keys(&self) -> Receiver<Result<BTreeMap<String, String>, String>>;

    /// Posts `POST /api/keys`: keeps `keys` as the whole set of changed keys. The receiver gets `prw`'s words, or the
    /// rule the keys break.
    fn keep_keys(&self, keys: BTreeMap<String, String>) -> Receiver<Result<String, String>>;

    /// Reads `GET /api/ui` from `prw serve`: the look it keeps, the mode and the theme of each side, or why the read failed.
    /// It never answers by default, for a `Prw` that does not keep one.
    fn look(&self) -> Receiver<Result<Appearance, String>> {
        std::sync::mpsc::channel().1
    }

    /// Posts `POST /api/ui`: keeps `look`, the mode and the theme of each side. It never answers by default, for a `Prw` that
    /// does not keep one.
    fn keep_look(&self, _look: Appearance) -> Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    /// Reads `GET /api/welcome` from `prw serve`: what PR Watch lacks, one row each (none when nothing is missing), or
    /// why the read failed.
    fn welcome(&self) -> Receiver<Result<Welcome, String>>;

    /// Reads your tickets from `prw serve`: the kept list, or Jira first (`read` says which), as the groups `prw` works
    /// out (none while Jira is signed out), or why the read failed.
    fn tickets(&self, read: TicketsRead) -> Receiver<Result<Tickets, String>>;

    /// Reads `GET /api/errors` from `prw serve`: every error `prw` kept, newest first, with the count the badges show, or
    /// why the read failed.
    fn errors(&self) -> Receiver<Result<ErrorsAnswer, String>>;

    /// Posts `POST /api/errors/acknowledge`: acknowledges every open error, or these. The receiver gets `prw`'s words, or
    /// why it refused.
    fn acknowledge_errors(&self, which: Acknowledge) -> Receiver<Result<String, String>>;

    /// Reads `GET /api/health` from `prw serve`: PR Watch's own checks. `fresh` runs them again and asks `gh` again, as
    /// Check again does; otherwise the last result comes back. An answer without its checks is a failed read.
    fn health(&self, fresh: bool) -> Receiver<Result<Health, String>>;

    /// Reads `GET /api/activity` from `prw serve`: what PR Watch did under your name, the page `ask` names, filtered by `prw`,
    /// or why the read failed.
    fn activity(&self, ask: ActivityAsk) -> Receiver<Result<ActivityAnswer, String>>;

    /// Reads `GET /api/logs` from `prw serve`: the lines of the events log or the errors log that `ask` names, or why the
    /// read failed.
    fn logs(&self, ask: LogsAsk) -> Receiver<Result<LogsAnswer, String>>;

    /// Reads `GET /api/sessions` from `prw serve`: one page of the sessions, `page` counted from 1, each worded by `prw`, or
    /// why the read failed.
    fn sessions(&self, page: usize) -> Receiver<Result<SessionsAnswer, String>>;

    /// Reads `GET /api/sessions/screen` from `prw serve`: the screen of the session `id`, the host's while it runs, else
    /// its last one, or why not (a session with no screen says so). View only: no key goes to the session.
    fn session_screen(&self, id: String) -> Receiver<Result<Screen, String>>;

    /// Posts `POST /api/sessions/size` to `prw serve`: sizes the terminal of the session `id` to `cols` x `rows`, so its program
    /// draws at the width of the screen's dialog, and answers the size it had. No key goes to the session. It never answers
    /// by default, for a `Prw` that does not size.
    fn session_size(
        &self,
        _id: String,
        _cols: u16,
        _rows: u16,
    ) -> Receiver<Result<ScreenSize, String>> {
        std::sync::mpsc::channel().1
    }

    /// Reads `GET /api/update/line` from `prw serve`: what the top bar shows of a found release (the line, the Update button
    /// or nothing) and what its dialog says, or why the read failed. It never answers by default, for a `Prw` that does not read it.
    fn update_line(&self) -> Receiver<Result<UpdateLine, String>> {
        std::sync::mpsc::channel().1
    }

    /// Reads `GET /api/merged` from `prw serve`: the merged PRs of others and yours that stay on the page, narrowed to `repo`
    /// when it is set, or why the read failed. It never answers by default, for a `Prw` that does not read it.
    fn merged(&self, _repo: Option<String>) -> Receiver<Result<MergedAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    /// Posts one of the page's own presses on the Merged lists (`POST /api/merged/remove`, `/branch`, `/clear` or `/branches`).
    /// The receiver gets `prw`'s words, or why it did not do it. It never answers by default, for a `Prw` that does not press it.
    fn merged_press(&self, _press: MergedPress) -> Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    /// Reads `GET /api/recent` from `prw serve`: one page of what happened, the page `ask` names, or why the read failed. It
    /// never answers by default, for a `Prw` that does not read it.
    fn recent(&self, _ask: RecentAsk) -> Receiver<Result<RecentAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    /// Posts `POST /api/update`: installs the newest release. The receiver gets `prw`'s words, or why it did not update. It never
    /// answers by default, for a `Prw` that does not press it.
    fn update_now(&self) -> Receiver<Result<String, String>> {
        std::sync::mpsc::channel().1
    }

    /// Posts `POST /api/update/check`: looks for a new release now. The receiver gets `prw`'s words ("You have the latest
    /// version", "Update available: v1.2.0"), or why the look failed. By default it says at once that it does not look.
    fn update_check(&self) -> Receiver<Result<String, String>> {
        let (send, receive) = std::sync::mpsc::channel();
        let _ = send.send(Err("no answer".into()));
        receive
    }

    /// Reads `GET /api/whatsnew?at=<version>` from `prw serve`: the changelog's notes of `version`, or why they could not be
    /// read. By default it says at once that it does not read them.
    fn whats_new(&self, _version: String) -> Receiver<Result<WhatsNew, String>> {
        let (send, receive) = std::sync::mpsc::channel();
        let _ = send.send(Err("no answer".into()));
        receive
    }

    /// Reads `GET /api/stages` from `prw serve`: the Stages map of `key` (`ticket:KEY` for a ticket's or a story's, `repo#number`
    /// for a PR's), worded and lit by `prw`, or why it could not. It never answers by default, for a `Prw` that does not
    /// read it.
    fn stages(&self, _key: String) -> Receiver<Result<StagesAnswer, String>> {
        std::sync::mpsc::channel().1
    }

    /// Asks `POST /api/action rebase-now` what Rebase now (one key) or Rebase all behind (several) would do, read from
    /// GitHub now, and changes nothing: each PR with its branch, how far behind it is, the approvals a push may drop and the
    /// PRs built on it. It never answers by default, for a `Prw` that does not ask.
    fn rebase_ask(&self, _keys: Vec<String>) -> Receiver<Result<RebaseFacts, String>> {
        std::sync::mpsc::channel().1
    }

    /// Reads `GET /api/tickets/comments` from `prw serve`: the Jira comments of the ticket `key` and of the subtasks of a
    /// story, or why Jira could not be read. It never answers by default, for a `Prw` that does not read them.
    fn comments(&self, _key: String) -> Receiver<Result<Comments, String>> {
        std::sync::mpsc::channel().1
    }

    /// Posts `POST /api/action` with the word of the Logs folder, the Support bundle or one log's file: `prw` shows it in
    /// Finder.
    fn reveal(&self, reveal: Reveal) -> Receiver<Result<String, String>>;

    /// Reads the JSON of a Settings tool from `prw serve` (`path` is its address, with its query): what `prw` answered, or why
    /// it did not. It never answers by default, for a `Prw` that does not read it.
    fn tool_read(&self, _path: String) -> Receiver<Told> {
        std::sync::mpsc::channel().1
    }

    /// Posts `body` to a Settings tool's address: what `prw` answered, whether it did the press or refused it with its
    /// words, its errors by key and the view after it. It never answers by default, for a `Prw` that does not press it.
    fn tool_post(&self, _path: String, _body: serde_json::Value) -> Receiver<Told> {
        std::sync::mpsc::channel().1
    }
}
