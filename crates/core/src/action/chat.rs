//! The words of a chat's session, `prw chat`, `prw sessions <chat>` and `prw ticket-draft`, typed. Each is parsed
//! once, by `Action::parse`. A call in a shape its word does not take parses into its line (`Parsed`). The chat is
//! checked before most of these lines are said, so what names the chat is parsed apart from what it asks.
use super::Parsed;
use crate::wire::{usage, Args};

crate::worded! {
    /// A kind of message a chat's own session shows with `prw chat <id> <kind>`.
    ChatTool {
        Say = "say",
        Ask = "ask",
        Changed = "changed",
        Working = "working",
    }
}

/// `chat <id> <kind> ["<text>"]`: what a session shows in a chat's thread.
#[derive(Debug, PartialEq, Eq)]
pub struct ChatPost<'a> {
    pub chat: &'a str,
    /// A kind that is no tool of a chat is said after the chat and the session are checked.
    pub kind: Parsed<ChatTool>,
    pub text: Option<&'a str>,
}

const POST_USAGE: &str = "usage: prw chat <id> say|ask|changed|working \"<text>\" [--file <path>] [--old <before> --new <after> --undo <token>] [--source <label>=<link>]...";

/// The words after `chat`.
pub(super) fn post<'a>(rest: &'a [&'a str]) -> Parsed<ChatPost<'a>> {
    let (chat, kind, text) = match rest {
        [chat, kind] => (chat, kind, None),
        [chat, kind, text] => (chat, kind, Some(*text)),
        _ => return Err(usage(POST_USAGE)),
    };
    let kind = ChatTool::parse(kind).ok_or_else(|| {
        let tools: Vec<&str> = ChatTool::ALL.iter().map(|tool| tool.as_str()).collect();
        usage(format!(
            "{kind} is not a tool of this chat; its tools: {}",
            tools.join(", ")
        ))
    });
    Ok(ChatPost { chat, kind, text })
}

/// `sessions <chat> ...`: a chat talks to the sessions of its card. What it asks in a wrong shape is said after the
/// chat is checked against the session, so it is parsed apart.
#[derive(Debug, PartialEq, Eq)]
pub struct CardTalk<'a> {
    pub chat: &'a str,
    pub asks: Parsed<TalkWord<'a>>,
}

/// What a chat asks of the sessions of its card.
#[derive(Debug, PartialEq, Eq)]
pub enum TalkWord<'a> {
    List,
    /// `read <who> [--last <n>]`: the newest of a session's history.
    Read {
        who: &'a str,
        last: Option<usize>,
    },
    Tell {
        who: &'a str,
        text: &'a [&'a str],
    },
}

const TALK_USAGE: &str =
    "usage: prw sessions <chat> list | read <who> [--last <n>] | tell <who> \"<text>\"";

/// The words after `sessions <chat>`.
pub(super) fn talk<'a>(chat: &'a str, rest: &'a [&'a str], args: &Args) -> CardTalk<'a> {
    let asks = match rest {
        ["list"] => Ok(TalkWord::List),
        ["read", who] => args
            .flag("--last")
            .map(str::parse)
            .transpose()
            .map(|last| TalkWord::Read { who, last })
            .map_err(|_| usage(TALK_USAGE)),
        ["tell", who, text @ ..] if !text.is_empty() => Ok(TalkWord::Tell { who, text }),
        _ => Err(usage(TALK_USAGE)),
    };
    CardTalk { chat, asks }
}

/// `ticket-draft <chat> ...`: how a chat's session builds its draft. What it asks in a wrong shape is said after the
/// chat is checked, so it is parsed apart.
#[derive(Debug, PartialEq, Eq)]
pub struct TicketDraft<'a> {
    pub chat: &'a str,
    pub asks: Parsed<DraftWord<'a>>,
}

/// What a chat's session does to its draft. A Ticket chat may say only some of these, and it is asked before a
/// shape is refused. So `Body`, `Edit` and `Show` keep their word in a wrong shape, with its line.
#[derive(Debug, PartialEq, Eq)]
pub enum DraftWord<'a> {
    /// `set <field>=<value>...`
    Set(&'a [&'a str]),
    Like(&'a str),
    /// `body "<markdown>"`, or one file: any other count of arguments is its line.
    Body(Parsed<&'a str>),
    /// `edit <KEY>`: more words after the key are the line of `shape`.
    Edit {
        key: &'a str,
        shape: Parsed<()>,
    },
    Needs,
    /// `show`: more words after it are its line.
    Show(Parsed<()>),
}

impl TicketDraft<'_> {
    /// How `ticket-draft` is written. Its owner says it too, for an `edit` whose key is not written as one.
    pub const USAGE: &'static str = "usage: prw ticket-draft <chat> set <field>=<value>... | body \"<markdown, line breaks as \\n>\" | edit <KEY> | needs | like <KEY> | show";
}

/// The words after `ticket-draft`.
pub(super) fn draft<'a>(rest: &'a [&'a str]) -> Parsed<TicketDraft<'a>> {
    let wrong = || usage(TicketDraft::USAGE);
    let [chat, word, rest @ ..] = rest else {
        return Err(wrong());
    };
    let shape = |more: &[&str]| {
        if more.is_empty() {
            Ok(())
        } else {
            Err(wrong())
        }
    };
    let asks = match (*word, rest) {
        ("set", pairs) if !pairs.is_empty() => Ok(DraftWord::Set(pairs)),
        ("like", [key]) => Ok(DraftWord::Like(key)),
        ("body", [text]) => Ok(DraftWord::Body(Ok(text))),
        ("body", _) => Ok(DraftWord::Body(Err(usage(
            "body takes the markdown in one quoted argument, or one file",
        )))),
        ("edit", [key, more @ ..]) => Ok(DraftWord::Edit {
            key,
            shape: shape(more),
        }),
        ("needs", []) => Ok(DraftWord::Needs),
        ("show", more) => Ok(DraftWord::Show(shape(more))),
        _ => Err(wrong()),
    };
    Ok(TicketDraft { chat, asks })
}

#[cfg(test)]
#[path = "tests/chat.rs"]
mod tests;
