use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use prw_core::cli::modelflags::ModelFlags;
use prw_core::cli::provider::Provider;
use prw_core::cli::Cli;
use prw_core::process;
use prw_core::turn::Turn;
use prw_core::TurnError;

const NAME: &str = "PR Watch · sorting subtasks";
const LIMIT: Duration = Duration::from_secs(180);

pub(crate) struct SortAsk {
    pub(crate) story: String,
    pub(crate) keys: Vec<String>,
    pub(crate) siblings: HashSet<String>,
}

pub(crate) struct SortTurn {
    pub(crate) cli: Cli,
    pub(crate) prompt: String,
    pub(crate) folder: PathBuf,
    pub(crate) reads: Vec<PathBuf>,
    pub(crate) flags: ModelFlags,
    pub(crate) no_tools: bool,
    pub(crate) use_credits: bool,
}

impl SortTurn {
    fn is_tokens(path: &std::path::Path) -> bool {
        path.components().any(|part| {
            part.as_os_str()
                .to_string_lossy()
                .as_bytes()
                .get(..6)
                .is_some_and(|head| head.eq_ignore_ascii_case(b"tokens"))
        })
    }

    fn run(&self, claude: &dyn Provider) -> Result<String, TurnError> {
        let reads: Vec<PathBuf> = self
            .reads
            .iter()
            .filter(|dir| !Self::is_tokens(dir))
            .cloned()
            .collect();
        claude.turn(&Turn {
            cli: self.cli,
            name: NAME,
            prompt: &self.prompt,
            folder: &self.folder,
            reads: &reads,
            flags: &self.flags,
            limit: LIMIT,
            no_tools: self.no_tools,
            use_credits: self.use_credits,
        })
    }
}

pub(crate) struct SortEnd {
    pub(crate) ask: SortAsk,
    pub(crate) reply: Result<String, TurnError>,
}

struct Under {
    ask: SortAsk,
    reply: Receiver<Result<String, TurnError>>,
}

pub struct Sorting {
    claude: Arc<dyn Provider>,
    under: Mutex<Option<Under>>,
}

impl Sorting {
    pub fn new(claude: Arc<dyn Provider>) -> Sorting {
        Sorting {
            claude,
            under: Mutex::new(None),
        }
    }

    fn held(&self) -> MutexGuard<'_, Option<Under>> {
        self.under.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn busy(&self) -> bool {
        self.held().is_some()
    }

    pub(crate) fn start(&self, ask: SortAsk, turn: SortTurn) -> std::io::Result<()> {
        let mut under = self.held();
        if under.is_some() {
            return Ok(());
        }
        let (sent, reply) = mpsc::sync_channel(1);
        let claude = Arc::clone(&self.claude);
        let dispatch = tracing::dispatcher::get_default(Clone::clone);
        std::thread::Builder::new()
            .name("prw-sort-turn".into())
            .spawn(move || {
                tracing::dispatcher::with_default(&dispatch, || {
                    let got = process::beside_the_check(|| turn.run(&*claude));
                    if sent.send(got).is_err() {
                        tracing::debug!("sort turn receiver dropped before reply");
                    }
                });
            })?;
        *under = Some(Under { ask, reply });
        Ok(())
    }

    pub(crate) fn ended(&self) -> Option<SortEnd> {
        let mut under = self.held();
        let reply = match under.as_ref()?.reply.try_recv() {
            Ok(got) => got,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => Ok(String::new()),
        };
        under.take().map(|one| SortEnd {
            ask: one.ask,
            reply,
        })
    }

    pub fn settle(&self) {
        if let Some(one) = self.held().as_mut() {
            let got = one.reply.recv().unwrap_or_else(|_| Ok(String::new()));
            let (sent, reply) = mpsc::sync_channel(1);
            if sent.send(got).is_err() {
                tracing::debug!("sort settle receiver dropped before reply");
            }
            one.reply = reply;
        }
    }
}

#[cfg(test)]
#[path = "tests/sorting.rs"]
mod tests;
