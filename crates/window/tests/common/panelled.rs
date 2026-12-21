use prw_window::accounts::{Access, Accounts};
use prw_window::activity::{ActivityAnswer, ActivityAsk};
use prw_window::addrepo::SeenRepo;
use prw_window::appearance::Appearance;
use prw_window::errors::{Acknowledge, ErrorsAnswer, Reveal};
use prw_window::health::Health;
use prw_window::logs::{LogsAnswer, LogsAsk};
use prw_window::myprs::MyPrs;
use prw_window::panel::{PanelAnswer, PanelPress};
use prw_window::prw::{CardAction, Prw};
use prw_window::reviews::Reviews;
use prw_window::sessions::{Screen, SessionsAnswer};
use prw_window::tickets::{Tickets, TicketsRead};
use prw_window::welcome::Welcome;
use prw_window::whatsnew::WhatsNew;
use std::collections::{BTreeMap, VecDeque};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

type Reply<T> = Receiver<Result<T, String>>;

#[derive(Default)]
pub struct Asked {
    pub panel_reads: usize,
    pub presses: Vec<PanelPress>,
    pub update_checks: usize,
    pub whats_new: Vec<String>,
    pub drawn: usize,
}

pub struct Panelled {
    worlds: Mutex<VecDeque<String>>,
    pub asked: Arc<Mutex<Asked>>,
    pub look: Option<Appearance>,
    pub hold_check: bool,
    held_checks: Mutex<Vec<Sender<Result<String, String>>>>,
}

impl Panelled {
    pub fn new(worlds: &[&str]) -> (Self, Arc<Mutex<Asked>>) {
        let asked = Arc::new(Mutex::new(Asked::default()));
        let fake = Panelled {
            worlds: Mutex::new(
                worlds
                    .iter()
                    .map(std::string::ToString::to_string)
                    .collect(),
            ),
            asked: Arc::clone(&asked),
            look: None,
            hold_check: false,
            held_checks: Mutex::new(Vec::new()),
        };
        (fake, asked)
    }
}

fn silent<T>() -> Reply<T> {
    channel().1
}

impl Prw for Panelled {
    fn layout_store(&self, path: std::path::PathBuf) -> Box<dyn prw_window::layout::LayoutStore> {
        Box::new(crate::common::FileLayoutStore(path))
    }

    fn drawn(&self) {
        self.asked.lock().unwrap().drawn += 1;
    }

    fn panel(&self) -> Reply<PanelAnswer> {
        self.asked.lock().unwrap().panel_reads += 1;
        let mut worlds = self.worlds.lock().unwrap();
        let world = if worlds.len() > 1 {
            worlds.pop_front()
        } else {
            worlds.front().cloned()
        };
        let (send, receive) = channel();
        let _ = send.send(
            serde_json::from_str::<PanelAnswer>(&world.unwrap_or_default())
                .map_err(|why| why.to_string()),
        );
        receive
    }

    fn look(&self) -> Reply<Appearance> {
        let Some(look) = &self.look else {
            return silent();
        };
        let (send, receive) = channel();
        let _ = send.send(Ok(look.clone()));
        receive
    }

    fn panel_press(&self, press: PanelPress) -> Reply<String> {
        self.asked.lock().unwrap().presses.push(press);
        let (send, receive) = channel();
        let _ = send.send(Ok("done".to_string()));
        receive
    }

    fn update_check(&self) -> Reply<String> {
        self.asked.lock().unwrap().update_checks += 1;
        let (send, receive) = channel();
        let _ = send.send(Ok("up to date".to_string()));
        receive
    }

    fn whats_new(&self, version: String) -> Reply<WhatsNew> {
        self.asked.lock().unwrap().whats_new.push(version);
        let (send, receive) = channel();
        let notes = r#"{"ok":true,"more":false,"entries":[{"title":"v1.261.16 · 2026-11-23","lines":[],
            "parts":[{"title":"The window stays in the menu bar","lines":["Closing it hides it.","- **Added** Press `prw press question <KEY>`."]}]}]}"#;
        let _ = send.send(serde_json::from_str::<WhatsNew>(notes).map_err(|why| why.to_string()));
        receive
    }

    fn check_now(&self) -> Receiver<Result<String, String>> {
        let (send, recv) = channel();
        if self.hold_check {
            self.held_checks.lock().unwrap().push(send);
        }
        recv
    }
    fn my_prs(&self) -> Reply<MyPrs> {
        silent()
    }
    fn reviews(&self) -> Reply<Reviews> {
        silent()
    }
    fn card_action(&self, _action: CardAction) -> Reply<String> {
        silent()
    }
    fn seen_repos(&self) -> Reply<Vec<SeenRepo>> {
        silent()
    }
    fn add_repo(&self, _repo: String) -> Reply<String> {
        silent()
    }
    fn accounts(&self) -> Reply<Accounts> {
        silent()
    }
    fn set_setting(&self, _key: String, _value: String) -> Reply<String> {
        silent()
    }
    fn check_access(&self) -> Reply<Access> {
        silent()
    }
    fn test_jira(&self, _site: String, _email: String, _token: String) -> Reply<String> {
        silent()
    }
    fn save_jira_login(&self, _email: String, _token: String) -> Reply<String> {
        silent()
    }
    fn keys(&self) -> Reply<BTreeMap<String, String>> {
        silent()
    }
    fn keep_keys(&self, _keys: BTreeMap<String, String>) -> Reply<String> {
        silent()
    }
    fn welcome(&self) -> Reply<Welcome> {
        silent()
    }
    fn tickets(&self, _read: TicketsRead) -> Reply<Tickets> {
        silent()
    }
    fn errors(&self) -> Reply<ErrorsAnswer> {
        silent()
    }
    fn acknowledge_errors(&self, _which: Acknowledge) -> Reply<String> {
        silent()
    }
    fn health(&self, _fresh: bool) -> Reply<Health> {
        silent()
    }
    fn activity(&self, _ask: ActivityAsk) -> Reply<ActivityAnswer> {
        silent()
    }
    fn logs(&self, _ask: LogsAsk) -> Reply<LogsAnswer> {
        silent()
    }
    fn sessions(&self, _page: usize) -> Reply<SessionsAnswer> {
        silent()
    }
    fn session_screen(&self, _id: String, _since: String) -> Reply<Screen> {
        silent()
    }
    fn reveal(&self, _reveal: Reveal) -> Reply<String> {
        silent()
    }
}
