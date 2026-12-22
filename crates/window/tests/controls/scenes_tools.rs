use super::scene::{Scene, Target};
use super::worlds::Worlds;
use eframe::egui::Role;
use prw_window::pane::Pane;

const REPOS: Target = Target::label("Repos & rules");
const CLAUDE: Target = Target::label("AI provider");
const TICKETS: Target = Target::label("Tickets");
const ADVANCED: Target = Target::last("Advanced");

pub struct ToolScenes;

impl ToolScenes {
    pub fn all() -> Vec<Scene> {
        vec![
            Scene::of(
                "Settings › Auto review acme/api",
                Pane::Settings,
                Worlds::prs,
            )
            .after(&[REPOS])
            .sends("POST /api/settings/repos repo.set"),
            Scene::of(
                "Settings › Environments of acme/api",
                Pane::Settings,
                Worlds::prs,
            )
            .after(&[REPOS, Target::label("Details")])
            .typing(
                "Environments of acme/api",
                "dev | acme/deploys | shop/dev.yaml | tag: (\\S+)",
            )
            .pressing(Target::label("Hide details"))
            .sends("POST /api/settings/repos repo.set"),
            Scene::of("Settings › Discard them", Pane::Settings, Worlds::prs)
                .after(&[
                    REPOS,
                    Target::label("Groups & presets"),
                    Target::label("+ Add group"),
                ])
                .typing("Group name", "web")
                .pressing(Target::label("Edit"))
                .asks(Target::label("Discard them"))
                .shows("Remove ann"),
            Scene::of("Settings › Use", Pane::Settings, Worlds::prs)
                .after(&[REPOS, Target::label("Groups & presets")])
                .sends("POST /api/settings/repos preset.use"),
            Scene::of("Settings › + Add preset", Pane::Settings, Worlds::prs)
                .after(&[REPOS, Target::label("Groups & presets")])
                .sends("POST /api/settings/repos preset.open"),
            Scene::of("Settings › Duplicate", Pane::Settings, Worlds::prs)
                .after(&[REPOS, Target::label("Groups & presets")])
                .sends("POST /api/settings/repos preset.open"),
            Scene::of("Settings › Remove preset", Pane::Settings, Worlds::prs)
                .after(&[REPOS, Target::label("Groups & presets")])
                .pressing(Target::last("Remove"))
                .sends("POST /api/settings/repos preset.delete")
                .asks(Target::last("Remove for good")),
            Scene::of("Settings › + Add rule", Pane::Settings, Worlds::prs)
                .after(&[REPOS, Target::label("Rules")])
                .shows("Author of the new rule"),
            Scene::of("Settings › Fetch now", Pane::Settings, Worlds::prs)
                .after(&[REPOS, Target::label("Reference repos")])
                .sends("POST /api/settings/repos refs.fetch"),
            Scene::of("Settings › Remove decisions", Pane::Settings, Worlds::prs)
                .after(&[REPOS, Target::label("Reference repos")])
                .sends("POST /api/settings/repos refs.drop"),
            Scene::of("Settings › Pick from GitHub…", Pane::Settings, Worlds::prs)
                .after(&[REPOS, Target::label("Reference repos")])
                .pressing(Target::last("Pick from GitHub…"))
                .shows("Add reference"),
            Scene::of(
                "Settings › Add a reference: folder or Confluence page",
                Pane::Settings,
                Worlds::prs,
            )
            .after(&[REPOS, Target::label("Reference repos")])
            .typing(
                "Add a reference: folder or Confluence page",
                "~/work/contracts",
            )
            .pressing(Target::last("Add"))
            .sends("POST /api/settings/repos refs.add"),
            Scene::of("Settings › How it works", Pane::Settings, Worlds::prs)
                .after(&[CLAUDE, Target::label("Skills & hooks")])
                .sends("GET /api/settings/ai-provider/how?name=prw-pr-review"),
            Scene::of("Settings › Open SKILL.md", Pane::Settings, Worlds::prs)
                .after(&[
                    CLAUDE,
                    Target::label("Skills & hooks"),
                    Target::label("How it works"),
                ])
                .sends("POST /api/settings/ai-provider/reveal"),
            Scene::of("Settings › Add them for me", Pane::Settings, Worlds::prs)
                .after(&[CLAUDE, Target::label("Skills & hooks")])
                .sends("POST /api/settings/ai-provider/rules"),
            Scene::of("Settings › Add text", Pane::Settings, Worlds::prs)
                .after(&[CLAUDE])
                .shows("Save"),
            Scene::of("Settings › Remove", Pane::Settings, Worlds::prs)
                .after(&[CLAUDE])
                .sends("POST /api/tickets/instructions/remove")
                .asks(Target::last("Remove for good")),
            Scene::of(
                "Settings › Edit learned rules",
                Pane::Settings,
                Worlds::settings_learned,
            )
            .after(&[CLAUDE])
            .pressing(Target::last("Edit"))
            .shows("Save"),
            Scene::of(
                "Settings › Remove learned rules",
                Pane::Settings,
                Worlds::settings_learned,
            )
            .after(&[CLAUDE])
            .pressing(Target::last("Remove"))
            .sends("POST /api/tickets/instructions/learned/remove")
            .asks(Target::last("Remove for good")),
            Scene::of(
                "Settings › Skill for Start in my session",
                Pane::Settings,
                Worlds::prs,
            )
            .after(&[
                TICKETS,
                ADVANCED,
                Target::role(Role::ComboBox, "Skill for Start in my session"),
            ])
            .pressing(Target::label("None"))
            .sends("POST /api/tickets/instructions/mine"),
            Scene::of("Settings › Read again", Pane::Settings, Worlds::prs)
                .after(&[TICKETS, Target::label("Jira moves · 5 steps")])
                .sends("POST /api/tickets/jiramoves/read"),
            Scene::of("Settings › Undo last save", Pane::Settings, Worlds::prs)
                .sends("POST /api/config/rollback")
                .asks(Target::last("Undo these changes")),
            Scene::of("Settings › Search settings", Pane::Settings, Worlds::prs)
                .typed("retry")
                .sends("GET /api/settings/fields?find"),
        ]
    }
}
