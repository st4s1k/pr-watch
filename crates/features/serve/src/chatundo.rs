use prw_chat::undo::Undo;
use prw_core::action::Action;
use prw_core::chat::Chat;
use prw_core::config::Settings;
use prw_core::store::Connection;
use prw_core::wire::Args;
use prw_newticket::api::NewTicketApi;
use prw_pr::engine::Ctx;

use crate::app::Shared;
use crate::cardbuttons::CardButtons;

const PRESS: &str = "press ";

pub(crate) struct ChatUndo;

impl ChatUndo {
    pub(crate) fn run(
        shared: &Shared,
        conn: &mut Connection,
        chat: &Chat,
        token: &str,
    ) -> Result<String, Undo> {
        if token.starts_with(PRESS) {
            Self::press(shared, conn, token)
        } else {
            NewTicketApi::undo(conn, chat, token).ok_or(Undo::Gone)
        }
    }

    fn press(shared: &Shared, conn: &mut Connection, token: &str) -> Result<String, Undo> {
        let raw: Vec<String> = token.split(' ').map(str::to_string).collect();
        let args = Args::parse(&raw).map_err(|_| Undo::Gone)?;
        let words = args.words();
        let Some(Action::Button(Ok(button))) = Action::parse(&words, &args) else {
            return Err(Undo::Gone);
        };
        if button.undo().is_none() {
            return Err(Undo::Gone);
        }
        let mut ctx = Ctx::new(
            conn,
            &shared.registry,
            &shared.state_dir,
            &Settings::of(&shared.state_dir),
        );
        let Some((ok, body)) = CardButtons::run(&mut ctx, &shared.state_dir, button) else {
            return Err(Undo::Gone);
        };
        let message = body["message"].as_str().unwrap_or_default().to_string();
        if ok {
            Ok(message)
        } else {
            Err(Undo::Refused(message))
        }
    }
}
