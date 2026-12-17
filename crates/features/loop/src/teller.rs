use prw_core::config::Settings;
use prw_core::log;
use prw_core::notifier::Notifier;
use prw_core::notify::Notice;

use crate::events::Event;

pub(crate) struct Teller<'a> {
    settings: Settings,
    working: bool,
    notifier: &'a dyn Notifier,
}

impl<'a> Teller<'a> {
    pub fn new(settings: Settings, now: i64, notifier: &'a dyn Notifier) -> Self {
        let working = settings.working_at(now);
        Teller {
            settings,
            working,
            notifier,
        }
    }

    pub fn events(&self, events: &[Event]) {
        for event in events {
            log::event(&event.text);
            if self.working && self.wanted(event.kind) {
                let notice = Notice {
                    message: event.text.clone(),
                    card: event.key.replacen('#', "/", 1),
                    ..Default::default()
                };
                self.notifier.send("PR Watch", &notice);
            }
        }
    }

    pub fn can_tell(&self) -> bool {
        self.settings.notifications_on() && self.working
    }

    pub fn main(&self, notices: &[Notice]) {
        if !self.can_tell() {
            return;
        }
        for notice in notices {
            self.notifier.send("PR Watch", notice);
        }
    }

    fn wanted(&self, kind: &str) -> bool {
        self.settings.notifications_on()
            && self.settings.setting("notifications")[kind]
                .as_bool()
                .unwrap_or(true)
    }
}

#[cfg(test)]
#[path = "tests/teller.rs"]
mod tests;
