//! `prw sessions <chat> list | read <who> [--last <n>] | tell <who> "<text>"`: a chat's talk with the sessions of its
//! card. Only the chat's own session runs them. Reading is free; telling goes through `ask`.

use prw_core::action::{CardTalk, TalkWord};
use prw_core::chat::{Chat, ENDED, TICKET};
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::wire::{usage, Failure};

use crate::ask::Ask;
use crate::card::Card;
use crate::members::Members;

/// `prw sessions` as one session runs it: the state folder, the session (`me`) and the time.
pub struct CardWords<'a> {
    state_dir: &'a StateDir,
    me: &'a str,
    now: i64,
}

impl<'a> CardWords<'a> {
    pub fn new(state_dir: &'a StateDir, me: &'a str, now: i64) -> Self {
        Self { state_dir, me, now }
    }

    /// The talk is what follows `sessions`. `me`: the session that runs it. `card` is made by the use. A call in a wrong
    /// shape is said after the chat is checked against the session.
    pub fn run(
        &self,
        conn: &mut Connection,
        CardTalk { chat: id, asks }: CardTalk,
        card: impl FnOnce(&Connection, &Chat) -> Card,
    ) -> Result<String, Failure> {
        let (state_dir, me, now) = (self.state_dir, self.me, self.now);
        let chat = Chat::get(conn, id)
            .filter(|chat| chat.state != ENDED)
            .ok_or_else(|| usage(format!("chat {id} is not open")))?;
        if me != chat.session {
            return Err(usage(format!("only chat {id}'s own session runs `prw sessions`; a told session may only ask or say while its ask is open")));
        }
        let members = Members::of(conn, &chat, &card(conn, &chat));
        let not_there = |who: &str| {
            let names: Vec<&str> = members.iter().map(|one| one.role.as_str()).collect();
            usage(format!(
                "no session called {who} is on this card; its sessions: {}",
                names.join(", ")
            ))
        };
        match asks? {
            TalkWord::List => Ok(members.list()),
            TalkWord::Read { who, last } => {
                let member = members.find(who).ok_or_else(|| not_there(who))?;
                Ok(member.read(last))
            }
            TalkWord::Tell { who, text } => {
                let member = members.find(who).ok_or_else(|| not_there(who))?;
                if chat.spec != TICKET {
                    return Err(usage(
                        "this chat reads the sessions of its card; it does not message them",
                    ));
                }
                match member.record.kind {
                    Kind::Review => return Err(usage(format!("{} is a private review, which holds a lock on GitHub: it is never messaged", member.record.id))),
                    Kind::Fix => return Err(usage(format!("{} hears only about its own findings and comments, from PR Watch; ask the story's session, or hand the change through PR Watch", member.record.id))),
                    Kind::Plan | Kind::Build | Kind::Conflict | Kind::Check | Kind::Chat | Kind::Watch | Kind::Mine => {}
                }
                if member.record.state == "ended" {
                    return Err(usage(format!(
                        "{} has ended: read its history with `prw sessions {id} read {who}`",
                        member.record.id
                    )));
                }
                Ask::tell(state_dir, conn, &chat, &member.record, &text.join(" "), now)
                    .map(|line| format!("{line}\n"))
                    .map_err(usage)
            }
        }
    }
}
