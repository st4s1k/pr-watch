//! The words of a chat's session: `prw chat`, `prw sessions <chat> ...`, `prw ticket-draft` and `prw read`. They print
//! the answer; the work is in prw-chat, prw-newticket and prw-reads. Each is parsed in prw-core (`ChatPost`, `CardTalk`,
//! `TicketDraft`, `Read`). The session is the one named in `PR_WATCH_BACKGROUND`, which PR Watch sets in every
//! session it starts.

use prw_chat::card_words::CardWords;
use prw_chat::words::{ChatWord, Flags};
use prw_core::action::{CardTalk, ChatPost, Parsed, Read, TicketDraft, Word, REFS_USAGE};
use prw_core::clock;
use prw_core::wire::{usage, Args, Reply};
use prw_reads::addresses::Address;
use prw_reads::cardtext::CardText;
use prw_reads::github::GitHubRead;
use prw_reads::jira::JiraRead;
use prw_serve::cardsources::CardSources;
use prw_sessions::history::History;
use prw_sessions::record::Record;

use crate::app::App;

/// Each read: its form in a kind's `read` word (the guard's table) and how it is called, in the usage's order.
/// `refs` with its forms in full: a session that may read only the reference repos has no other line to learn them from.
/// Each form is written with its `refs` word in the line (`refs sync | refs status | refs ls ...`): `ls` alone is no read.
const REFS_FORMS: &str = REFS_USAGE.split_at("usage: prw read ".len()).1;

const READS: [(&str, &str); 12] = [
    ("list", "list"),
    ("/api/", "<address>"),
    (
        "pr",
        "pr <repo> <n> [diff <from-line> | range <old> <new> | file <path> | grep <pattern>]",
    ),
    ("prs", "prs [all|<repo>]"),
    ("ticket", "ticket <KEY>"),
    ("board", "board [open|<words>]"),
    ("log", "log <repo> [<path>]"),
    ("code", "code <repo> <pattern> | code <repo> show <path>"),
    ("job", "job <repo> <job-id> <file>"),
    ("session", "session <id> [--last <n>]"),
    ("card", "card <KEY|repo#n>"),
    ("refs", REFS_FORMS),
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
        let flags = Flags {
            file: args.flag("--file"),
            old: args.flag("--old"),
            new: args.flag("--new"),
            undo: args.flag("--undo"),
            sources: args.all("--source"),
        };
        ChatWord::new(flags, &Self::session(), clock::now()).run(&mut self.app.open()?, said)
    }

    /// `prw sessions <chat> list | read <who> [--last <n>] | tell <who> "<text>"`
    pub fn sessions(&self, said: CardTalk) -> Reply {
        let me = Self::session();
        CardWords::new(self.app.state_dir(), &me, clock::now()).run(
            &mut self.app.open()?,
            said,
            prw_newticket::card::ChatCard::of,
        )
    }

    /// `prw ticket-draft <chat> set|body|edit|needs|like|show ...`
    pub fn ticket_draft(&self, said: Parsed<TicketDraft>) -> Reply {
        prw_newticket::words::DraftWords::new(
            self.app.state_dir(),
            &mut self.app.open()?,
            clock::now(),
        )
        .run(said, &Self::session())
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
        let calls: Vec<String> = READS
            .iter()
            .filter(|(form, _)| forms.is_none_or(|forms| forms.contains(form)))
            .map(|(form, call)| match *form {
                "refs" => call.replace(" | ", " | refs "),
                _ => call.to_string(),
            })
            .collect();
        let line = format!("usage: prw read {}", calls.join(" | "));
        match forms {
            Some(forms) if !forms.contains(&"pr") || !forms.contains(&"code") => {
                format!("{line}; pr and code are not this session's reads")
            }
            _ => line,
        }
    }

    /// One address of the page, read from the server that runs.
    fn address(&self, at: &str) -> Reply {
        Address(at).read(|path| prw_serve::Serve::of(self.app.state_dir()).read(path))
    }

    fn history(&self, id: &str, last: Option<usize>) -> Reply {
        match Record::get(&self.app.open()?, id).map_err(usage)? {
            Some(record) => Ok(History::of(&record).read(last)),
            None => Err(usage(format!(
                "no session called {id} is known; `prw sessions --all` lists them"
            ))),
        }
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
                .and_then(|conn| Record::get(&conn, &Self::session()).ok().flatten())
                .map(|record| record.kind);
            return Err(usage(Self::read_usage(kind)));
        };
        match said {
            Read::List => Ok(Address::list()),
            Read::Address(at) => self.address(at),
            Read::Pr { repo, n } => GitHubRead {
                state_dir,
                name: repo,
            }
            .pr(n),
            Read::PrDiff { repo, n, from } => GitHubRead {
                state_dir,
                name: repo,
            }
            .pr_diff(n, from),
            Read::PrRange { repo, n, old, new } => GitHubRead {
                state_dir,
                name: repo,
            }
            .pr_range(n, old, new),
            Read::PrFile { repo, n, path } => GitHubRead {
                state_dir,
                name: repo,
            }
            .pr_file(n, path),
            Read::PrGrep { repo, n, pattern } => GitHubRead {
                state_dir,
                name: repo,
            }
            .pr_grep(n, pattern),
            Read::Prs(which) => GitHubRead::prs(state_dir, which.unwrap_or("all")),
            Read::Ticket(key) => JiraRead { state_dir }.ticket(key),
            Read::Board(words) => JiraRead { state_dir }.board(words),
            Read::Log { repo, path } => GitHubRead {
                state_dir,
                name: repo,
            }
            .log(path),
            Read::Code { repo, pattern } => GitHubRead {
                state_dir,
                name: repo,
            }
            .code(pattern),
            Read::CodeShow { repo, path } => GitHubRead {
                state_dir,
                name: repo,
            }
            .show(path),
            Read::Job { repo, id, file } => GitHubRead {
                state_dir,
                name: repo,
            }
            .job(id, file),
            Read::Session { id, last } => self.history(id, last),
            Read::Card(target) => {
                CardText::of(&CardSources::of(state_dir)).text(target, clock::now())
            }
        }
    }
}
