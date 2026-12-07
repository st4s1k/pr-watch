use prw_action::action::{Button, Parsed};
use prw_action::wire::{self, Args};
use prw_core::log::{self, Logs};
use prw_fix::press::Press;
use prw_rebase::now::Pressed;
use prw_serve::cardbuttons::CardButtons;
use prw_settings::switches::Switch;
use prw_store::caller::Caller;
use prw_store::chat::Chat;
use prw_store::store::Connection;
use prw_types::clock;
use prw_types::failure::{refused, usage, Failure, Reply};
use serde_json::{json, Value};
use std::fmt::Write as _;

use crate::app::App;

struct Change {
    text: String,
    fields: Value,
}

impl Change {
    fn of(conn: &Connection, button: &Button) -> Option<Self> {
        let (id, pr, on) = button.switch()?;
        if !Press::flips(conn, button) {
            return None;
        }
        let name = Switch::find(id)?.name;
        Some(Self {
            text: format!("{name} for {pr}"),
            fields: json!({"old": Button::on_word(!on), "new": Button::on_word(on), "undo": button.undo()}),
        })
    }

    fn show(self, conn: &mut Connection, chat: &str) -> Result<(), Failure> {
        let Self { text, fields } = self;
        Chat::add(conn, chat, "app", "switched", &text, &fields, clock::now()).map_err(usage)?;
        Ok(())
    }
}

pub struct ButtonWords<'a> {
    pub(crate) app: &'a App,
    pub(crate) args: &'a Args,
}

impl ButtonWords<'_> {
    pub fn run(&self, said: Parsed<Button>) -> Reply {
        let button = said?;
        let mut conn = self.app.open()?;
        let change = Change::of(&conn, &button);
        let switch = button.switch().is_some();
        let mut ctx = self.app.ctx(&mut conn);
        let Some((ok, body)) =
            CardButtons::run(&mut ctx, self.app.state_dir(), self.app.adapters(), button)
        else {
            return Err(usage("that button is not a press of a card"));
        };
        if ok {
            let caller = Caller::of(&conn);
            match (&caller, change) {
                (Caller::Chat(chat), Some(change)) => change.show(&mut conn, &chat.id)?,
                _ if !switch => Logs::new(self.app.state_dir())
                    .line(log::ACTIONS, &caller.pressed(&self.args.words())),
                _ => {}
            }
        }
        let message = body["message"].as_str().unwrap_or_default().to_string();
        match (ok, self.args.json()) {
            (false, _) => Err(refused(message)),
            (true, true) => Ok(wire::json(body)),
            (true, false) => Ok(Pressed::would(&body).into_iter().chain([message]).fold(
                String::new(),
                |mut out, line| {
                    let _ = writeln!(out, "{line}");
                    out
                },
            )),
        }
    }
}
