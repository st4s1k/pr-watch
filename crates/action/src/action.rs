mod button;
mod chat;
mod flow;
mod gitcredential;
mod hours;
mod jira;
mod pass;
mod pr;
mod read;
mod state;
mod steer;
mod ticket;
mod ticketbutton;
mod update;
mod watch;
mod word;

pub use button::{
    Button, ButtonWord, FixButton, LoopButton, ReviewButton, SettingsButton, Tell, Told,
};
pub use chat::{CardTalk, ChatPost, ChatTool, DraftWord, TalkWord, TicketDraft};
pub use flow::Flow;
pub use gitcredential::GitCredential;
pub use hours::Hours;
pub use jira::JiraWord;
pub use pass::{Pass, PassMove, PlanWord};
pub use pr::{Conflict, Fix, Merge, Parsed, ReviewQueue};
pub use read::{GrepWords, Read, Refs, REFS_USAGE};
pub use state::State;
pub use steer::Steer;
pub use ticket::Ticket;
pub use ticketbutton::{TicketButton, TicketWord};
pub use update::Update;
pub use watch::{Watch, WatchMove};
pub use word::Word;

use crate::wire::Args;
use prw_types::binary::Binary;
use prw_types::chatid::ChatId;
use prw_types::failure::{usage, Failure};
use prw_types::prkey::PrKey;

