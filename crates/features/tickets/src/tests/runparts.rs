use std::path::PathBuf;

use prw_core::cli::provider::MockProvider;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::session::{ClientError, StartError};
use prw_core::sessions::MockSessions;
use prw_core::ticketboard::TicketBoard;
use prw_types::statedir::StateDir;

use crate::sorting::Sorting;
use crate::ticketrun::TicketRun;

pub(crate) struct RunParts {
    pub(crate) sessions: MockSessions,
    pub(crate) programs: MockPrograms,
    pub(crate) claude: MockProvider,
    pub(crate) notifier: MockNotifier,
    pub(crate) sorting: Sorting,
}

impl RunParts {
    pub(crate) fn new() -> Self {
        Self {
            sessions: MockSessions::new(),
            programs: MockPrograms::new(),
            claude: MockProvider::new(),
            notifier: MockNotifier::new(),
            sorting: Self::sorting(),
        }
    }

    pub(crate) fn with_sessions(setup: impl FnOnce(&mut MockSessions)) -> Self {
        let mut parts = Self::new();
        setup(&mut parts.sessions);
        parts
    }

    pub(crate) fn sorting() -> Sorting {
        Sorting::new(std::sync::Arc::new(MockProvider::new()))
    }

    pub(crate) fn git(setup: impl FnOnce(&mut prw_core::git::MockGit)) -> prw_core::git::MockGit {
        let mut git = prw_core::git::MockGit::new();
        setup(&mut git);
        git
    }

    pub(crate) fn run<'a>(
        &'a self,
        state_dir: &'a StateDir,
        jira: Option<&'a dyn TicketBoard>,
    ) -> TicketRun<'a> {
        TicketRun {
            state_dir,
            sessions: &self.sessions,
            programs: &self.programs,
            claude: &self.claude,
            sorting: &self.sorting,
            notifier: &self.notifier,
            jira,
            git: None,
            branches: None,
            reads: None,
        }
    }
}

pub(crate) fn programs_with(bin: &'static str) -> MockPrograms {
    let mut programs = MockPrograms::new();
    programs
        .expect_find()
        .returning(move |name| (name == bin).then(|| PathBuf::from(format!("/fake/{bin}"))));
    programs
        .expect_docker_prune()
        .returning(|_| Ok(String::new()));
    programs
}

pub(crate) fn programs_with_claude() -> MockPrograms {
    programs_with("claude")
}

pub(crate) fn sessions_starting(
    times: impl Into<mockall::TimesRange>,
    answer: fn() -> Result<(), StartError>,
) -> MockSessions {
    let mut sessions = MockSessions::new();
    sessions.expect_list().returning(Vec::new);
    sessions
        .expect_info()
        .returning(|id| Err(ClientError::NotRunning(id.to_string())));
    sessions
        .expect_start()
        .times(times)
        .returning(move |_, _, _, _| answer());
    sessions
}

pub(crate) fn branches_named(
    times: impl Into<mockall::TimesRange>,
    names: &'static [&'static str],
) -> prw_core::githost::MockGitHost {
    let mut branches = prw_core::githost::MockGitHost::new();
    branches
        .expect_branches_named()
        .times(times)
        .returning(move |_, _| Ok(names.iter().map(|name| (*name).to_string()).collect()));
    branches
}

pub(crate) fn keep_unread_session(conn: &prw_store::store::Db, id: &str, key: &str) {
    conn.write(|tx| {
        tx.exec(
            "INSERT INTO sessions (id, kind, key, pr, job, host, claude, since, state, folder, began, pass)
             VALUES (?1, 'unread', ?2, '', '', ?1, '', 1, 'working', '', 1, '')",
            prw_store::store::params![id, key],
        )
    })
    .unwrap();
}

fn set_cli_word(conn: &prw_store::store::Db, id: &str, word: &str) {
    let changed = conn
        .write(|tx| {
            tx.exec(
                "UPDATE sessions SET cli = ?2 WHERE id = ?1",
                prw_store::store::params![id, word],
            )
        })
        .unwrap();
    assert_eq!(changed, 1, "{id} is kept");
}

pub(crate) fn damage_session(conn: &prw_store::store::Db, id: &str) {
    set_cli_word(conn, id, "unread");
}

pub(crate) fn mend_session(conn: &prw_store::store::Db, id: &str) {
    set_cli_word(conn, id, prw_core::cli::Cli::Claude.word());
}
