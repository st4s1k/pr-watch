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

    fn unread(mut why: Failure) -> Failure {
        why.line = format!("the card's tickets could not be read: {}", why.line);
        why
    }

    fn named(
        &self,
        conn: &Db,
        who: &str,
        members: impl FnOnce(&Db) -> Result<Members, Failure>,
    ) -> Result<Member, Failure> {
        let other = |member: &Member| member.record.id.as_str() != self.me;
        if let Some(member) = Member::by_id(conn, who)?.filter(other) {
            return Ok(member);
        }
        let members = members(conn)?;
        members.find(who).filter(|one| other(one)).cloned().ok_or_else(|| {
            let names: Vec<&str> = members.iter().map(|one| one.role.as_str()).collect();
            usage(format!(
                "no session called {who}: name one of this card's ({}) or a session's id from `ticket-workflow sessions --all`",
                names.join(", ")
            ))
        })
    }

    pub fn run(
        &self,
        conn: &mut Db,
        CardTalk { chat: id, asks }: CardTalk,
        card: impl FnOnce(&Db, &Chat) -> Result<Card, Failure>,
    ) -> Result<String, Failure> {
        let (me, now) = (self.me, self.now);
        let chat = Chat::get(conn, id)
            .filter(|chat| chat.state != ENDED)
            .ok_or_else(|| usage(format!("chat {id} is not open")))?;
        if me != chat.session {
            return Err(usage(format!("only chat {id}'s own session runs `ticket-workflow sessions`; a told session may only ask or say while its ask is open")));
        }
        let members = |conn: &Db| {
            let card = card(conn, &chat).map_err(Self::unread)?;
            Members::with_yours(conn, &card)
        };
        match asks? {
            TalkWord::List => Ok(members(conn)?.list()),
            TalkWord::Read { who, last } => {
                Ok(History::of(&self.named(conn, who, members)?.record).read(last))
            }
            TalkWord::Tell { who, text } => {
                let member = self.named(conn, who, members)?;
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