#[derive(Debug, PartialEq, Eq)]
pub enum Action<'a> {
    Version,
    Db,
    Paths,
    Tables,
    State(Parsed<State<'a>>),
    Flow(Parsed<Flow<'a>>),
    Check,
    LogsRotate,
    LogsSpans,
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
    PrComment {
        pr: Parsed<PrKey>,
        id: Option<&'a str>,
    },
    PrCreate(&'a str),
    PrBase {
        pr: Parsed<PrKey>,
        base: &'a str,
    },
    CommentEdit {
        repo: &'a str,
        id: &'a str,
    },
    CommentDelete {
        repo: &'a str,
        id: &'a str,
    },
    Button(Parsed<Button<'a>>),
    TicketButton(Parsed<TicketButton<'a>>),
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
    Window {
        app: bool,
        relaunched: Option<prw_types::window::Window>,
    },
    WindowNotify(&'a str),
    WindowIcon {
        path: &'a str,
        size: Option<u32>,
    },
    Watch(Parsed<Watch<'a>>),
    Update(Parsed<Update>),
    WritingCheck(&'a [&'a str]),
    GitCredential(GitCredential),
}

impl<'a> Action<'a> {
    pub fn parse(words: &'a [&'a str], args: &Args) -> Option<Action<'a>> {
        let (first, rest) = words.split_first()?;
        let word = Word::parse(first)?;
        Self::basic_words(word, rest, args)
    }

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
                ["spans"] => Some(Action::LogsSpans),
                ["open", name] => Some(Action::LogsOpen(name)),
                _ => None,
            },
            Word::Events if args.has("--follow") => bare(rest, Action::EventsFollow),
            Word::Events | Word::Libfile => None,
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
                _ => Action::Read(read::parse(rest, args)),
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
            Word::PrComment => match rest {
                [key] => Some(Action::PrComment {
                    pr: key.parse().map_err(Failure::from),
                    id: None,
                }),
                [key, id] => Some(Action::PrComment {
                    pr: key.parse().map_err(Failure::from),
                    id: Some(id),
                }),
                _ => None,
            },
            Word::PrCreate => one(rest).map(Action::PrCreate),
            Word::PrBase => two(rest).map(|(key, base)| Action::PrBase {
                pr: key.parse().map_err(Failure::from),
                base,
            }),
            Word::CommentEdit => two(rest).map(|(repo, id)| Action::CommentEdit { repo, id }),
            Word::CommentDelete => two(rest).map(|(repo, id)| Action::CommentDelete { repo, id }),
            Word::Switch => match rest {
                [key, name, value] => Some(Action::Switch { key, name, value }),
                _ => None,
            },
            Word::Press => Some(press(rest, args)),
            other => Self::fix_words(other, rest, args),
        }
    }

    fn fix_words(word: Word, rest: &'a [&'a str], args: &Args) -> Option<Action<'a>> {
        match word {
            Word::ConflictsSolved => Some(conflict(word, rest, |pr, rest| {
                bare(rest, pr.map(Conflict::Solved))
            })),
            Word::ConflictsCall => Some(conflict(word, rest, |pr, rest| {
                one(rest).map(|why| pr.map(|pr| Conflict::Call { pr, why }))
            })),
            Word::Open => Some(fix(word, rest, |pr, rest| bare(rest, Fix::Open(pr)))),
            Word::Ack => Some(fix(word, rest, |pr, ids| Some(Fix::Ack { pr, ids }))),
            Word::Settled => Some(fix(word, rest, |pr, rest| match rest {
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
            })),
            Word::YourCall => Some(fix(word, rest, |pr, rest| {
                two(rest).map(|(id, why)| Fix::YourCall { pr, id, why })
            })),
            Word::Change => Some(fix(word, rest, |pr, rest| {
                one(rest).map(|what| Fix::Change { pr, what })
            })),
            Word::Claim => Some(fix(word, rest, |pr, rest| bare(rest, Fix::Claim(pr)))),
            Word::Unclaim => Some(fix(word, rest, |pr, rest| bare(rest, Fix::Unclaim(pr)))),
            Word::Now => Some(Action::Fix(Ok(Fix::Now(pr::doing(rest, args))))),
            Word::NetFailed => Some(fix(word, rest, |pr, rest| {
                two(rest).map(|(step, error)| Fix::NetFailed { pr, step, error })
            })),
            Word::PostReplies => Some(fix(word, rest, |pr, rest| bare(rest, Fix::PostReplies(pr)))),
            Word::Waiting => Some(fix(word, rest, |pr, rest| bare(rest, Fix::Waiting(pr)))),
            Word::Threads => Some(fix(word, rest, |pr, rest| bare(rest, Fix::Threads(pr)))),
            Word::Resolve => Some(Action::Fix(pr::resolve(rest))),
            Word::NotMine | Word::Comment | Word::ChangeDone => {
                Some(Action::Fix(Ok(Fix::Gone(word))))
            }
            Word::ReviewNow | Word::ReviewMine => Some(queue(word, rest, |pr, rest| {
                let auto = args.has("--auto");
                bare(rest, pr.map(|pr| ReviewQueue::Now { pr, auto }))
            })),
            Word::ReviewStop => Some(queue(word, rest, |pr, rest| {
                bare(rest, pr.map(ReviewQueue::Stop))
            })),
            Word::QueueOrder => Some(Action::ReviewQueue(Ok(pr::order(rest, args)))),
            Word::Review => Some(Action::Review(pass::parse(rest))),
            Word::Wait => Some(merge(word, rest, |pr, said| {
                Some(pr.map(|pr| Merge::Wait { pr, said }))
            })),
            Word::Unwait => Some(merge(word, rest, |pr, rest| {
                bare(rest, pr.map(Merge::Unwait))
            })),
            Word::CheckCall => Some(merge(word, rest, |pr, rest| {
                one(rest).map(|why| pr.map(|pr| Merge::CheckCall { pr, why }))
            })),
            Word::MergeAfter => Some(merge(word, rest, |pr, rest| {
                one(rest).map(|key| pr.map(|pr| Merge::After { pr, key }))
            })),
            other => Self::ticket_words(other, rest, args),
        }
    }

    fn ticket_words(word: Word, rest: &'a [&'a str], args: &Args) -> Option<Action<'a>> {
        match word {
            Word::Jira => Some(Action::Jira(jira::parse(rest))),
            Word::Tickets => bare(rest, Action::Tickets),
            Word::Claims => bare(rest, Action::Claims),
            Word::Step => Some(on_ticket(rest, |key, rest| {
                one(rest).map(|step| Ticket::Step { key, step })
            })),
            Word::PrStaged => Some(ticket(one(rest).map(Ticket::PrStaged))),
            Word::Ask => Some(ticket(rest.first().map(|key| Ticket::Ask(key)))),
            Word::Unask => Some(ticket(ticket::unask(rest))),
            Word::Question => Some(on_ticket(rest, |key, rest| {
                bare(rest, Ticket::Question(key))
            })),
            Word::Decided => Some(ticket(ticket::decided(rest))),
            Word::Decision => Some(ticket(
                two(rest).map(|(key, text)| Ticket::Decision { key, text }),
            )),
            Word::Repo => Some(ticket(
                two(rest).map(|(key, name)| Ticket::Repo { key, name }),
            )),
            Word::TicketNeeded => Some(ticket(one(rest).map(Ticket::Needed))),
            Word::TicketNeededDone => Some(ticket(ticket::needed_done(rest))),
            Word::TicketReopen => Some(ticket(one(rest).map(Ticket::Reopen))),
            Word::TicketStart => Some(ticket(one(rest).map(Ticket::Start))),
            Word::ClaimTicket => Some(ticket(one(rest).map(Ticket::Claim))),
            Word::UnclaimTicket => Some(ticket(one(rest).map(Ticket::Unclaim))),
            Word::Yield => Some(ticket(two(rest).map(|(key, why)| Ticket::Own { key, why }))),
            other => Self::app_words(other, rest, args),
        }
    }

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
            Word::GitCredential => gitcredential::parse(rest).map(Action::GitCredential),
            _other => None,
        }
    }

    pub fn forms(word: Word) -> &'static [&'static str] {
        match word {
            Word::Logs => &["rotate", "open <name>"],
            Word::Events => &["--follow"],
            Word::Libfile => &["<path> [<entry>]"],
            Word::Report => &["<text> [<number>]"],
            Word::Host | Word::Attach | Word::Screen => &["<id>"],
            Word::Send => &["<id> <text>"],
            Word::Sessions => &[
                "",
                "<chat id> list|read|tell ...",
                "start <kind>",
                "restart <id> <text>",
                "tell <pr> <text>",
            ],
            Word::Event => &["<id> <word>"],
            Word::Guard => &["words <kind>"],
            Word::Checkout
            | Word::CheckoutKeep
            | Word::CheckoutThrow
            | Word::FixesStaged
            | Word::CheckStaged => &["<repo> <pr>"],
            Word::Reply => &["<repo> <pr> <id> <text>", "<repo> <pr> <id> --drop"],
            Word::PrEdit => &["<repo>#<pr>"],
            Word::PrComment => &["<repo>#<pr> [<id>]"],
            Word::PrCreate => &["<repo>"],
            Word::PrBase => &["<repo>#<pr> <branch>"],
            Word::CommentEdit | Word::CommentDelete => &["<repo> <id>"],
            Word::Switch => &["<key> <name> <value>"],
            Word::Switches => &["<repo> <number>"],
            Word::Config => &["<name>"],
            Word::Window => &["[--app]", "notify <json>", "icon <path> [--size <n>]"],
            Word::Writing => &["check <path>..."],
            Word::GitCredential => &["get", "store", "erase"],
            Word::Install => &["", "--old-files", "--switch"],
            Word::Version
            | Word::Db
            | Word::Paths
            | Word::Tables
            | Word::Check
            | Word::Errors
            | Word::Health
            | Word::Daily
            | Word::Serve
            | Word::Quit
            | Word::Status
            | Word::Run
            | Word::Shutdown
            | Word::PowerOn
            | Word::Reopen
            | Word::Cards
            | Word::SessionStart
            | Word::MacWaits
            | Word::WaitBuild
            | Word::Tickets
            | Word::Claims
            | Word::NotifyTest
            | Word::Rules
            | Word::Uninstall => &[""],
            Word::State
            | Word::Chat
            | Word::TicketDraft
            | Word::Read
            | Word::ErrorsAck
            | Word::Press
            | Word::ConflictsSolved
            | Word::ConflictsCall
            | Word::Open
            | Word::Ack
            | Word::Settled
            | Word::YourCall
            | Word::Change
            | Word::Claim
            | Word::Unclaim
            | Word::Now
            | Word::NetFailed
            | Word::PostReplies
            | Word::Waiting
            | Word::Threads
            | Word::Resolve
            | Word::NotMine
            | Word::Comment
            | Word::ChangeDone
            | Word::ReviewNow
            | Word::ReviewMine
            | Word::ReviewStop
            | Word::QueueOrder
            | Word::Review
            | Word::Wait
            | Word::Unwait
            | Word::CheckCall
            | Word::MergeAfter
            | Word::Jira
            | Word::Step
            | Word::PrStaged
            | Word::Ask
            | Word::Unask
            | Word::Question
            | Word::Decided
            | Word::Decision
            | Word::Repo
            | Word::TicketNeeded
            | Word::TicketNeededDone
            | Word::TicketReopen
            | Word::TicketStart
            | Word::ClaimTicket
            | Word::UnclaimTicket
            | Word::Yield
            | Word::AutoReviewHours
            | Word::Watch
            | Word::Update => &["..."],
        }
    }

    pub fn not_written(binary: &str, word: Word) -> Failure {
        let how: Vec<String> = Self::forms(word)
            .iter()
            .map(|form| match form {
                &"" => format!("`{binary} {word}`"),
                form => format!("`{binary} {word} {form}`"),
            })
            .collect();
        not_how_for(binary, word, &how.join(", "))
    }

    fn window(rest: &'a [&'a str], args: &Args) -> Option<Action<'a>> {
        match rest {
            [] if !args.has("--size") => {
                let relaunched = match args.flag("--relaunched") {
                    Some(word) => Some(prw_types::window::Window::from_word(word)?),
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

fn press<'a>(rest: &'a [&'a str], args: &Args) -> Action<'a> {
    let on_ticket = rest.split_first().and_then(|(first, rest)| {
        TicketWord::parse(first).map(|word| TicketButton::said(word, rest))
    });
    match on_ticket {
        Some(said) => Action::TicketButton(said),
        None => Action::Button(Button::said(rest, args)),
    }
}

fn bare<T>(rest: &[&str], parsed: T) -> Option<T> {
    rest.is_empty().then_some(parsed)
}

fn one<'a>(rest: &'a [&'a str]) -> Option<&'a str> {
    match rest {
        [only] => Some(only),
        _ => None,
    }
}

fn two<'a>(rest: &'a [&'a str]) -> Option<(&'a str, &'a str)> {
    match rest {
        [first, second] => Some((first, second)),
        _ => None,
    }
}

fn not_how_for(binary: &str, word: Word, how: &str) -> Failure {
    usage(format!(
        "that is not how {binary} {word} is written: {}",
        Binary::said(how)
    ))
}

fn not_how(word: Word, how: &str) -> Failure {
    not_how_for(Binary::name(), word, how)
}

fn sessions<'a>(rest: &'a [&'a str], args: &Args) -> Option<Action<'a>> {
    match rest {
        [] => Some(Action::Sessions),
        [id, rest @ ..] if ChatId::parse(id).is_some() => {
            Some(Action::ChatSessions(chat::talk(id, rest, args)))
        }
        ["start", kind] => Some(Action::SessionsStart(kind)),
        ["restart", id, text @ ..] => Some(Action::SessionsRestart { id, text }),
        ["tell", pr, text @ ..] if !text.is_empty() => Some(Action::SessionsTell { pr, text }),
        _ => None,
    }
}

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

fn fix<'a>(
    word: Word,
    rest: &'a [&'a str],
    shape: impl FnOnce(PrKey, &'a [&'a str]) -> Option<Fix<'a>>,
) -> Action<'a> {
    Action::Fix(pr::fix(word, rest, shape))
}

fn conflict<'a>(
    word: Word,
    rest: &'a [&'a str],
    shape: impl FnOnce(Parsed<PrKey>, &'a [&'a str]) -> Option<Parsed<Conflict<'a>>>,
) -> Action<'a> {
    Action::Conflict(pr::on_pr(word, pr::CONFLICT_WORDS, rest, shape))
}

fn merge<'a>(
    word: Word,
    rest: &'a [&'a str],
    shape: impl FnOnce(Parsed<PrKey>, &'a [&'a str]) -> Option<Parsed<Merge<'a>>>,
) -> Action<'a> {
    Action::Merge(pr::on_pr(word, pr::FIX_WORDS, rest, shape))
}

fn queue<'a>(
    word: Word,
    rest: &'a [&'a str],
    shape: impl FnOnce(Parsed<PrKey>, &'a [&'a str]) -> Option<Parsed<ReviewQueue<'a>>>,
) -> Action<'a> {
    Action::ReviewQueue(pr::on_pr(word, pr::QUEUE_WORDS, rest, shape))
}

fn ticket(shape: Option<Ticket<'_>>) -> Action<'_> {
    Action::Ticket(ticket::said(shape))
}

fn on_ticket<'a>(
    rest: &'a [&'a str],
    shape: impl FnOnce(&'a str, &'a [&'a str]) -> Option<Ticket<'a>>,
) -> Action<'a> {
    ticket(ticket::on_ticket(rest, shape))
}

#[cfg(test)]
#[path = "tests/action.rs"]
mod tests;
