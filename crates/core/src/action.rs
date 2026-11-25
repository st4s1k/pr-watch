//! What PR Watch can be asked to do. A call of `prw` is parsed once, here: its first word is a `Word`, and the word
//! with its arguments is an `Action`. `prw` does each action in one `match`. A press of a button of the page is
//! parsed once into a `Button` (`button`), and prw-serve does each button in one `match`.
//! The words about one PR carry their PR and their own fields (`pr`), and so do the words of a ticket's session, of
//! a review session and its plan, of the judge, of the updates, of Jira, of the door, of a PR's flow, of the reads,
//! of the ticket board's reader, of the working hours and of a chat's session (`chat`). A list of ids, paths or
//! text words is a plain slice.
mod button;
mod chat;
mod flow;
mod hours;
mod jira;
mod pass;
mod pr;
mod read;
mod state;
mod steer;
mod ticket;
mod update;
mod watch;
mod word;

pub use button::{
    Button, ButtonWord, FixButton, LoopButton, ReviewButton, SettingsButton, Tell, Told,
};
pub use chat::{CardTalk, ChatPost, ChatTool, DraftWord, TalkWord, TicketDraft};
pub use flow::Flow;
pub use hours::Hours;
pub use jira::JiraWord;
pub use pass::{Pass, PassMove, PlanWord};
pub use pr::{Conflict, Fix, Merge, Parsed, ReviewQueue};
pub use read::{GrepWords, Read, Refs, REFS_USAGE};
pub use state::State;
pub use steer::Steer;
pub use ticket::Ticket;
pub use update::Update;
pub use watch::{Watch, WatchMove};
pub use word::Word;

use crate::chat::Chat;
use crate::prkey::PrKey;
use crate::wire::{usage, Args, Failure};

