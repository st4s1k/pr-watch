use std::borrow::Cow;

use prw_action::action::{CardTalk, TalkWord};
use prw_core::session::Kind;
use prw_core::sessions::Sessions;
use prw_sessions::history::History;
use prw_sessions::sender::Sender;
use prw_store::chat::{Chat, ENDED};
use prw_store::store::Db;
use prw_types::failure::{usage, Failure};
use prw_types::statedir::StateDir;

use crate::ask::Ask;
use crate::card::Card;
use crate::members::{Member, Members};

pub struct CardWords<'a> {
    door: Sender<'a>,
    me: &'a str,
    now: i64,
}

impl<'a> CardWords<'a> {
    pub fn new(state_dir: &'a StateDir, sessions: &'a dyn Sessions, me: &'a str, now: i64) -> Self {
        Self {
            door: Sender::new(state_dir, sessions),
            me,
            now,
        }
    }

    pub fn run(
        &self,
        conn: &mut Db,
        CardTalk { chat: id, asks }: CardTalk,
        card: impl FnOnce(&Db, &Chat) -> Card,
    ) -> Result<String, Failure> {
        let (me, now) = (self.me, self.now);
        let chat = Chat::get(conn, id)
            .filter(|chat| chat.state != ENDED)
            .ok_or_else(|| usage(format!("chat {id} is not open")))?;
        if me != chat.session {
            return Err(usage(format!("only chat {id}'s own session runs `ticket-workflow sessions`; a told session may only ask or say while its ask is open")));
        }
        let members = Members::with_yours(conn, &card(conn, &chat));
        let not_there = |who: &str| {
            let names: Vec<&str> = members.iter().map(|one| one.role.as_str()).collect();
            usage(format!(
                "no session called {who}: name one of this card's ({}) or a session's id from `ticket-workflow sessions --all`",
                names.join(", ")
            ))
        };
        let named = |who: &str| {
            let member = match members.find(who) {
                Some(member) => Some(Cow::Borrowed(member)),
                None => Member::by_id(conn, who).map(Cow::Owned),
            };
            member
                .filter(|member| member.record.id.as_str() != me)
                .ok_or_else(|| not_there(who))
        };
        match asks? {
            TalkWord::List => Ok(members.list()),
            TalkWord::Read { who, last } => Ok(History::of(&named(who)?.record).read(last)),
            TalkWord::Tell { who, text } => {
                let member = named(who)?;
                match member.record.kind {
                    Kind::Review => return Err(usage(format!("{} is a private review, which holds a lock on GitHub: it is never messaged", member.record.id))),
                    Kind::Fix => return Err(usage(format!("{} hears only about its own findings and comments, from PR Watch; ask the story's session, or hand the change through PR Watch", member.record.id))),
                    Kind::Plan | Kind::Build | Kind::Local | Kind::Conflict | Kind::Check | Kind::Chat | Kind::Watch | Kind::Mine => {}
                }
                if member.record.state == "ended" {
                    return Err(usage(format!(
                        "{} has ended: read its history with `ticket-workflow sessions {id} read {who}`",
                        member.record.id
                    )));
                }
                Ask::tell(
                    &self.door,
                    conn,
                    &chat,
                    &member.record,
                    &text.join(" "),
                    now,
                )
                .map(|line| format!("{line}\n"))
                .map_err(usage)
            }
        }
    }
}

#[cfg(test)]
#[path = "tests/card_words.rs"]
mod tests;
