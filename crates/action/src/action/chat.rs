use super::Parsed;
use crate::wire::Args;
use prw_types::binary::Binary;
use prw_types::failure::usage;

prw_types::worded! {
    ChatTool {
        Say = "say",
        Ask = "ask",
        Changed = "changed",
        Working = "working",
        Widget = "widget",
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct ChatPost<'a> {
    pub chat: &'a str,
    pub kind: Parsed<ChatTool>,
    pub text: Option<&'a str>,
}

const POST_USAGE: &str = "usage: {bin} chat <id> say|ask|changed|working \"<text>\" [--after-push <repo#n>] [--file <path>] [--old <before> --new <after> --undo <token>] [--source <label>=<link>]... | {bin} chat <id> widget '<one A2UI message>' | widget --file <JSON lines> | widget --catalog";

pub(super) fn post<'a>(rest: &'a [&'a str]) -> Parsed<ChatPost<'a>> {
    let (chat, kind, text) = match rest {
        [chat, kind] => (chat, kind, None),
        [chat, kind, text] => (chat, kind, Some(*text)),
        _ => return Err(usage(Binary::said(POST_USAGE))),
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

#[derive(Debug, PartialEq, Eq)]
pub struct CardTalk<'a> {
    pub chat: &'a str,
    pub asks: Parsed<TalkWord<'a>>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum TalkWord<'a> {
    List,
    Read { who: &'a str, last: Option<usize> },
    Tell { who: &'a str, text: &'a [&'a str] },
}

const TALK_USAGE: &str =
    "usage: {bin} sessions <chat> list | read <who> [--last <n>] | tell <who> \"<text>\"";

pub(super) fn talk<'a>(chat: &'a str, rest: &'a [&'a str], args: &Args) -> CardTalk<'a> {
    let asks = match rest {
        ["list"] => Ok(TalkWord::List),
        ["read", who] => args
            .flag("--last")
            .map(str::parse)
            .transpose()
            .map(|last| TalkWord::Read { who, last })
            .map_err(|_| usage(Binary::said(TALK_USAGE))),
        ["tell", who, text @ ..] if !text.is_empty() => Ok(TalkWord::Tell { who, text }),
        _ => Err(usage(Binary::said(TALK_USAGE))),
    };
    CardTalk { chat, asks }
}

#[derive(Debug, PartialEq, Eq)]
pub struct TicketDraft<'a> {
    pub chat: &'a str,
    pub asks: Parsed<DraftWord<'a>>,
}

#[derive(Debug, PartialEq, Eq)]
pub enum DraftWord<'a> {
    Set(&'a [&'a str]),
    Like(&'a str),
    Body(Parsed<&'a str>),
    Edit { key: &'a str, shape: Parsed<()> },
    Needs,
    Show(Parsed<()>),
    Create { anyway: bool },
    Update,
    Discard,
}

impl TicketDraft<'_> {
    pub const USAGE: &'static str = "usage: {bin} ticket-draft <chat> set <field>=<value>... | body \"<markdown, line breaks as \\n>\" | body @<file> | edit <KEY> | needs | like <KEY> | show | create [anyway] | update | discard";
}

pub(super) fn draft<'a>(rest: &'a [&'a str]) -> Parsed<TicketDraft<'a>> {
    let wrong = || usage(Binary::said(TicketDraft::USAGE));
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
        ("create", []) => Ok(DraftWord::Create { anyway: false }),
        ("create", ["anyway"]) => Ok(DraftWord::Create { anyway: true }),
        ("update", []) => Ok(DraftWord::Update),
        ("discard", []) => Ok(DraftWord::Discard),
        _ => Err(wrong()),
    };
    Ok(TicketDraft { chat, asks })
}

#[cfg(test)]
#[path = "tests/chat.rs"]
mod tests;