/// One call of `prw`, parsed.
#[derive(Debug, PartialEq, Eq)]
pub enum Action<'a> {
    Version,
    Db,
    Paths,
    Tables,
    State(Parsed<State<'a>>),
    /// `state pictures | done | job | change | item | items`: a word of a PR's flow.
    Flow(Parsed<Flow<'a>>),
    Check,
    LogsRotate,
    LogsOpen(&'a str),
    EventsFollow,
    Report {
        text: &'a str,
        number: Option<&'a str>,
    },
    Errors,
    ErrorsAck(&'a [&'a str]),
    Health,
    Daily,
    Serve,
    Quit,
    /// `status`, `run`, `shutdown`, `power-on` or `reopen`: a button of the page's header, said as a word.
    Press(LoopButton),
    Cards,
    Host(&'a str),
    Attach(&'a str),
    Send {
        id: &'a str,
        text: &'a [&'a str],
    },
    Screen(&'a str),
    Sessions,
    ChatSessions(CardTalk<'a>),
    SessionsStart(&'a str),
    SessionsRestart {
        id: &'a str,
        text: &'a [&'a str],
    },
    SessionsTell {
        pr: &'a str,
        text: &'a [&'a str],
    },
    Chat(Parsed<ChatPost<'a>>),
    TicketDraft(Parsed<TicketDraft<'a>>),
    ReadRefs(Parsed<Refs<'a>>),
    /// `read ...`: none for a shape no read takes. Its owner writes that line, for the calling session's kind.
    Read(Option<Read<'a>>),
    Event {
        id: &'a str,
        word: &'a str,
    },
    SessionStart,
    GuardWords(&'a str),
    MacWaits,
    WaitBuild,
    Checkout(Parsed<PrKey>),
    CheckoutKeep(Parsed<PrKey>),
    CheckoutThrow(Parsed<PrKey>),
    /// `fixes-staged`, or `check-staged` as the check session says it.
    FixesStaged(Parsed<PrKey>),
    Reply {
        pr: Parsed<PrKey>,
        id: &'a str,
        text: &'a [&'a str],
    },
    ReplyDrop {
        pr: Parsed<PrKey>,
        id: &'a str,
        text: &'a [&'a str],
    },
    PrEdit(Parsed<PrKey>),
    Button(Parsed<Button<'a>>),
    /// A card's switch. Its key stays text: the row is kept under the key as it was typed.
    Switch {
        key: &'a str,
        name: &'a str,
        value: &'a str,
    },
    Conflict(Parsed<Conflict<'a>>),
    Fix(Parsed<Fix<'a>>),
    ReviewQueue(Parsed<ReviewQueue<'a>>),
    Review(Parsed<Pass<'a>>),
    Merge(Parsed<Merge<'a>>),
    Jira(Parsed<JiraWord<'a>>),
    Tickets,
    Claims,
    Ticket(Parsed<Ticket<'a>>),
    NotifyTest,
    AutoReviewHours(Parsed<Hours<'a>>),
    Switches {
        repo: &'a str,
        number: &'a str,
    },
    Config(&'a str),
    Rules,
    InstallOldFiles,
    InstallSwitch,
    Install,
    Uninstall,
    /// The egui window. `app`: it is the PR Watch app (`PR Watch.app` starts it so): it starts and holds the dashboard,
    /// stops everything at Quit and sends the notifications' clicks to itself. `relaunched`: an update's swap or a crash opened
    /// the app again, in the background, its window as it was.
    Window {
        app: bool,
        relaunched: Option<crate::open::Window>,
    },
    /// One notification in the app's name, from the JSON text `core::notify` writes (`title`, `message`, `card`, ...).
    WindowNotify(&'a str),
    WindowIcon {
        path: &'a str,
        size: Option<u32>,
    },
    Watch(Parsed<Watch<'a>>),
    Update(Parsed<Update>),
    WritingCheck(&'a [&'a str]),
}

impl<'a> Action<'a> {
    /// The action `words` and the flags of `args` say. None for a first word that is not one of prw's, or for
    /// arguments no action of that word takes: the caller reports it once. A word about one PR in a wrong shape
    /// is an action all the same, and it carries the line of that shape (`Parsed`).
    pub fn parse(words: &'a [&'a str], args: &Args) -> Option<Action<'a>> {
        let (first, rest) = words.split_first()?;
        let word = Word::parse(first)?;
        Self::basic_words(word, rest, args)
    }

    /// The words that read no PR: the plain commands, the dashboard's presses and the chat words.
    fn basic_words(word: Word, rest: &'a [&'a str], args: &Args) -> Option<Action<'a>> {
        match word {
            Word::Version => bare(rest, Action::Version),
            Word::Db => bare(rest, Action::Db),
            Word::Paths => bare(rest, Action::Paths),
            Word::Tables => bare(rest, Action::Tables),
            Word::State => Some(match flow::parse(rest) {
                Some(said) => Action::Flow(said),
                None => Action::State(state::parse(rest)),
            }),
            Word::Check => bare(rest, Action::Check),
            Word::Logs => match rest {
                ["rotate"] => Some(Action::LogsRotate),
                ["open", name] => Some(Action::LogsOpen(name)),
                _ => None,
            },
            Word::Events if args.has("--follow") => bare(rest, Action::EventsFollow),
            Word::Events => None,
            Word::Report => match rest {
                [text] => Some(Action::Report { text, number: None }),
                [text, number] => Some(Action::Report {
                    text,
                    number: Some(number),
                }),
                _ => None,
            },
            Word::Errors => bare(rest, Action::Errors),
            Word::ErrorsAck => Some(Action::ErrorsAck(rest)),
            Word::Health => bare(rest, Action::Health),
            Word::Daily => bare(rest, Action::Daily),
            Word::Serve => bare(rest, Action::Serve),
            Word::Quit => bare(rest, Action::Quit),
            Word::Status => bare(rest, Action::Press(LoopButton::Status)),
            Word::Run => bare(rest, Action::Press(LoopButton::Run)),
            Word::Shutdown => bare(rest, Action::Press(LoopButton::Shutdown)),
            Word::PowerOn => bare(rest, Action::Press(LoopButton::PowerOn)),
            Word::Reopen => bare(rest, Action::Press(LoopButton::Reopen)),
            Word::Cards => bare(rest, Action::Cards),
            // `main` answers it before the flags are read: a library file's own flags are not prw's
            Word::Libfile => None,
            Word::Host => one(rest).map(Action::Host),
            Word::Attach => one(rest).map(Action::Attach),
            Word::Send => match rest {
                [id, text @ ..] if !text.is_empty() => Some(Action::Send { id, text }),
                _ => None,
            },
            Word::Screen => one(rest).map(Action::Screen),
            Word::Sessions => sessions(rest, args),
            Word::Chat => Some(Action::Chat(chat::post(rest))),
            Word::TicketDraft => Some(Action::TicketDraft(chat::draft(rest))),
            Word::Read => Some(match rest {
                ["refs", rest @ ..] => Action::ReadRefs(read::refs(rest)),
                ["session", rest @ ..] => Action::Read(read::session(rest, args)),
                _ => Action::Read(read::parse(rest)),
            }),
            other => Self::session_words(other, rest, args),
        }
    }

    fn session_words(word: Word, rest: &'a [&'a str], args: &Args) -> Option<Action<'a>> {
        match word {
            Word::Event => match rest {
                [id, word] => Some(Action::Event { id, word }),
                _ => None,
            },
            Word::SessionStart => bare(rest, Action::SessionStart),
            Word::Guard => match rest {
                ["words", kind] => Some(Action::GuardWords(kind)),
                _ => None,
            },
            Word::MacWaits => bare(rest, Action::MacWaits),
            Word::WaitBuild => bare(rest, Action::WaitBuild),
            Word::Checkout => two(rest).map(|(repo, pr)| Action::Checkout(PrKey::said(repo, pr))),
            Word::CheckoutKeep => {
                two(rest).map(|(repo, pr)| Action::CheckoutKeep(PrKey::said(repo, pr)))
            }
            Word::CheckoutThrow => {
                two(rest).map(|(repo, pr)| Action::CheckoutThrow(PrKey::said(repo, pr)))
            }
            Word::FixesStaged | Word::CheckStaged => {
                two(rest).map(|(repo, pr)| Action::FixesStaged(PrKey::said(repo, pr)))
            }
            Word::Reply => reply(rest, args),
            Word::PrEdit => one(rest).map(|key| Action::PrEdit(key.parse().map_err(Failure::from))),
            Word::Switch => match rest {
                [key, name, value] => Some(Action::Switch { key, name, value }),
                _ => None,
            },
            Word::Press => Some(Action::Button(Button::said(rest, args))),
            other => Self::fix_words(other, rest, args),
        }
    }

    /// The words of the conflict, fix, review and merge sessions.
    fn fix_words(word: Word, rest: &'a [&'a str], args: &Args) -> Option<Action<'a>> {
        match word {
            Word::ConflictsSolved => {
                conflict(word, rest, |pr, rest| bare(rest, pr.map(Conflict::Solved)))
            }
            Word::ConflictsCall => conflict(word, rest, |pr, rest| {
                one(rest).map(|why| pr.map(|pr| Conflict::Call { pr, why }))
            }),
            Word::Open => fix(word, rest, |pr, rest| bare(rest, Fix::Open(pr))),
            Word::Ack => fix(word, rest, |pr, ids| Some(Fix::Ack { pr, ids })),
            Word::Settled => fix(word, rest, |pr, rest| match rest {
                [ids, outcome] => Some(Fix::Settled {
                    pr,
                    ids,
                    outcome,
                    why: "",
                }),
                [ids, outcome, why] => Some(Fix::Settled {
                    pr,
                    ids,
                    outcome,
                    why,
                }),
                _ => None,
            }),
            Word::YourCall => fix(word, rest, |pr, rest| {
                two(rest).map(|(id, why)| Fix::YourCall { pr, id, why })
            }),
            Word::Change => fix(word, rest, |pr, rest| {
                one(rest).map(|what| Fix::Change { pr, what })
            }),
            Word::Claim => fix(word, rest, |pr, rest| bare(rest, Fix::Claim(pr))),
            Word::Unclaim => fix(word, rest, |pr, rest| bare(rest, Fix::Unclaim(pr))),
            Word::Now => Some(Action::Fix(Ok(Fix::Now(pr::doing(rest, args))))),
            Word::NetFailed => fix(word, rest, |pr, rest| {
                two(rest).map(|(step, error)| Fix::NetFailed { pr, step, error })
            }),
            Word::PostReplies => fix(word, rest, |pr, rest| bare(rest, Fix::PostReplies(pr))),
            Word::Waiting => fix(word, rest, |pr, rest| bare(rest, Fix::Waiting(pr))),
            Word::Threads => fix(word, rest, |pr, rest| bare(rest, Fix::Threads(pr))),
            Word::Resolve => Some(Action::Fix(pr::resolve(rest))),
            Word::NotMine | Word::Comment | Word::ChangeDone => {
                Some(Action::Fix(Ok(Fix::Gone(word))))
            }
            Word::ReviewNow | Word::ReviewMine => {
                queue(word, rest, |pr, rest| bare(rest, pr.map(ReviewQueue::Now)))
            }
            Word::ReviewStop => queue(word, rest, |pr, rest| bare(rest, pr.map(ReviewQueue::Stop))),
            Word::QueueOrder => Some(Action::ReviewQueue(Ok(pr::order(rest, args)))),
            Word::Review => Some(Action::Review(pass::parse(rest))),
            Word::Wait => merge(word, rest, |pr, said| {
                Some(pr.map(|pr| Merge::Wait { pr, said }))
            }),
            Word::Unwait => merge(word, rest, |pr, rest| bare(rest, pr.map(Merge::Unwait))),
            Word::CheckCall => merge(word, rest, |pr, rest| {
                one(rest).map(|why| pr.map(|pr| Merge::CheckCall { pr, why }))
            }),
            other => Self::ticket_words(other, rest, args),
        }
    }

    /// The Jira and ticket words.
    fn ticket_words(word: Word, rest: &'a [&'a str], args: &Args) -> Option<Action<'a>> {
        match word {
            Word::Jira => Some(Action::Jira(jira::parse(rest))),
            Word::Tickets => bare(rest, Action::Tickets),
            Word::Claims => bare(rest, Action::Claims),
            Word::Step => on_ticket(rest, |key, rest| {
                one(rest).map(|step| Ticket::Step { key, step })
            }),
            Word::PrStaged => ticket(one(rest).map(Ticket::PrStaged)),
            Word::Ask => ticket(rest.first().map(|key| Ticket::Ask(key))),
            Word::Unask => ticket(ticket::unask(rest)),
            Word::Question => on_ticket(rest, |key, rest| bare(rest, Ticket::Question(key))),
            Word::Decided => ticket(ticket::decided(rest)),
            Word::Decision => ticket(two(rest).map(|(key, text)| Ticket::Decision { key, text })),
            Word::Repo => ticket(two(rest).map(|(key, name)| Ticket::Repo { key, name })),
            Word::TicketNeeded => ticket(one(rest).map(Ticket::Needed)),
            Word::TicketNeededDone => ticket(ticket::needed_done(rest)),
            Word::TicketReopen => ticket(one(rest).map(Ticket::Reopen)),
            Word::TicketStart => ticket(one(rest).map(Ticket::Start)),
            Word::ClaimTicket => ticket(one(rest).map(Ticket::Claim)),
            Word::UnclaimTicket => ticket(one(rest).map(Ticket::Unclaim)),
            Word::Yield => ticket(two(rest).map(|(key, why)| Ticket::Own { key, why })),
            other => Self::app_words(other, rest, args),
        }
    }

    /// The install, watch, update and writing words.
    fn app_words(word: Word, rest: &'a [&'a str], args: &Args) -> Option<Action<'a>> {
        match word {
            Word::NotifyTest => bare(rest, Action::NotifyTest),
            Word::AutoReviewHours => Some(Action::AutoReviewHours(hours::parse(rest))),
            Word::Switches => two(rest).map(|(repo, number)| Action::Switches { repo, number }),
            Word::Config => one(rest).map(Action::Config),
            Word::Rules => bare(rest, Action::Rules),
            Word::Install if args.has("--old-files") => bare(rest, Action::InstallOldFiles),
            Word::Install if args.has("--switch") => bare(rest, Action::InstallSwitch),
            Word::Install => bare(rest, Action::Install),
            Word::Uninstall => bare(rest, Action::Uninstall),
            Word::Window => Self::window(rest, args),
            Word::Watch => Some(Action::Watch(watch::parse(rest))),
            Word::Update => Some(Action::Update(update::parse(rest))),
            Word::Writing => match rest {
                ["check", paths @ ..] => Some(Action::WritingCheck(paths)),
                _ => None,
            },
            // each word is read by the one function above that lists it
            _other => None,
        }
    }

    /// `window [--app] [--relaunched shown|hidden]` (open the native window), `window notify <json>` or `window icon
    /// <path> [--size <N>]`.
    fn window(rest: &'a [&'a str], args: &Args) -> Option<Action<'a>> {
        match rest {
            [] if !args.has("--size") => {
                let relaunched = match args.flag("--relaunched") {
                    Some(word) => Some(crate::open::Window::from_word(word)?),
                    None if args.has("--relaunched") => return None,
                    None => None,
                };
                Some(Action::Window {
                    app: args.has("--app"),
                    relaunched,
                })
            }
            ["notify", json] => Some(Action::WindowNotify(json)),
            ["icon", path] => {
                let size = if args.has("--size") {
                    Some(args.flag("--size")?.parse::<u32>().ok()?)
                } else {
                    None
                };
                Some(Action::WindowIcon { path, size })
            }
            _ => None,
        }
    }
}

/// `parsed` for a word that takes no argument, or no more of them.
fn bare<T>(rest: &[&str], parsed: T) -> Option<T> {
    rest.is_empty().then_some(parsed)
}

/// The one argument of a word that takes one.
fn one<'a>(rest: &'a [&'a str]) -> Option<&'a str> {
    match rest {
        [only] => Some(only),
        _ => None,
    }
}

/// The two arguments of a word that takes two.
fn two<'a>(rest: &'a [&'a str]) -> Option<(&'a str, &'a str)> {
    match rest {
        [first, second] => Some((first, second)),
        _ => None,
    }
}

/// The line of a word in a shape it does not take, with `how` it is written.
fn not_how(word: Word, how: &str) -> Failure {
    usage(format!("that is not how prw {word} is written: {how}"))
}

/// `sessions`: the list, a chat's words, or PR Watch's own `start`, `restart` and `tell`.
fn sessions<'a>(rest: &'a [&'a str], args: &Args) -> Option<Action<'a>> {
    match rest {
        [] => Some(Action::Sessions),
        [id, rest @ ..] if Chat::is_id(id) => {
            Some(Action::ChatSessions(chat::talk(id, rest, args)))
        }
        ["start", kind] => Some(Action::SessionsStart(kind)),
        ["restart", id, text @ ..] => Some(Action::SessionsRestart { id, text }),
        ["tell", pr, text @ ..] if !text.is_empty() => Some(Action::SessionsTell { pr, text }),
        _ => None,
    }
}

/// `reply <repo> <pr> <id> <text>`, or with `--drop` the reply taken back.
fn reply<'a>(rest: &'a [&'a str], args: &Args) -> Option<Action<'a>> {
    match rest {
        [repo, pr, id, text @ ..] if args.has("--drop") => Some(Action::ReplyDrop {
            pr: PrKey::said(repo, pr),
            id,
            text,
        }),
        [repo, pr, id, text @ ..] if !text.is_empty() => Some(Action::Reply {
            pr: PrKey::said(repo, pr),
            id,
            text,
        }),
        _ => None,
    }
}

/// A word of the fix session about one PR: `shape` reads the words after `<repo> <pr>`.
fn fix<'a>(
    word: Word,
    rest: &'a [&'a str],
    shape: impl FnOnce(PrKey, &'a [&'a str]) -> Option<Fix<'a>>,
) -> Option<Action<'a>> {
    Some(Action::Fix(pr::fix(word, rest, shape)))
}

/// A word of the conflict session.
fn conflict<'a>(
    word: Word,
    rest: &'a [&'a str],
    shape: impl FnOnce(Parsed<PrKey>, &'a [&'a str]) -> Option<Parsed<Conflict<'a>>>,
) -> Option<Action<'a>> {
    Some(Action::Conflict(pr::on_pr(
        word,
        pr::CONFLICT_WORDS,
        rest,
        shape,
    )))
}

