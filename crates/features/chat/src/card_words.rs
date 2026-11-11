//! `prw sessions <chat> list | read <who> [--last <n>] | tell <who> "<text>"`: a chat's talk with the sessions of its
//! card. Only the chat's own session runs them. Reading is free; telling goes through `ask`.
use std::path::Path;

use prw_core::chat::{Chat, ENDED, TICKET};
use prw_core::session::Kind;
use prw_core::store::Connection;
use prw_core::wire::{usage, Failure};

use crate::ask;
use crate::card::{self, Card};

const USAGE: &str =
    "usage: prw sessions <chat> list | read <who> [--last <n>] | tell <who> \"<text>\"";

/// `rest` is what follows `sessions <chat>`. `me`: the session that runs it. `card` is made by the use.
pub fn run(
    state_dir: &Path,
    conn: &mut Connection,
    (id, rest, last): (&str, &[&str], Option<&str>),
    me: &str,
    card: impl FnOnce(&Connection, &Chat) -> Card,
    now: i64,
) -> Result<String, Failure> {
    let chat = Chat::get(conn, id)
        .filter(|chat| chat.state != ENDED)
        .ok_or_else(|| usage(format!("chat {id} is not open")))?;
    if me != chat.session {
        return Err(usage(format!("only chat {id}'s own session runs `prw sessions`; a told session may only ask or say while its ask is open")));
    }
    let members = card::members(conn, &chat, &card(conn, &chat));
    let not_there = |who: &str| {
        let names: Vec<&str> = members.iter().map(|one| one.role.as_str()).collect();
        usage(format!(
            "no session called {who} is on this card; its sessions: {}",
            names.join(", ")
        ))
    };
    match rest {
        ["list"] => Ok(card::list(&members)),
        ["read", who] => {
            let last = last
                .map(|n| n.parse().map_err(|_| usage(USAGE)))
                .transpose()?;
            let member = card::find(&members, who).ok_or_else(|| not_there(who))?;
            Ok(card::read(member, last))
        }
        ["tell", who, text @ ..] if !text.is_empty() => {
            let member = card::find(&members, who).ok_or_else(|| not_there(who))?;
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
            ask::tell(state_dir, conn, &chat, &member.record, &text.join(" "), now)
                .map(|line| format!("{line}\n"))
                .map_err(usage)
        }
        _ => Err(usage(USAGE)),
    }
}
