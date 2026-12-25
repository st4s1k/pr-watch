use super::scene::{Scene, Target};
use super::worlds::Worlds;
use prw_window::helplinks::HelpLinks;
use prw_window::pane::Pane;

pub struct PaneScenes;

impl PaneScenes {
    pub fn all() -> Vec<Scene> {
        vec![
            Scene::of("Errors › Acknowledge all", Pane::Errors, Worlds::prs)
                .sends("POST /api/errors/acknowledge"),
            Scene::of(
                "Errors › Acknowledge: GitHub rejected the token",
                Pane::Errors,
                Worlds::prs,
            )
            .sends("POST /api/errors/acknowledge"),
            Scene::of("Errors › Logs folder", Pane::Errors, Worlds::prs)
                .sends("POST /api/action reveal-logs"),
            Scene::of("Errors › Support bundle", Pane::Errors, Worlds::prs)
                .sends("POST /api/action support-bundle"),
            Scene::of("Errors › Report a bug", Pane::Errors, Worlds::prs)
                .opens(HelpLinks::current_bug_report_url().leak()),
            Scene::of("Errors › Check again", Pane::Errors, Worlds::prs)
                .sends("GET /api/health?fresh=1"),
            Scene::of("Errors › Sign in…", Pane::Errors, Worlds::health_sign_in)
                .sends("POST /api/settings/sign-in"),
            Scene::of(
                "Icon bar › Sessions: 3 live sessions, 1 rogue",
                Pane::List,
                Worlds::prs,
            )
            .pressing(Target::label("Sessions: 3 live sessions, 1 rogue"))
            .shows("Refresh Sessions"),
            Scene::of("Icon bar › Repos", Pane::List, Worlds::prs).shows("All repos"),
            Scene::of("Repos › Close Repos", Pane::Sidebar, Worlds::prs).hides("All repos"),
            Scene::of("Sidebar › web", Pane::Sidebar, Worlds::prs).hides("Retry upload on timeout"),
            Scene::of("Icon bar › Hide labels", Pane::List, Worlds::prs)
                .after(&[Target::label("Show labels")])
                .shows("Show labels"),
            Scene::of("Icon bar › Errors: 2 open", Pane::List, Worlds::prs)
                .pressing(Target::label("Errors: 2 open"))
                .shows("Acknowledge all"),
            Scene::of("Logs › Show older", Pane::Logs, Worlds::prs).sends("GET /api/logs"),
            Scene::of("Logs › Show the file", Pane::Logs, Worlds::prs)
                .sends("POST /api/action reveal-log"),
            Scene::of("Activity › Older", Pane::Activity, Worlds::prs)
                .pressing(Target::last("Older"))
                .sends("GET /api/activity"),
            Scene::of("Activity › Kind", Pane::Activity, Worlds::prs)
                .after(&[Target::role(eframe::egui::Role::ComboBox, "Kind")])
                .pressing(Target::label("Settings changed (25)"))
                .sends("GET /api/activity"),
            Scene::of("Activity › Undo", Pane::Activity, Worlds::activity_learned)
                .sends("POST /api/activity/learned/undo"),
            Scene::of(
                "Activity › Move to Every repo",
                Pane::Activity,
                Worlds::activity_learned,
            )
            .sends("POST /api/activity/learned/promote"),
            Scene::of(
                "Activity › Dismiss",
                Pane::Activity,
                Worlds::activity_learned,
            )
            .sends("POST /api/activity/learned/promote"),
            Scene::of("Icon bar › Usage", Pane::List, Worlds::prs).shows("PR Watch may use"),
            Scene::of("Usage › Read my plan's usage", Pane::Usage, Worlds::prs)
                .sends("POST /api/settings/set usage.read"),
            Scene::of("Usage › Refresh Usage", Pane::Usage, Worlds::prs).sends("GET /api/usage"),
            Scene::of("Usage › PR Watch may use", Pane::Usage, Worlds::prs)
                .after(&[Target::role(
                    eframe::egui::Role::ComboBox,
                    "PR Watch may use",
                )])
                .pressing(Target::label("Workdays"))
                .sends("POST /api/settings/set usage.mode"),
            Scene::of("Usage › Follow the week's line", Pane::Usage, Worlds::prs)
                .sends("POST /api/settings/set usage.follow_line"),
            Scene::of("Usage › Resume", Pane::Usage, Worlds::prs)
                .pressing(Target::role(eframe::egui::Role::CheckBox, "Resume"))
                .sends("POST /api/settings/set usage.resume"),
            Scene::of("Usage › Stop PR Watch at, week", Pane::Usage, Worlds::prs)
                .after(&[Target::role(
                    eframe::egui::Role::ComboBox,
                    "Stop PR Watch at, week",
                )])
                .pressing(Target::label("80 %"))
                .sends("POST /api/settings/set usage.stop_week"),
            Scene::of("Sessions › Refresh Sessions", Pane::Sessions, Worlds::prs)
                .sends("GET /api/sessions"),
            Scene::of("PR reviews › Clear all", Pane::Reviews, Worlds::prs)
                .sends("POST /api/merged/clear"),
            Scene::of(
                "PR reviews › Remove web#75 from this page",
                Pane::Reviews,
                Worlds::prs,
            )
            .hovering(Target::label("Keep the cart across sign-in"))
            .sends("POST /api/merged/remove"),
            Scene::of("PR reviews › Delete branch", Pane::Reviews, Worlds::prs)
                .hovering(Target::label("Bump the client"))
                .sends("POST /api/merged/branch")
                .asks(Target::last("Delete branch")),
            Scene::of(
                "PR reviews › Delete merged branches…",
                Pane::Reviews,
                Worlds::prs,
            )
            .sends("POST /api/merged/branches")
            .asks(Target::last("Delete 3 branches")),
            Scene::of("My PRs › Press Reload", Pane::List, Worlds::prs)
                .sends("POST /api/merged/hand"),
            Scene::of("Icon bar › Terminal", Pane::List, Worlds::prs).shows("New terminal"),
            Scene::of("Terminal › Clear the screen", Pane::Terminal, Worlds::prs).hides("ready $ "),
            Scene::of("Terminal › New terminal", Pane::Terminal, Worlds::prs).shows("Home (2)"),
            Scene::of("Terminal › New in folder", Pane::Terminal, Worlds::prs).shows("workspace"),
        ]
    }
}
