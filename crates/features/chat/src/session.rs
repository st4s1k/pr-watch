//! A chat's own session: started by the New ticket chat's opening, or by your message when it finds none (the Ticket chat starts only so), ended on close, on Stop or after
//! 30 idle minutes. The Ticket chat is never the ticket's session and never touches it. The thread stays whatever the
//! session does.

use crate::Error;
use prw_core::chat::{Chat, ENDED, NEW_TICKET};
use prw_core::check::{Place, Round};
use prw_core::session::client::Client;
use prw_core::session::Kind;
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use prw_core::table::Registry;
use prw_sessions::end::End;
use prw_sessions::launch::{Launcher, Started};
use prw_sessions::options::Job;
use prw_sessions::record::{Change, Record};
use prw_sessions::Session;
use serde_json::{json, Value};

use crate::attach::{self, Offered};
use crate::{ask, clean, context, spec, time};

/// The chat's live session, if it has one.
pub fn live(conn: &Connection, chat: &Chat) -> Option<Record> {
    if chat.session.is_empty() {
        return None;
    }
    Record::get(conn, &chat.session)
        .ok()
        .flatten()
        .filter(|record| record.state != "ended")
}

fn status(conn: &mut Connection, chat: &str, text: &str, now: i64) {
    let _ = Chat::add(conn, chat, "app", "status", text, &json!({}), now);
}

/// Starts the chat's session (or takes the one it had up again) with the chat's context as its first message. True when
/// this start made the session, so its first message holds the thread; false when a live one already held the chat.
pub fn start(
    state_dir: &StateDir,
    conn: &mut Connection,
    chat: &Chat,
    extra: &str,
    now: i64,
) -> Result<bool, Error> {
    let input = context::text(state_dir, chat, extra, &Chat::messages(conn, &chat.id, 0));
    let job = Job {
        kind: Kind::Chat,
        repo: "",
        pr: "",
        ticket: &chat.id,
        folder: Some(state_dir.chat_folder(&chat.id)),
        input: &input,
        short: false,
    };
    match Launcher::of(state_dir).start(&job) {
        Ok(started) => {
            let (Started::Started(id) | Started::Has(id)) = &started;
            Chat::set(conn, &chat.id, Some(id), "started", "")?;
            Ok(matches!(started, Started::Started(_)))
        }
        Err(why) => {
            status(
                conn,
                &chat.id,
                &format!("Its session did not start: {why}"),
                now,
            );
            Err(why.into())
        }
    }
}

/// The chat's live session, started first when it has none; true when this call started it (see `start`).
pub fn ensure(
    state_dir: &StateDir,
    conn: &mut Connection,
    chat: &Chat,
    now: i64,
) -> Result<(Record, bool), Error> {
    if let Some(record) = live(conn, chat) {
        return Ok((record, false));
    }
    let made = start(state_dir, conn, chat, "", now)?;
    let started = Chat::get(conn, &chat.id).ok_or(Error::Gone)?;
    Ok((live(conn, &started).ok_or(Error::NotStarted)?, made))
}

/// A text through the chat's secret cut: the New ticket chat cuts, the Ticket chat keeps all. (The text, what was cut.)
fn cleaned(chat: &Chat, text: &str) -> (String, Vec<String>) {
    if chat.spec == NEW_TICKET {
        clean::clean(text)
    } else {
        (text.to_string(), Vec::new())
    }
}

