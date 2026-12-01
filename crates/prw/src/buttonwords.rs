use prw_core::action::{Button, Parsed};
use prw_core::wire::{self, refused, usage, Args, Reply};
use prw_rebase::now::Pressed;
use prw_serve::cardbuttons::CardButtons;
use std::fmt::Write as _;

use crate::app::App;

pub struct ButtonWords<'a> {
    pub(crate) app: &'a App,
    pub(crate) args: &'a Args,
}

impl ButtonWords<'_> {
    pub fn run(&self, said: Parsed<Button>) -> Reply {
        let button = said?;
        let mut conn = self.app.open()?;
        let mut ctx = self.app.ctx(&mut conn);
        let Some((ok, body)) = CardButtons::run(&mut ctx, self.app.state_dir(), button) else {
            return Err(usage("that button is not a press of a card"));
        };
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