/// A word of what a PR needs to merge.
fn merge<'a>(
    word: Word,
    rest: &'a [&'a str],
    shape: impl FnOnce(Parsed<PrKey>, &'a [&'a str]) -> Option<Parsed<Merge<'a>>>,
) -> Option<Action<'a>> {
    Some(Action::Merge(pr::on_pr(word, pr::FIX_WORDS, rest, shape)))
}

/// A word of the review queue about one PR.
fn queue<'a>(
    word: Word,
    rest: &'a [&'a str],
    shape: impl FnOnce(Parsed<PrKey>, &'a [&'a str]) -> Option<Parsed<ReviewQueue<'a>>>,
) -> Option<Action<'a>> {
    Some(Action::ReviewQueue(pr::on_pr(
        word,
        pr::QUEUE_WORDS,
        rest,
        shape,
    )))
}

/// A word of a ticket's own session: what `shape` read, or the family's usage line.
fn ticket<'a>(shape: Option<Ticket<'a>>) -> Option<Action<'a>> {
    Some(Action::Ticket(ticket::said(shape)))
}

/// A word of a ticket's own session whose ticket is checked before its shape: `shape` reads the words after `<KEY>`.
fn on_ticket<'a>(
    rest: &'a [&'a str],
    shape: impl FnOnce(&'a str, &'a [&'a str]) -> Option<Ticket<'a>>,
) -> Option<Action<'a>> {
    ticket(ticket::on_ticket(rest, shape))
}

#[cfg(test)]
#[path = "tests/action.rs"]
mod tests;
