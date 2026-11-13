//! The page's chat addresses as functions of the db: each answers (status, body). The routes in prw-serve call them.

use prw_core::chat::{Chat, ENDED};
use prw_core::statedir::StateDir;
use prw_core::store::Connection;
use serde_json::{json, Value};

use crate::attach::Offered;
use crate::{session, spec};

fn answer(status: u16, message: &str) -> (u16, Value) {
    (status, json!({"ok": false, "message": message}))
}

fn not_there() -> (u16, Value) {
    answer(404, "That chat is not there.")
}

fn chat_of(conn: &Connection, request: &Value) -> Result<Chat, (u16, Value)> {
    Chat::get(conn, request["id"].as_str().unwrap_or("")).ok_or_else(not_there)
}

/// `POST /api/chat/open {"spec", "args"}`: the chat of that use, opened (the one open already when there is one). The
/// New ticket chat starts its session with it, `extra` being its first message's own words; the Ticket chat is a
/// record only, and your message starts its session.
pub fn open(
    state_dir: &StateDir,
    conn: &mut Connection,
    request: &Value,
    extra: &str,
    now: i64,
) -> (u16, Value) {
    let name = request["spec"].as_str().unwrap_or("");
    let args = &request["args"];
    if spec::of(name).is_none() || !args.is_object() {
        return answer(400, &format!("No chat is called {name:?}."));
    }
    let known = Chat::find_open(conn, name, args).is_some();
    let chat = match Chat::open_record(conn, name, args, now) {
        Ok(chat) => chat,
        Err(why) => return answer(500, &why.to_string()),
    };
    let starts = spec::of(name).is_some_and(|spec| spec.ends_with_session);
    if starts && (!known || chat.state == "stopped" && session::live(conn, &chat).is_none()) {
        let _ = session::start(state_dir, conn, &chat, extra, now);
    }
    let chat = Chat::get(conn, &chat.id).unwrap_or(chat);
    (200, json!({"ok": true, "chat": spec::public(&chat)}))
}

/// `POST /api/chat/send {"id", "text", "texts": [{"name", "text"}], "files": [{"name", "b64"}], "start"}`: your message
/// with the texts and files sent along; the session starts first when it has none.
pub fn send(
    state_dir: &StateDir,
    conn: &mut Connection,
    request: &Value,
    now: i64,
) -> (u16, Value) {
    let chat = match chat_of(conn, request) {
        Ok(chat) => chat,
        Err(missing) => return missing,
    };
    let text = request["text"].as_str().unwrap_or("");
    let offered = Offered::of(request);
    let again = request["start"] == true;
    if chat.state == ENDED || (text.trim().is_empty() && offered.is_empty() && !again) {
        return answer(400, "There is nothing to send, or the chat has ended.");
    }
    // start: its session starts again, and what could not go before
    if text.trim().is_empty() && offered.is_empty() {
        return match session::ensure(state_dir, conn, &chat, now) {
            Ok(_) => (
                200,
                json!({"ok": true, "messages": [], "chat": spec::public(&Chat::get(conn, &chat.id).unwrap_or(chat))}),
            ),
            Err(why) => answer(409, &why.to_string()),
        };
    }
    match session::send(state_dir, conn, &chat, (text, &offered), now) {
        Ok(added) => {
            let chat = Chat::get(conn, &chat.id).unwrap_or(chat);
            (
                200,
                json!({"ok": true, "messages": added, "chat": spec::public(&chat)}),
            )
        }
        Err(why) => answer(409, &why.to_string()),
    }
}

/// `POST /api/chat/stop {"id"}`: its session ends, the chat stays.
pub fn stop(
    state_dir: &StateDir,
    conn: &mut Connection,
    request: &Value,
    now: i64,
) -> (u16, Value) {
    let chat = match chat_of(conn, request) {
        Ok(chat) => chat,
        Err(missing) => return missing,
    };
    match session::stop(state_dir, conn, &chat, now) {
        Ok(()) => (
            200,
            json!({"ok": true, "chat": spec::public(&Chat::get(conn, &chat.id).unwrap_or(chat))}),
        ),
        Err(why) => answer(409, &why.to_string()),
    }
}

/// `POST /api/chat/close {"id"}`: the chat ends, the thread kept.
pub fn close(
    state_dir: &StateDir,
    conn: &mut Connection,
    request: &Value,
    now: i64,
) -> (u16, Value) {
    let chat = match chat_of(conn, request) {
        Ok(chat) => chat,
        Err(missing) => return missing,
    };
    match session::close(state_dir, conn, &chat, now) {
        Ok(()) => (
            200,
            json!({"ok": true, "chat": spec::public(&Chat::get(conn, &chat.id).unwrap_or(chat))}),
        ),
        Err(why) => answer(409, &why.to_string()),
    }
}

/// `POST /api/chat/undo {"id", "n"}`: Undo on message n, by what the use does (`undoer(chat, token)`: what it undid).
pub fn undo(
    conn: &mut Connection,
    request: &Value,
    undoer: impl FnOnce(&mut Connection, &Chat, &str) -> Option<String>,
    now: i64,
) -> (u16, Value) {
    let chat = match chat_of(conn, request) {
        Ok(chat) => chat,
        Err(missing) => return missing,
    };
    let Some(n) = request["n"].as_i64() else {
        return answer(400, "send {\"id\", \"n\"}");
    };
    let Some(token) = Chat::claim_undo(conn, &chat.id, n) else {
        return answer(409, "That change cannot be undone, or was undone already.");
    };
    match undoer(conn, &chat, &token) {
        Some(said) => {
            let _ = Chat::add(
                conn,
                &chat.id,
                "app",
                "status",
                &format!("Undone: {said}"),
                &json!({}),
                now,
            );
            (200, json!({"ok": true, "message": said}))
        }
        None => answer(409, "That change cannot be undone any more."),
    }
}

/// `POST /api/chat/seen {"id", "n"}`: you have read up to message n; it only rises.
pub fn seen(conn: &mut Connection, request: &Value) -> (u16, Value) {
    let chat = match chat_of(conn, request) {
        Ok(chat) => chat,
        Err(missing) => return missing,
    };
    match request["n"].as_i64().filter(|n| *n >= 0) {
        Some(n) => match Chat::see(conn, &chat.id, n) {
            Ok(seen) => (200, json!({"ok": true, "seen": seen})),
            Err(why) => answer(500, &why.to_string()),
        },
        None => answer(400, "send {\"id\", \"n\"}"),
    }
}
