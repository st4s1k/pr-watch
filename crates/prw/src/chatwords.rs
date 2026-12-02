use prw_chat::card_words::CardWords;
use prw_chat::words::{ChatWord, Flags};
use prw_core::action::{CardTalk, ChatPost, Parsed, Read, TicketDraft, Word, REFS_USAGE};
use prw_core::clock;
use prw_core::jira::Jira;
use prw_core::jirarest::JiraRest;
use prw_core::prkey::PrKey;
use prw_core::session::sessionhost::SessionHost;
use prw_core::wire::{usage, Args, Reply};
use prw_reads::addresses::Address;
use prw_reads::cardtext::CardText;
use prw_reads::github::GitHubRead;
use prw_reads::jira::JiraRead;
use prw_reviews::SessionWords;
use prw_serve::cardsources::CardSources;
use prw_sessions::history::History;
use prw_sessions::record::Record;

use crate::app::App;
use crate::help::KIND_VAR;

const REFS_FORMS: &str = REFS_USAGE.split_at("usage: prw read ".len()).1;

const READS: [(&str, &str); 13] = [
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
    (
        "code",
        "code <repo> <pattern> [<path>] | code <repo> show <path>",
    ),
    ("job", "job <repo> <job-id> <file>"),
    ("save", "save <repo> <pr> <path> <file>"),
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

    pub fn chat(&self, said: Parsed<ChatPost>) -> Reply {
        let args = self.args;
        let flags = Flags {
            file: args.flag("--file"),
            old: args.flag("--old"),
            new: args.flag("--new"),
            undo: args.flag("--undo"),
            sources: args.all("--source"),
            catalog: args.has("--catalog"),
        };
        ChatWord::new(flags, &Self::session(), clock::now()).run(&mut self.app.open()?, said)
    }

    pub fn sessions(&self, said: CardTalk) -> Reply {
        let me = Self::session();
        CardWords::new(&SessionHost::new(self.app.state_dir()), &me, clock::now()).run(
            &mut self.app.open()?,
            said,
            prw_newticket::card::ChatCard::of,
        )
    }

    pub fn ticket_draft(&self, said: Parsed<TicketDraft>) -> Reply {
        let jira = Jira::open(self.app.state_dir());
        prw_newticket::words::DraftWords::new(
            self.app.state_dir(),
            &mut self.app.open()?,
            clock::now(),
            jira.as_ref().map(|jira| jira as &dyn JiraRest),
        )
        .run(said, &Self::session())
    }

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
        let lacks: Vec<&str> = ["pr", "code"]
            .into_iter()
            .filter(|read| forms.is_some_and(|forms| !forms.contains(read)))
            .collect();
        match lacks[..] {
            [] => line,
            [read] => format!("{line}; {read} is not this session's read"),
            _ => format!(
                "{line}; {} are not this session's reads",
                lacks.join(" and ")
            ),
        }
    }

    fn guarded_kind(&self) -> Option<prw_core::session::Kind> {
        let named = std::env::var(KIND_VAR)
            .ok()
            .and_then(|word| prw_guard::parse_kind(&word));
        named.or_else(|| {
            let conn = self.app.open().ok()?;
            let record = Record::get(&conn, &Self::session()).ok()??;
            Some(record.kind)
        })
    }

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

    fn pass_head(&self, repo: &str, n: &str) -> Option<String> {
        let conn = self.app.open().ok()?;
        let key = PrKey::said(&self.app.watched(repo).ok()?.name, n)
            .ok()?
            .to_string();
        SessionWords::pass_head(&conn, &key, &Self::session(), clock::now())
    }

    pub fn read(&self, said: Option<Read>) -> Reply {
        let state_dir = self.app.state_dir();
        let Some(said) = said else {
            return Err(usage(Self::read_usage(self.guarded_kind())));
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
            .pr_file(n, path, self.pass_head(repo, n).as_deref()),
            Read::PrSave {
                repo,
                n,
                path,
                file,
            } => GitHubRead {
                state_dir,
                name: repo,
            }
            .pr_save(n, path, file),
            Read::PrGrep { repo, n, pattern } => GitHubRead {
                state_dir,
                name: repo,
            }
            .pr_grep(n, pattern, self.pass_head(repo, n).as_deref()),
            Read::Prs(which) => GitHubRead::prs(state_dir, which.unwrap_or("all")),
            Read::Ticket(key) => JiraRead { state_dir }.ticket(key),
            Read::Board(words) => JiraRead { state_dir }.board(words),
            Read::Log { repo, path } => GitHubRead {
                state_dir,
                name: repo,
            }
            .log(path),
            Read::Code {
                repo,
                pattern,
                path,
            } => GitHubRead {
                state_dir,
                name: repo,
            }
            .code(pattern, path),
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
