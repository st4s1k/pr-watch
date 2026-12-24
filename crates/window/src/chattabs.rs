use crate::ask::Ask;
use crate::chatlook::ChatLook;
use crate::chatpane::ChatGo;
use crate::chatstate::{ChatEvent, ChatState, ChatUse};
use crate::chattabview::{CLEAR_SUB, CLEAR_TITLE, CLEAR_YES};
use crate::desk::Desk;
use crate::draftstate::DraftOut;
use crate::prw::{CardAction, Prw};
use crate::sessions::Watch;
use eframe::egui::Context;
use prw_ui::tabs::TabMark;

pub enum ChatOut {
    Open(ChatUse),
    #[cfg(feature = "dev")]
    DevChat,
    Terminal(Watch),
    FocusDraft,
    CloseDraft,
    Url(String),
    Ask(Ask),
}

#[derive(Default)]
pub struct ChatTabs {
    pub tabs: Vec<ChatState>,
    pub picked: usize,
    gone: Vec<String>,
}

impl ChatTabs {
    pub fn current(&self) -> Option<&ChatState> {
        self.tabs.get(self.picked)
    }

    pub fn current_mut(&mut self) -> Option<&mut ChatState> {
        self.tabs.get_mut(self.picked)
    }

    #[cfg(feature = "dev")]
    pub fn dev_chat_at(&self) -> Option<usize> {
        self.tabs
            .iter()
            .position(|tab| tab.using.as_ref().is_some_and(ChatUse::is_dev_chat))
    }

    pub fn by_id_mut(&mut self, id: &str) -> Option<&mut ChatState> {
        self.tabs
            .iter_mut()
            .find(|tab| tab.id.as_deref() == Some(id))
    }

    pub fn is_opening(&self) -> bool {
        self.tabs.iter().any(ChatState::is_opening)
    }

    pub fn open(&mut self, prw: &dyn Prw, using: ChatUse) {
        let same = (!using.is_clean())
            .then(|| {
                self.tabs
                    .iter()
                    .position(|tab| tab.using.as_ref() == Some(&using))
            })
            .flatten();
        if let Some(at) = same {
            self.pick(at);
        } else {
            self.tabs.push(ChatState::opening(prw, using));
            self.picked = self.tabs.len() - 1;
        }
    }

    pub fn pick(&mut self, at: usize) {
        if at < self.tabs.len() {
            self.picked = at;
        }
    }

    pub fn hide(&mut self, at: usize) {
        if at >= self.tabs.len() {
            return;
        }
        let tab = self.tabs.remove(at);
        self.gone.extend(tab.let_go());
        if self.picked > at || self.picked >= self.tabs.len() {
            self.picked = self.picked.saturating_sub(1);
        }
    }

    pub fn forget(&mut self, ctx: &Context) {
        let held = self.tabs.iter_mut().flat_map(ChatState::gone);
        for uri in std::mem::take(&mut self.gone).into_iter().chain(held) {
            ctx.forget_image(&uri);
        }
    }

    pub fn title(&self) -> String {
        self.current()
            .map_or_else(|| "Chat".to_string(), ChatState::title)
    }

    pub fn marks(&self) -> Vec<(String, TabMark)> {
        self.tabs
            .iter()
            .map(|tab| (Self::tab_name(&tab.title()), tab.mark()))
            .collect()
    }

    fn tab_name(title: &str) -> String {
        title
            .strip_prefix("Chat \u{b7} ")
            .unwrap_or(title)
            .to_string()
    }

    fn look(&self, at: usize, shown: bool) -> ChatLook {
        ChatLook::of(at == self.picked, shown)
    }

    pub fn poll(
        &mut self,
        prw: &dyn Prw,
        now: f64,
        shown: bool,
        draft_shown: bool,
    ) -> Option<ChatEvent> {
        let mut event = None;
        for at in 0..self.tabs.len() {
            let look = self.look(at, shown);
            let draft = draft_shown && at == self.picked;
            event = self.tabs[at].poll(prw, now, look, draft).or(event);
        }
        event
    }

