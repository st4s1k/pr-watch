use prw_core::cli::provider::MockProvider;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;
use prw_core::ticketboard::TicketBoard;
use prw_types::statedir::StateDir;

use crate::sorting::Sorting;
use crate::ticketrun::TicketRun;

pub(crate) struct RunParts {
    sessions: MockSessions,
    programs: MockPrograms,
    claude: MockProvider,
    notifier: MockNotifier,
    sorting: Sorting,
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

    pub(crate) fn sorting() -> Sorting {
        Sorting::new(std::sync::Arc::new(MockProvider::new()))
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
