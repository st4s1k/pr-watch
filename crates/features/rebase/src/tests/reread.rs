use prw_core::branches::MockBranches;
use prw_core::cli::provider::MockProvider;
use prw_core::git::MockGit;
use prw_core::githost::MockGitHost;
use prw_core::notifier::MockNotifier;
use prw_core::programs::MockPrograms;
use prw_core::sessions::MockSessions;
use prw_pr::engine::PR;
use prw_pr::pr::Pr;
use prw_store::door::{Kept, ParkedLine};

use crate::world::{picture, World, KEY, NOW};

use super::*;

#[test]
fn an_old_parked_line_is_unparked() {
    let mut world = World::new("old-park");
    world.pr(KEY, Pr::BehindMain, picture("old"));
    let line = "no move in 30 minutes: parked";
    ParkedLine {
        tbl: PR,
        key: KEY,
        line,
    }
    .park(&mut world.conn)
    .unwrap();
    let (git, branches, reads) = (MockGit::new(), MockBranches::new(), MockGitHost::new());
    let (sessions, programs, claude, notifier) = (
        MockSessions::new(),
        MockPrograms::new(),
        MockProvider::new(),
        MockNotifier::new(),
    );
    let state_dir = world.state_dir.clone();
    let reread = Reread {
        state_dir: &state_dir,
        git: &git,
        branches: &branches,
        reads: &reads,
        sessions: &sessions,
        programs: &programs,
        claude: &claude,
        notifier: &notifier,
        jira: None,
    };
    reread.each(&mut world.ctx(NOW), KEY).unwrap();
    assert!(!Kept::read(&world.conn, PR, KEY).unwrap().unwrap().parked);
}