    pub fn next_wait(&self, now: f64, shown: bool, draft_shown: bool) -> Option<f64> {
        self.tabs
            .iter()
            .enumerate()
            .filter_map(|(at, tab)| {
                let draft = draft_shown && at == self.picked;
                tab.next_wait(now, self.look(at, shown), draft)
            })
            .reduce(f64::min)
    }

    pub fn go(
        &mut self,
        go: ChatGo,
        prw: &dyn Prw,
        desk: &dyn Desk,
        draft_on_screen: bool,
    ) -> Option<ChatOut> {
        match go {
            ChatGo::Open(using) => return Some(ChatOut::Open(using)),
            ChatGo::Add => return (!self.is_opening()).then(|| ChatOut::Open(ChatUse::clean())),
            #[cfg(feature = "dev")]
            ChatGo::DevChat => return Some(ChatOut::DevChat),
            ChatGo::Pick(at) => {
                self.pick(at);
                return None;
            }
            ChatGo::Hide(at) => {
                self.hide(at);
                return None;
            }
            ChatGo::TabSide(_) | ChatGo::TabWidth(_) => return None,
            ChatGo::Terminal(session) => return Some(ChatOut::Terminal(session)),
            ChatGo::Draft(draft_go) => {
                let chat = self.current_mut()?;
                let id = chat.id.clone()?;
                return match chat.draft.go(draft_go, prw, &id, draft_on_screen)? {
                    DraftOut::Focus => Some(ChatOut::FocusDraft),
                    DraftOut::Close => Some(ChatOut::CloseDraft),
                    DraftOut::Discard(ask) => Some(ChatOut::Ask(*ask)),
                    DraftOut::Undo(n) => {
                        chat.undo(prw, n);
                        None
                    }
                };
            }
            ChatGo::AskClear => {
                return self
                    .current()
                    .is_some_and(|chat| chat.id.is_some() && !chat.is_clearing())
                    .then(|| Ask::new(CLEAR_TITLE, CLEAR_SUB, CLEAR_YES, CardAction::ChatClear))
                    .map(ChatOut::Ask);
            }
            ChatGo::Clear
            | ChatGo::Send
            | ChatGo::Say(_)
            | ChatGo::Again
            | ChatGo::Stop
            | ChatGo::Undo(_)
            | ChatGo::Card(_, _)
            | ChatGo::Widget(_, _)
            | ChatGo::WidgetWrite(_, _, _)
            | ChatGo::CloseWidget(_)
            | ChatGo::Round(_, _)
            | ChatGo::Files
            | ChatGo::Model(_, _)
            | ChatGo::File(_) => {}
        }
        let chat = self.current_mut()?;
        chat.go(prw, desk, Some(go)).map(ChatOut::Url)
    }

    #[cfg(feature = "dev")]
    pub fn open_dev_chat(&mut self, prw: &dyn Prw) {
        if let Some(at) = self.dev_chat_at() {
            self.pick(at);
            return;
        }
        let checkout = crate::devpanes::DevPanes::tools_dir()
            .map(|tools| prw_dev::devchat::DevChat::checkout(&tools));
        self.open(prw, ChatUse::dev_chat(checkout.as_deref()));
    }

    #[cfg(feature = "dev")]
    pub fn open_dev_chat_with(&mut self, prw: &dyn Prw, discuss: &prw_dev::discuss::Discuss) {
        self.open_dev_chat(prw);
        if let Some(chat) = self.current_mut() {
            chat.input
                .attach_context(discuss.chip_name(), &discuss.prefill());
            if let Some(home) = std::env::var_os("HOME") {
                if let Some(path) = discuss.picture_path(std::path::Path::new(&home)) {
                    chat.input.queue_path(&path, true);
                }
            }
            chat.focus = true;
        }
    }
}
