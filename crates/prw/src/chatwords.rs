//! The words of a chat's session: `prw chat`, `prw sessions <chat> ...`, `prw ticket-draft` and `prw read`. They print
//! the answer; the work is in prw-chat, prw-newticket and prw-reads. Each is parsed in prw-core (`ChatPost`, `CardTalk`,
//! `TicketDraft`, `Read`). The session is the one named in `PR_WATCH_BACKGROUND`, which PR Watch sets in every
//! session it starts.

use prw_core::action::{CardTalk, ChatPost, Parsed, Read, TicketDraft, Word};
use prw_core::clock;
use prw_core::wire::{refused, usage, Args, Reply};
use prw_reads::{github, jira};

use crate::app::App;

/// Each read: its form in a kind's `read` word (the guard's table) and how it is called, in the usage's order.
const READS: [(&str, &str); 9] = [
    ("list", "list"),
    ("/api/", "<address>"),
    (
        "pr",
        "pr <repo> <n> [diff <from-line> | range <old> <new> | file <path>]",
    ),
    ("prs", "prs [all|<repo>]"),
    ("ticket", "ticket <KEY>"),
    ("board", "board [open|<words>]"),
    ("log", "log <repo> [<path>]"),
    ("code", "code <repo> <pattern> | code <repo> show <path>"),
    ("refs", "refs ..."),
];

pub struct ChatWords<'a> {
    pub(crate) app: &'a App,
    pub(crate) args: &'a Args,
}

impl ChatWords<'_> {
    fn session() -> String {
        std::env::var("PR_WATCH_BACKGROUND").unwrap_or_default()
    }

    /// `prw chat <id> say|ask|changed|working "<text>" ...`
    pub fn chat(&self, said: Parsed<ChatPost>) -> Reply {
        let args = self.args;
        let flags = prw_chat::words::Flags {
            file: args.flag("--file"),
            old: args.flag("--old"),
            new: args.flag("--new"),
            undo: args.flag("--undo"),
            sources: args.all("--source"),
        };
        prw_chat::words::run(
            &mut self.app.open()?,
            said,
            &flags,
            &Self::session(),
            clock::now(),
        )
    }

    /// `prw sessions <chat> list | read <who> [--last <n>] | tell <who> "<text>"`
    pub fn sessions(&self, said: CardTalk) -> Reply {
        prw_chat::card_words::run(
            self.app.state_dir(),
            &mut self.app.open()?,
            said,
            &Self::session(),
            prw_newticket::card::of,
            clock::now(),
        )
    }

    /// `prw ticket-draft <chat> set|body|edit|needs|like|show ...`
    pub fn ticket_draft(&self, said: Parsed<TicketDraft>) -> Reply {
        prw_newticket::words::run(
            self.app.state_dir(),
            &mut self.app.open()?,
            said,
            &Self::session(),
            clock::now(),
        )
    }

    /// The usage of `prw read` for the calling session's kind: only the reads its kind may run, so the line never points a
    /// session at a read the guard refuses (a review session tried `list`, a chat's). A terminal sees them all.
    fn read_usage(kind: Option<prw_core::session::Kind>) -> String {
        let forms = kind
            .and_then(|kind| {
                prw_guard::spec(kind)
                    .words
                    .iter()
                    .find(|word| word.name == Word::Read)
            })
            .map(|word| word.forms);
        let calls: Vec<&str> = READS
            .iter()
            .filter(|(form, _)| forms.is_none_or(|forms| forms.contains(form)))
            .map(|(_, call)| *call)
            .collect();
        format!("usage: prw read {}", calls.join(" | "))
    }

    /// One address of the page, read from the server that runs.
    fn address(&self, at: &str) -> Reply {
        prw_reads::addresses::read(at, |path| {
            let (status, body) = prw_serve::Serve::of(self.app.state_dir()).get(path)?;
            if status == 200 {
                Ok(body)
            } else if status == 404 || status == 405 {
                Err(usage(format!(
                    "{path} is not an address a chat reads; `prw read list` names them"
                )))
            } else {
                Err(refused(format!("{path} answered {status}: {body}")))
            }
        })
    }

    /// `prw read <one of READS>`; `read refs` is the settings'. A shape no read takes gets the usage of the calling
    /// session's kind.
    pub fn read(&self, said: Option<Read>) -> Reply {
        let state_dir = self.app.state_dir();
        let Some(said) = said else {
            let kind = self
                .app
                .open()
                .ok()
                .and_then(|conn| {
                    prw_sessions::record::Record::get(&conn, &Self::session())
                        .ok()
                        .flatten()
                })
                .map(|record| record.kind);
            return Err(usage(Self::read_usage(kind)));
        };
        match said {
            Read::List => Ok(prw_reads::addresses::list()),
            Read::Address(at) => self.address(at),
            Read::Pr { repo, n } => github::pr(state_dir, repo, n),
            Read::PrDiff { repo, n, from } => github::pr_diff(state_dir, repo, n, from),
            Read::PrRange { repo, n, old, new } => github::pr_range(state_dir, repo, n, (old, new)),
            Read::PrFile { repo, n, path } => github::pr_file(state_dir, repo, n, path),
            Read::Prs(which) => github::prs(state_dir, which.unwrap_or("all")),
            Read::Ticket(key) => jira::ticket(state_dir, key),
            Read::Board(words) => jira::board(state_dir, words),
            Read::Log { repo, path } => github::log(state_dir, repo, path),
            Read::Code { repo, pattern } => github::code(state_dir, repo, pattern),
            Read::CodeShow { repo, path } => github::show(state_dir, repo, path),
        }
    }
}