/// Your message: kept in the thread with its files and texts (`attach/<n>` of the chat's folder) and typed into the
/// chat's session; a message that starts the session is in its first prompt instead. The replies of told sessions since your last message go along
/// with it ("Since your last message: …"); each attachment goes by its name and where it is. While a told session
/// waits for your answer (it asked back), the message goes to that session instead, and the chat's own is not started.
pub fn send(
    state_dir: &StateDir,
    conn: &mut Connection,
    chat: &Chat,
    (text, offered): (&str, &Offered),
    now: i64,
) -> Result<Vec<Value>, Error> {
    let (text, cut) = cleaned(chat, text);
    let since = ask::replies_since_you(conn, &chat.id);
    let n = Chat::add(
        conn,
        &chat.id,
        "you",
        "say",
        &text,
        &json!({"sent": true, "attachments": []}),
        now,
    )?;
    let (kept, more) = attach::keep(state_dir, &chat.id, n, offered, |text| cleaned(chat, text));
    if !kept.is_empty() {
        Chat::mark(conn, &chat.id, n, "attachments", json!(kept));
    }
    let mut first = n;
    let line = attach::said_cut(&[cut, more].concat());
    if !line.is_empty() {
        first = first.min(Chat::add(
            conn,
            &chat.id,
            "app",
            "status",
            &line,
            &json!({}),
            now,
        )?);
    }
    let told = attach::told(&text, &kept);
    // a told session waits for this answer: it goes to that session, and the chat's own gets nothing
    let waiting = ask::Ask::waiting(conn, &chat.id);
    if let Some(sent) = waiting.and_then(|one| one.answer(state_dir, conn, chat, &told, now)) {
        sent?;
        return Ok(Chat::messages(conn, &chat.id, first - 1));
    }
    let (record, in_prompt) = match ensure(state_dir, conn, chat, now) {
        Ok(found) => found,
        Err(why) => {
            Chat::mark(conn, &chat.id, n, "sent", json!(false));
            return Err(why);
        }
    };
    if in_prompt {
        return Ok(Chat::messages(conn, &chat.id, first - 1));
    }
    let typed = if since.is_empty() {
        told
    } else {
        format!("Since your last message: {since}\n{told}")
    };
    let typed = typed.split_whitespace().collect::<Vec<_>>().join(" ");
    Client::new(state_dir)
        .send(&record.host, &typed)
        .inspect_err(|why| {
            status(
                conn,
                &chat.id,
                &format!("Its session did not take your message: {why}"),
                now,
            );
        })?;
    let change = Change {
        state: Some(Session::Working),
        event: "prompt",
        ..Change::default()
    };
    let _ = Record::change(conn, &record.id, &change, now);
    Ok(Chat::messages(conn, &chat.id, first - 1))
}

pub const IDLE_WHY: &str = "idle for 30 minutes";

/// The chat's session ends and the chat with it, or, for a use that keeps its thread open, the next message starts the
/// session again. `why` is the reason said in the thread.
pub fn end(
    state_dir: &StateDir,
    conn: &mut Connection,
    chat: &Chat,
    why: &str,
    now: i64,
) -> Result<(), Error> {
    if let Some(record) = live(conn, chat) {
        End::of(state_dir).close(conn, &record)?;
    }
    let keeps = spec::of(&chat.spec).is_some_and(|spec| !spec.ends_with_session);
    Chat::set(
        conn,
        &chat.id,
        None,
        if keeps { "stopped" } else { ENDED },
        "",
    )?;
    ask::close_all(conn, &chat.id)?;
    let said = match why {
        IDLE_WHY => "Its session ended after 30 idle minutes.".to_string(),
        "closed by you" => "You closed this chat.".to_string(),
        "stopped by you" => "Its session stopped.".to_string(),
        other => format!("Its session ended: {other}."),
    };
    let again = if keeps && why != "closed by you" {
        " Your next message starts it again."
    } else {
        ""
    };
    status(conn, &chat.id, &format!("{said}{again}"), now);
    Ok(())
}

/// After each check: a chat whose session is gone, or that sat idle for 30 minutes, ends; a told session gets what
/// waited for its turn, and one that did not answer in 10 minutes is said so.
pub(crate) fn sweep(round: &mut Round) {
    let (state_dir, conn, now) = (round.state_dir, &mut *round.conn, round.now);
    for chat in Chat::all(conn) {
        if chat.state != "started" {
            continue;
        }
        let gone = live(conn, &chat).is_none();
        let outcome = if gone {
            end(state_dir, conn, &chat, "its window went", now)
        } else if time::idle_over(chat.last, now) {
            end(state_dir, conn, &chat, IDLE_WHY, now)
        } else {
            Ok(())
        };
        if let Err(why) = outcome {
            prw_core::log::action(&format!("chat {}: {why}", chat.id));
        }
    }
    ask::deliver_queued(state_dir, conn, now);
    ask::late(conn, now);
}

/// A chat the page closes: its session ends, the thread stays. Returns the reason for a chat that cannot be closed.
pub fn close(
    state_dir: &StateDir,
    conn: &mut Connection,
    chat: &Chat,
    now: i64,
) -> Result<(), Error> {
    if chat.state == ENDED {
        return Ok(());
    }
    end(state_dir, conn, chat, "closed by you", now)?;
    Ok(Chat::set(conn, &chat.id, None, ENDED, "")?)
}

/// Stop: the session ends, the chat stays.
pub fn stop(
    state_dir: &StateDir,
    conn: &mut Connection,
    chat: &Chat,
    now: i64,
) -> Result<(), Error> {
    if live(conn, chat).is_some() {
        let record = live(conn, chat).ok_or(Error::NoSession)?;
        End::of(state_dir).close(conn, &record)?;
        Chat::set(conn, &chat.id, None, "stopped", "")?;
        status(
            conn,
            &chat.id,
            "Its session stopped. Your next message starts it again.",
            now,
        );
    }
    Ok(())
}

/// The chats are swept after each check.
pub fn register(registry: &mut Registry) {
    registry.add_step(Place::After, sweep);
}
