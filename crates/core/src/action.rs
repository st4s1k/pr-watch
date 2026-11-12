//! What PR Watch can be asked to do. A call of `prw` is parsed once, here: its first word is a `Word`, and the word
//! with its arguments is an `Action`. `prw` does each action in one `match`.
//! A word whose file still reads its own arguments carries them as they came (`Rest`).
mod word;

pub use word::Word;

use crate::chat::Chat;
use crate::wire::Args;

/// The words after the ones an action has read.
pub type Rest<'a> = &'a [&'a str];

/// One call of `prw`, parsed.
#[derive(Debug, PartialEq, Eq)]
pub enum Action<'a> {
    Version,
    Db,
    Paths,
    Tables,
    State(Rest<'a>),
    Check,
    LogsRotate,
    LogsOpen(&'a str),
    EventsFollow,
    Report {
        text: &'a str,
        number: Option<&'a str>,
    },
    Errors,
    ErrorsAck(Rest<'a>),
    Health,
    Daily,
    Serve,
    Quit,
    /// `status`, `run`, `shutdown`, `power-on` or `reopen`: a button of the page's header, said as a word.
    Press(Word),
    Cards,
    Host(&'a str),
    Attach(&'a str),
    Send {
        id: &'a str,
        text: Rest<'a>,
    },
    Screen(&'a str),
    Sessions,
    /// `sessions <chat> ...`: a chat talks to the sessions of its card.
    ChatSessions {
        chat: &'a str,
        rest: Rest<'a>,
    },
    SessionsStart(&'a str),
    SessionsRestart {
        id: &'a str,
        text: Rest<'a>,
    },
    SessionsTell {
        pr: &'a str,
        text: Rest<'a>,
    },
    Chat(Rest<'a>),
    TicketDraft(Rest<'a>),
    ReadRefs(Rest<'a>),
    Read(Rest<'a>),
    Event {
        id: &'a str,
        word: &'a str,
    },
    SessionStart,
    GuardWords(&'a str),
    MacWaits,
    Checkout {
        repo: &'a str,
        pr: &'a str,
    },
    CheckoutKeep {
        repo: &'a str,
        pr: &'a str,
    },
    CheckoutThrow {
        repo: &'a str,
        pr: &'a str,
    },
    /// `fixes-staged`, or `check-staged` as the check session says it.
    FixesStaged {
        repo: &'a str,
        pr: &'a str,
    },
    Reply {
        repo: &'a str,
        pr: &'a str,
        id: &'a str,
        text: Rest<'a>,
    },
    ReplyDrop {
        repo: &'a str,
        pr: &'a str,
        id: &'a str,
        text: Rest<'a>,
    },
    PrEdit(&'a str),
    Switch {
        key: &'a str,
        name: &'a str,
        value: &'a str,
    },
    /// A word of the conflict session.
    Conflict(Word, Rest<'a>),
    /// A word of the fix session.
    Fix(Word, Rest<'a>),
    /// A word of the review queue.
    ReviewQueue(Word, Rest<'a>),
    Review(Rest<'a>),
    /// A word of what a PR needs to merge.
    Merge(Word, Rest<'a>),
    Jira(Rest<'a>),
    Ticketboard(Rest<'a>),
    Tickets,
    /// A word of a ticket's own session.
    Ticket(Word, Rest<'a>),
    NotifyTest,
    AutoReviewHours(Rest<'a>),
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
    Setup,
    Watch(Rest<'a>),
    Update(Rest<'a>),
    WritingCheck(Rest<'a>),
}

impl<'a> Action<'a> {
    /// The action `words` and the flags of `args` say. None for a first word that is not one of prw's, or for
    /// arguments no action of that word takes: the caller reports it once.
    pub fn parse(words: Rest<'a>, args: &Args) -> Option<Action<'a>> {
        let (first, rest) = words.split_first()?;
        let word = Word::parse(first)?;
        match word {
            Word::Version => bare(rest, Action::Version),
            Word::Db => bare(rest, Action::Db),
            Word::Paths => bare(rest, Action::Paths),
            Word::Tables => bare(rest, Action::Tables),
            Word::State => Some(Action::State(rest)),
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
            Word::Status | Word::Run | Word::Shutdown | Word::PowerOn | Word::Reopen => {
                bare(rest, Action::Press(word))
            }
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
            Word::Sessions => sessions(rest),
            Word::Chat => Some(Action::Chat(rest)),
            Word::TicketDraft => Some(Action::TicketDraft(rest)),
            Word::Read => match rest {
                ["refs", rest @ ..] => Some(Action::ReadRefs(rest)),
                _ => Some(Action::Read(rest)),
            },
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
            Word::Checkout => two(rest).map(|(repo, pr)| Action::Checkout { repo, pr }),
            Word::CheckoutKeep => two(rest).map(|(repo, pr)| Action::CheckoutKeep { repo, pr }),
            Word::CheckoutThrow => two(rest).map(|(repo, pr)| Action::CheckoutThrow { repo, pr }),
            Word::FixesStaged | Word::CheckStaged => {
                two(rest).map(|(repo, pr)| Action::FixesStaged { repo, pr })
            }
            Word::Reply => reply(rest, args),
            Word::PrEdit => one(rest).map(Action::PrEdit),
            Word::Switch => match rest {
                [key, name, value] => Some(Action::Switch { key, name, value }),
                _ => None,
            },
            Word::ConflictsSolved | Word::ConflictsCall => Some(Action::Conflict(word, rest)),
            Word::Open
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
            | Word::ChangeDone => Some(Action::Fix(word, rest)),
            Word::ReviewNow | Word::ReviewMine | Word::ReviewStop | Word::QueueOrder => {
                Some(Action::ReviewQueue(word, rest))
            }
            Word::Review => Some(Action::Review(rest)),
            Word::Wait | Word::Unwait | Word::CheckCall => Some(Action::Merge(word, rest)),
            Word::Jira => Some(Action::Jira(rest)),
            Word::Ticketboard => Some(Action::Ticketboard(rest)),
            Word::Tickets => bare(rest, Action::Tickets),
            Word::Step
            | Word::PrStaged
            | Word::Ask
            | Word::Unask
            | Word::Question
            | Word::Decided
            | Word::Repo
            | Word::TicketNeeded
            | Word::TicketNeededDone
            | Word::ClaimTicket
            | Word::UnclaimTicket
            | Word::Own => Some(Action::Ticket(word, rest)),
            Word::NotifyTest => bare(rest, Action::NotifyTest),
            Word::AutoReviewHours => Some(Action::AutoReviewHours(rest)),
            Word::Switches => two(rest).map(|(repo, number)| Action::Switches { repo, number }),
            Word::Config => one(rest).map(Action::Config),
            Word::Rules => bare(rest, Action::Rules),
            Word::Install if args.has("--old-files") => bare(rest, Action::InstallOldFiles),
            Word::Install if args.has("--switch") => bare(rest, Action::InstallSwitch),
            Word::Install => bare(rest, Action::Install),
            Word::Uninstall => bare(rest, Action::Uninstall),
            Word::Setup => bare(rest, Action::Setup),
            Word::Watch => Some(Action::Watch(rest)),
            Word::Update => Some(Action::Update(rest)),
            Word::Writing => match rest {
                ["check", paths @ ..] => Some(Action::WritingCheck(paths)),
                _ => None,
            },
        }
    }
}

/// `action` for a word that takes no argument.
fn bare<'a>(rest: Rest<'a>, action: Action<'a>) -> Option<Action<'a>> {
    rest.is_empty().then_some(action)
}

/// The one argument of a word that takes one.
fn one<'a>(rest: Rest<'a>) -> Option<&'a str> {
    match rest {
        [only] => Some(only),
        _ => None,
    }
}

/// The two arguments of a word that takes two.
fn two<'a>(rest: Rest<'a>) -> Option<(&'a str, &'a str)> {
    match rest {
        [first, second] => Some((first, second)),
        _ => None,
    }
}

/// `sessions`: the list, a chat's words, or PR Watch's own `start`, `restart` and `tell`.
fn sessions<'a>(rest: Rest<'a>) -> Option<Action<'a>> {
    match rest {
        [] => Some(Action::Sessions),
        [chat, rest @ ..] if Chat::is_id(chat) => Some(Action::ChatSessions { chat, rest }),
        ["start", kind] => Some(Action::SessionsStart(kind)),
        ["restart", id, text @ ..] => Some(Action::SessionsRestart { id, text }),
        ["tell", pr, text @ ..] if !text.is_empty() => Some(Action::SessionsTell { pr, text }),
        _ => None,
    }
}

/// `reply <repo> <pr> <id> <text>`, or with `--drop` the reply taken back.
fn reply<'a>(rest: Rest<'a>, args: &Args) -> Option<Action<'a>> {
    match rest {
        [repo, pr, id, text @ ..] if args.has("--drop") => {
            Some(Action::ReplyDrop { repo, pr, id, text })
        }
        [repo, pr, id, text @ ..] if !text.is_empty() => Some(Action::Reply { repo, pr, id, text }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(words: Rest<'_>) -> Option<Action<'_>> {
        Action::parse(words, &Args::parse(&[]).expect("no flags"))
    }

    /// The arguments and the flag of one call of `word` that an action takes, as its usage line writes them.
    fn call(word: Word) -> (Rest<'static>, &'static [&'static str]) {
        match word {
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
            | Word::Sessions
            | Word::SessionStart
            | Word::MacWaits
            | Word::Tickets
            | Word::NotifyTest
            | Word::Rules
            | Word::Install
            | Word::Uninstall
            | Word::Setup
            | Word::Libfile => (&[], &[]),
            Word::Events => (&[], &["--follow"]),
            Word::Logs => (&["rotate"], &[]),
            Word::Guard => (&["words", "fix"], &[]),
            Word::Writing => (&["check", "notes.md"], &[]),
            Word::Report | Word::Host | Word::Attach | Word::Screen | Word::Config => {
                (&["one"], &[])
            }
            Word::PrEdit => (&["orders#7"], &[]),
            Word::Send => (&["0a1b2c3d", "go on"], &[]),
            Word::Event => (&["0a1b2c3d", "stop"], &[]),
            Word::Checkout
            | Word::CheckoutKeep
            | Word::CheckoutThrow
            | Word::FixesStaged
            | Word::CheckStaged
            | Word::Switches => (&["orders", "7"], &[]),
            Word::Reply => (&["orders", "7", "12", "done"], &[]),
            Word::Switch => (&["orders#7", "auto-fix", "on"], &[]),
            // these words read their own arguments: any pass
            Word::State
            | Word::ErrorsAck
            | Word::Chat
            | Word::TicketDraft
            | Word::Read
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
            | Word::Jira
            | Word::Ticketboard
            | Word::Step
            | Word::PrStaged
            | Word::Ask
            | Word::Unask
            | Word::Question
            | Word::Decided
            | Word::Repo
            | Word::TicketNeeded
            | Word::TicketNeededDone
            | Word::ClaimTicket
            | Word::UnclaimTicket
            | Word::Own
            | Word::AutoReviewHours
            | Word::Watch
            | Word::Update => (&["orders", "7"], &[]),
        }
    }

    #[test]
    fn every_word_parses_into_an_action_and_no_two_share_a_text() {
        for word in Word::ALL {
            assert_eq!(Word::parse(word.as_str()), Some(*word));
            let (rest, flags) = call(*word);
            let mut words = vec![word.as_str()];
            words.extend(rest);
            let flags: Vec<String> = flags.iter().map(|flag| flag.to_string()).collect();
            let action = Action::parse(&words, &Args::parse(&flags).expect("the flags"));
            // `main` answers `libfile` before the flags are read
            assert_eq!(action.is_some(), *word != Word::Libfile, "prw {word}");
        }
    }

    #[test]
    fn a_call_parses_once_into_its_action_and_a_shape_no_action_takes_into_none() {
        assert_eq!(parsed(&["version"]), Some(Action::Version));
        assert_eq!(parsed(&["version", "more"]), None);
        assert_eq!(
            parsed(&["logs", "open", "prw"]),
            Some(Action::LogsOpen("prw"))
        );
        assert_eq!(parsed(&["power-on"]), Some(Action::Press(Word::PowerOn)));
        assert_eq!(
            parsed(&["check-staged", "orders", "7"]),
            Some(Action::FixesStaged {
                repo: "orders",
                pr: "7"
            })
        );
        assert_eq!(
            parsed(&["sessions", "0a1b2c3d", "list"]),
            Some(Action::ChatSessions {
                chat: "0a1b2c3d",
                rest: &["list"]
            })
        );
        assert_eq!(
            parsed(&["not-mine", "orders", "7"]),
            Some(Action::Fix(Word::NotMine, &["orders", "7"]))
        );
        assert_eq!(parsed(&["auto-fix-on"]), None);
        assert_eq!(parsed(&[]), None);
    }
}
