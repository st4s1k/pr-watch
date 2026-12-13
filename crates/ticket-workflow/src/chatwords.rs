use prw_action::action::{CardTalk, ChatPost, Parsed, Read, TicketDraft, Word, REFS_USAGE};
use prw_action::wire::Args;
use prw_backend::cardsources::CardSources;
use prw_chat::card_words::CardWords;
use prw_chat::words::{ChatWord, Flags};
use prw_cli::read::SharedRead;
use prw_reads::addresses::Address;
use prw_reads::cardtext::CardText;
use prw_reads::jira::JiraRead;
use prw_reviews::SessionWords;
use prw_sessions::history::History;
use prw_sessions::record::Record;
use prw_types::clock;
use prw_types::failure::{usage, Reply};
use prw_types::prkey::PrKey;

use crate::app::App;
use prw_cli::help::KIND_VAR;

const REFS_FORMS: &str = REFS_USAGE.split_at("usage: {bin} read ".len()).1;

const READS: [(&str, &str); 18] = [
    ("list", "list"),
    ("/api/", "<address>"),
    ("repo", "repo [<name>]"),
    (
        "pr",
        "pr <repo> <n> [diff [<from-line>] | range <old> <new> | file <path> | grep <pattern>]",
    ),
    (
        "prs",
        "prs [all|<repo>] [--state open|merged|all] [--search <q>]",
    ),
    ("checks", "checks <repo> <n> [--required] [--watch]"),
    (
        "runs",
        "runs <repo> [<run-id> [--attempt <n>] | [--branch <b>] [--workflow <w>] [--head <sha>]]",
    ),
    ("run-log", "run-log <repo> <run-id> <file>"),
    ("comments", "comments <repo> [<n> | --page <p>]"),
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
            after_push: args.flag("--after-push"),
            sources: args.all("--source"),
            catalog: args.has("--catalog"),
        };
        ChatWord::new(flags, &Self::session(), clock::now()).run(&mut self.app.open()?, said)
    }

    pub fn sessions(&self, said: CardTalk) -> Reply {
        let me = Self::session();
        CardWords::new(self.app.adapters().sessions(), &me, clock::now()).run(
            &mut self.app.open()?,
            said,
            prw_newticket::card::ChatCard::of,
        )
    }

    pub fn ticket_draft(&self, said: Parsed<TicketDraft>) -> Reply {
        let adapters = self.app.adapters();
        prw_newticket::words::DraftWords {
            state_dir: self.app.state_dir(),
            sessions: adapters.sessions(),
            programs: adapters.programs(),
            claude: adapters.claude(),
            notifier: adapters.notifier(),
            conn: &mut self.app.open()?,
            now: clock::now(),
            board: adapters.board(),
        }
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
        let line = format!("usage: ticket-workflow read {}", calls.join(" | "));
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
            let sid = Self::session().parse().ok()?;
            let record = Record::get(&conn, &sid).ok()??;
            Some(record.kind)
        })
    }

    fn address(&self, at: &str) -> Reply {
        Address(at).read(|path| {
            prw_backend::ReadPath::read(
                self.app.state_dir(),
                self.app.adapters(),
                self.app.registry(),
                path,
            )
        })
    }

    fn history(&self, id: &str, last: Option<usize>) -> Reply {
        let conn = self.app.open()?;
        let found = match id.parse() {
            Ok(sid) => Record::get(&conn, &sid).map_err(usage)?,
            Err(_) => None,
        };
        match found {
            Some(record) => Ok(History::of(&record).read(last)),
            None => Err(usage(format!(
                "no session called {id} is known; `ticket-workflow sessions --all` lists them"
            ))),
        }
    }

    fn pass_key(&self, pr: &PrKey) -> Option<String> {
        Some(PrKey::new(self.app.watched(pr.repo()).ok()?.name, pr.number()).to_string())
    }

    fn pass_head(&self, pr: &PrKey) -> Option<String> {
        let key = self.pass_key(pr)?;
        let conn = self.app.open().ok()?;
        SessionWords::pass_head(&conn, &key, &Self::session(), clock::now())
    }

    fn pass_read(&self, repo: &str, n: &str, words: Vec<u64>) {
        let kept = PrKey::said(repo, n)
            .ok()
            .and_then(|pr| self.pass_key(&pr))
            .zip(self.app.open().ok())
            .map(|(key, mut conn)| {
                SessionWords::pass_read(&mut conn, &key, &Self::session(), clock::now(), words)
            });
        if let Some(Err(why)) = kept {
            prw_core::log::action(&format!(
                "{repo}#{n}: what the pass read is not kept: {}",
                why.line
            ));
        }
    }

    fn pass_head_of(&self, repo: &str, n: &str) -> Option<String> {
        PrKey::said(repo, n).ok().and_then(|pr| self.pass_head(&pr))
    }

    pub fn read(&self, said: Option<Read>) -> Reply {
        let state_dir = self.app.state_dir();
        let adapters = self.app.adapters();
        let Some(said) = said else {
            return Err(usage(Self::read_usage(self.guarded_kind())));
        };
        if let Some(reply) = (SharedRead {
            state_dir,
            adapters: adapters.inner(),
            tool: prw_core::session::Tool::TicketWorkflow,
        })
        .run(
            &said,
            |repo, n| self.pass_head_of(repo, n),
            |repo, n, words| self.pass_read(repo, n, words),
        ) {
            return reply;
        }
        match said {
            Read::List => Ok(Address::list()),
            Read::Address(at) => self.address(at),
            Read::Ticket(key) => JiraRead {
                state_dir,
                board: adapters.board(),
            }
            .ticket(key),
            Read::Board(words) => JiraRead {
                state_dir,
                board: adapters.board(),
            }
            .board(words),
            Read::Session { id, last } => self.history(id, last),
            Read::Card(target) => CardText::of(
                &CardSources::of(state_dir, adapters).with_registry(self.app.registry()),
            )
            .text(target, clock::now()),
            Read::Repo(_)
            | Read::Pr { .. }
            | Read::PrDiff { .. }
            | Read::PrRange { .. }
            | Read::PrFile { .. }
            | Read::PrSave { .. }
            | Read::PrGrep { .. }
            | Read::Checks { .. }
            | Read::Runs { .. }
            | Read::RunJobs { .. }
            | Read::RunLog { .. }
            | Read::Prs { .. }
            | Read::Comments { .. }
            | Read::Log { .. }
            | Read::Code { .. }
            | Read::CodeShow { .. }
            | Read::Job { .. } => unreachable!("handled by SharedRead"),
        }
    }
}
