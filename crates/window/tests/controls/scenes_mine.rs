use super::scene::{Scene, Target};
use super::worlds::Worlds;
use eframe::egui::Role;
use prw_window::pane::Pane;

const ROW: Target = Target::label("Open Detail for api#221");
const FINDING: Target = Target::row("Retry cap is never enforced on 504");
const BEHIND: Target = Target::row("Behind main");
const CHANGE: Target = Target::row("Use the new name");
const CHECK: Target = Target::row("test");
const WAIT: Target = Target::row("Waits for Lena");
const HELD: Target = Target::row("Your go \u{b7} 1 of 2 met");
const COMMENT: Target = Target::row("Lena: run it in the transaction");
const MARK_FINDING: Target = Target::role(eframe::egui::Role::ComboBox, "Mark this finding");
const MARK_COMMENT: Target = Target::role(eframe::egui::Role::ComboBox, "Mark this comment");

pub struct MineScenes;

impl MineScenes {
    pub fn all() -> Vec<Scene> {
        let mut all = Self::bar();
        all.extend(Self::session());
        all.extend(Self::rows());
        all.extend(Self::history());
        all.extend(Self::reviewers());
        all
    }

    fn reviewers() -> Vec<Scene> {
        let reviewers = Target::role(Role::Button, "Reviewers");
        vec![
            Scene::of(
                "My PRs › Take mira-k off",
                Pane::List,
                Worlds::reviewers_asked,
            )
            .after(&[ROW, reviewers])
            .sends("POST /api/action pr-reviewers"),
            Scene::of("My PRs › Undo", Pane::List, Worlds::reviewers_asked)
                .after(&[ROW, reviewers])
                .sends("POST /api/action pr-reviewers"),
            Scene::of("My PRs › + Add", Pane::List, Worlds::reviewers_asked)
                .after(&[ROW, reviewers])
                .shows("Type a login or a group"),
            Scene::of("My PRs › Ask team-api", Pane::List, Worlds::nobody_asked)
                .after(&[ROW, reviewers])
                .sends("POST /api/action pr-reviewers"),
        ]
    }

    fn bar() -> Vec<Scene> {
        vec![
            Scene::of("My PRs › Review now", Pane::List, Worlds::asking_mine)
                .after(&[ROW])
                .sends("POST /api/action review-mine")
                .asks(Target::label("Review once")),
            Scene::of("My PRs › Auto review", Pane::List, Worlds::asking_mine)
                .after(&[ROW, Target::role(Role::Button, "Automation")])
                .pressing(Target::role(Role::CheckBox, "Auto review"))
                .sends("POST /api/action pr-auto-review"),
            Scene::of("My PRs › Go first", Pane::List, || {
                Worlds::going("review-mine", "Go first")
            })
            .after(&[ROW])
            .sends("POST /api/action review-mine"),
            Scene::of("My PRs › Resume", Pane::List, Worlds::stopped_pr)
                .after(&[ROW])
                .sends("POST /api/action pr-resume"),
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
                .typing("What", "which orders count as gifts?")
                .sends("POST /api/waits/set"),
            Scene::of(
                "My PRs › Stop the ticket's session",
                Pane::List,
                Worlds::stoppable,
            )
            .after(&[ROW])
            .sends("POST /api/tickets/stop")
            .asks(Target::last("Stop")),
            Scene::of("My PRs › Claim", Pane::List, Worlds::claimed)
                .after(&[ROW])
                .sends("POST /api/tickets/unclaim")
                .asks(Target::last("Claim")),
            Scene::of("My PRs › Stages", Pane::List, Worlds::prs)
                .after(&[ROW])
                .sends("GET /api/stages"),
            Scene::of("My PRs › What it did", Pane::List, Worlds::reviewed)
                .after(&[ROW])
                .sends("GET /api/did?repo=api&pr=221"),
            Scene::of("My PRs › Open Detail for api#221", Pane::List, Worlds::prs).shows("Stages"),
            Scene::of(
                "My PRs › Running the upload tests",
                Pane::List,
                Worlds::live_fix,
            )
            .after(&[ROW])
            .sends("GET /api/sessions/screen"),
            Scene::of("My PRs › on it · 6 min", Pane::List, Worlds::live_fix)
                .after(&[ROW])
                .sends("GET /api/sessions/screen"),
        ]
    }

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
            Scene::of("My PRs › Mark done", Pane::List, Worlds::handed_change)
                .after(&[ROW, CHANGE])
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
            Scene::of("My PRs › Mark met", Pane::List, Worlds::conditioned)
                .after(&[ROW, HELD])
                .sends("POST /api/waits/met"),
            Scene::of("My PRs › Run in Chat", Pane::List, Worlds::conditioned)
                .after(&[ROW, HELD])
                .sends("POST /api/chat/open"),
        ]
    }

    fn history() -> Vec<Scene> {
        vec![
            Scene::of("My PRs › History", Pane::List, Worlds::history).sends("GET /api/history"),
            Scene::of("My PRs › Sprint 23", Pane::List, Worlds::history)
                .after(&[Target::label("History")])
                .hides("KIT-140 Export job retries"),
            Scene::of(
                "My PRs › KIT-140 Export job retries",
                Pane::List,
                Worlds::history,
            )
            .after(&[Target::label("History")])
            .shows("KIT-143 ↗"),
            Scene::of("My PRs › KIT-143 ↗", Pane::List, Worlds::history)
                .after(&[
                    Target::label("History"),
                    Target::label("KIT-140 Export job retries"),
                ])
                .opens("https://jira.example/browse/KIT-143"),
            Scene::of("My PRs › harbor #214 ↗", Pane::List, Worlds::history)
                .after(&[
                    Target::label("History"),
                    Target::label("KIT-140 Export job retries"),
                ])
                .opens("https://github.com/acme/harbor/pull/214"),
        ]
    }
}
