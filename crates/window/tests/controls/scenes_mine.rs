// The scenes of an opened My PRs card's own controls: what its bar and the bodies of its fold rows offer and send. Each is a
// press of a button `prw` offers, in the page's words.
use crate::scene::{Scene, Target};
use crate::worlds::Worlds;
use prw_window::pane::Pane;

const ROW: Target = Target::row("Retry upload on timeout");
const FINDING: Target = Target::row("Retry cap is never enforced on 504");
const BEHIND: Target = Target::row("Behind main");
const CHECK: Target = Target::row("test");
const WAIT: Target = Target::row("Waits for Lena");
const COMMENT: Target = Target::row("Lena: run it in the transaction");
const MARK_FINDING: Target = Target::role(eframe::egui::Role::ComboBox, "Mark this finding");
const MARK_COMMENT: Target = Target::role(eframe::egui::Role::ComboBox, "Mark this comment");

pub struct MineScenes;

impl MineScenes {
    pub fn all() -> Vec<Scene> {
        let mut all = Self::bar();
        all.extend(Self::session());
        all.extend(Self::rows());
        all
    }

    /// Review now, Go first, Send all, Wait for someone, Stop the ticket's session, Stages and What it did.
    fn bar() -> Vec<Scene> {
        vec![
            Scene::of("My PRs › Review now", Pane::List, || {
                Worlds::going("review-mine", "Review now")
            })
            .after(&[ROW])
            .sends("POST /api/action review-mine"),
            Scene::of("My PRs › Go first", Pane::List, || {
                Worlds::going("review-mine", "Go first")
            })
            .after(&[ROW])
            .sends("POST /api/action review-mine"),
            Scene::of(
                "My PRs › Send all to my session",
                Pane::List,
                Worlds::sending_all,
            )
            .after(&[ROW])
            .sends("POST /api/action thread-send"),
            Scene::of("My PRs › Wait for someone", Pane::List, Worlds::waitable)
                .after(&[ROW])
                .shows("Waits for someone"),
            Scene::of("My PRs › Set", Pane::List, Worlds::waitable)
                .after(&[ROW, Target::label("Wait for someone")])
                .typing("Who", "Lena")
                .typing("What", "which markets count as void?")
                .sends("POST /api/waits/set"),
            Scene::of(
                "My PRs › Stop the ticket's session",
                Pane::List,
                Worlds::stoppable,
            )
            .after(&[ROW])
            .sends("POST /api/tickets/stop")
            .asks(Target::last("Stop")),
            Scene::of("My PRs › Stages", Pane::List, Worlds::prs)
                .after(&[ROW])
                .sends("GET /api/stages"),
            Scene::of("My PRs › What it did", Pane::List, Worlds::reviewed)
                .after(&[ROW])
                .sends("GET /api/did?repo=api&pr=221"),
        ]
    }

    /// The moves of the session told about the PR.
    fn session() -> Vec<Scene> {
        let moves = || {
            Worlds::telling(
                &[
                    ("keep", "Keep in a fix session"),
                    ("throw", "Set aside"),
                    ("start", "Start a new fix session"),
                    ("stop", "Stop telling"),
                    ("again", "Tell again"),
                ],
                &["src/upload.rs"],
            )
        };
        vec![
            Scene::of("My PRs › Stop telling", Pane::List, moves)
                .after(&[ROW])
                .sends("POST /api/action thread-tell"),
            Scene::of("My PRs › Tell again", Pane::List, moves)
                .after(&[ROW])
                .sends("POST /api/action thread-tell"),
            Scene::of("My PRs › Start a new fix session", Pane::List, moves)
                .after(&[ROW])
                .sends("POST /api/action thread-tell"),
            Scene::of("My PRs › Keep in a fix session", Pane::List, moves)
                .after(&[ROW])
                .sends("POST /api/action thread-tell"),
            Scene::of("My PRs › Set aside", Pane::List, moves)
                .after(&[ROW])
                .sends("POST /api/action thread-tell")
                .asks(Target::last("Set aside")),
        ]
    }

    /// What the opened rows of the fold offer: a finding's Send and mark, a comment's mark and Post, a check's Re-run, Solve and
    /// Rebase now, the waits' Clear.
    fn rows() -> Vec<Scene> {
        vec![
            Scene::of(
                "My PRs › Send to my session",
                Pane::List,
                Worlds::finding_marked,
            )
            .after(&[ROW, FINDING])
            .sends("POST /api/action thread-send"),
            Scene::of(
                "My PRs › Mark this finding",
                Pane::List,
                Worlds::finding_marked,
            )
            .after(&[ROW, FINDING, MARK_FINDING])
            .pressing(Target::last("Not relevant"))
            .sends("POST /api/action mark-finding"),
            Scene::of("My PRs › Mark this comment", Pane::List, Worlds::commented)
                .after(&[ROW, COMMENT, MARK_COMMENT])
                .pressing(Target::last("Done"))
                .sends("POST /api/teamcomments/mark"),
            Scene::of("My PRs › Post the answer", Pane::List, Worlds::commented)
                .after(&[ROW, COMMENT])
                .sends("POST /api/teamcomments/post"),
            Scene::of("My PRs › Re-run", Pane::List, Worlds::failing_check)
                .after(&[ROW, CHECK])
                .sends("POST /api/action check-rerun"),
            Scene::of("My PRs › Solve", Pane::List, Worlds::behind)
                .after(&[ROW, BEHIND])
                .sends("POST /api/action conflict-solve"),
            Scene::of("My PRs › Rebase now", Pane::List, Worlds::behind)
                .after(&[ROW, BEHIND])
                .sends("POST /api/action rebase-now")
                .asks(Target::last("Rebase")),
            Scene::of("My PRs › Rebase all behind", Pane::List, Worlds::behind_all)
                .sends("POST /api/action rebase-now")
                .asks(Target::last("Rebase all")),
            Scene::of("My PRs › Clear the wait", Pane::List, Worlds::waiting)
                .after(&[ROW, WAIT])
                .sends("POST /api/waits/clear"),
            Scene::of("My PRs › Clear the after-wait", Pane::List, Worlds::waiting)
                .after(&[ROW, WAIT])
                .sends("POST /api/waits/after/clear"),
        ]
    }
}
