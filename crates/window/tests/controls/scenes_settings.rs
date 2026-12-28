use super::scene::{Scene, Target};
use super::worlds::Worlds;
use eframe::egui::Role;
use prw_window::pane::Pane;

pub struct SettingsScenes;

impl SettingsScenes {
    fn switch(key: &'static str, section: &'static str, saves: &'static str) -> Scene {
        Scene::of(key, Pane::Settings, Worlds::prs)
            .after(&[Target::label(section)])
            .sends(saves)
    }

    fn switch_that_asks(key: &'static str, saves: &'static str) -> Scene {
        let mut scene = Self::switch(key, "My PRs", saves).asks(Target::last("Turn on"));
        scene.world = Box::new(Worlds::self_acting_off);
        scene
    }

    pub fn all() -> Vec<Scene> {
        vec![
            Self::switch(
                "Settings › Plan by itself",
                "Tickets",
                "POST /api/settings/set tickets.auto_plan",
            ),
            Self::switch(
                "Settings › Build by itself",
                "Tickets",
                "POST /api/settings/set tickets.auto_build",
            ),
            Self::switch(
                "Settings › Fully automatic",
                "Tickets",
                "POST /api/settings/set tickets.auto_full",
            ),
            Self::switch(
                "Settings › Private review",
                "My PRs",
                "POST /api/settings/set auto_review.mine.on",
            ),
            Self::switch(
                "Settings › Auto-fix",
                "My PRs",
                "POST /api/settings/set auto_fix.on",
            ),
            Self::switch(
                "Settings › Auto-push",
                "My PRs",
                "POST /api/settings/set auto_push.on",
            ),
            Self::switch_that_asks(
                "Settings › Auto-rebase",
                "POST /api/settings/set auto_rebase.on",
            ),
            Self::switch_that_asks(
                "Settings › Auto-merge",
                "POST /api/settings/set auto_merge.on",
            ),
            Self::switch(
                "Settings › Notifications",
                "General",
                "POST /api/settings/set notifications.on",
            )
            .pressing(Target::last("Notifications")),
            Self::switch(
                "Settings › Working hours",
                "General",
                "POST /api/settings/set working_hours.on",
            ),
            Self::switch(
                "Settings › Show What's new",
                "General",
                "POST /api/settings/set update_show_whats_new",
            )
            .after(&[Target::label("General"), Target::last("Advanced")]),
            Self::switch(
                "Settings › Auto review",
                "Reviews",
                "POST /api/settings/set auto_review.on",
            ),
            Scene::of(
                "Settings › Sessions run on",
                Pane::Settings,
                Worlds::both_providers,
            )
            .after(&[
                Target::label("AI provider"),
                Target::role(Role::ComboBox, "Sessions run on"),
            ])
            .pressing(Target::last("Antigravity"))
            .sends("POST /api/settings/set sessions.cli"),
            Scene::of(
                "Settings › When usage runs out, go on with the other provider",
                Pane::Settings,
                Worlds::both_providers,
            )
            .after(&[Target::label("AI provider")])
            .sends("POST /api/settings/set sessions.usage_fallback"),
            Scene::of(
                "Settings › Use Google AI credits when quota runs out",
                Pane::Settings,
                Worlds::both_providers,
            )
            .after(&[Target::label("AI provider")])
            .sends("POST /api/settings/set sessions.agy_use_credits"),
            Scene::of(
                "Settings › + Add rule, AI provider",
                Pane::Settings,
                Worlds::both_providers,
            )
            .after(&[
                Target::label("AI provider"),
                Target::role(Role::ComboBox, "+ Add rule"),
            ])
            .pressing(Target::label("Review"))
            .sends("POST /api/settings/set sessions.provider_rules"),
            Scene::of("Settings › Auto-pick", Pane::Settings, Worlds::prs)
                .after(&[Target::label("AI provider")])
                .sends("POST /api/settings/models/auto-pick"),
            Scene::of(
                "Settings › Sign in, Claude Code",
                Pane::Settings,
                Worlds::claude_signed_out,
            )
            .after(&[Target::label("AI provider")])
            .pressing(Target::label("Sign in"))
            .sends("POST /api/settings/sign-in"),
            Scene::of(
                "Settings › Sign in, Antigravity",
                Pane::Settings,
                Worlds::agy_signed_out,
            )
            .after(&[Target::label("AI provider")])
            .pressing(Target::label("Sign in"))
            .sends("POST /api/settings/sign-in"),
            Scene::of(
                "Settings › Send code",
                Pane::Settings,
                Worlds::claude_signing_in,
            )
            .after(&[Target::label("AI provider")])
            .typing("Paste the code", "abc-123")
            .sends("POST /api/settings/sign-in/code"),
            Scene::of(
                "Settings › Send Enter",
                Pane::Settings,
                Worlds::agy_signing_in_enter,
            )
            .after(&[Target::label("AI provider")])
            .sends("POST /api/settings/sign-in/code"),
            Scene::of(
                "Settings › Cancel",
                Pane::Settings,
                Worlds::claude_signing_in,
            )
            .after(&[Target::label("AI provider")])
            .sends("POST /api/settings/sign-in/cancel"),
            Scene::of("Settings › Save, GitHub token", Pane::Settings, Worlds::prs)
                .after(&[Target::label("Accounts")])
                .typing("Token", "ghp_test")
                .pressing(Target::label("Save"))
                .sends("POST /api/settings/github/token"),
            Scene::of(
                "Settings › Create a token ↗, GitHub",
                Pane::Settings,
                Worlds::prs,
            )
            .after(&[Target::label("Accounts")])
            .pressing(Target::label("Create a token ↗"))
            .opens("https://github.com/settings/tokens/new?scopes=repo,read:org,workflow&description=Ann%27s%20Mac"),
            Scene::of("Settings › Reviews", Pane::Settings, Worlds::prs)
                .shows("What a review may do"),
            Scene::of("Settings › Groups ›", Pane::Settings, Worlds::prs)
                .after(&[Target::label("My PRs"), Target::last("Advanced")])
                .shows("+ Add group"),
            Scene::of(
                "Settings › Add a repo to this group",
                Pane::Settings,
                Worlds::prs,
            )
            .after(&[
                Target::label("Repos & rules"),
                Target::label("Groups & presets"),
                Target::label("Edit"),
                Target::role(Role::ComboBox, "Add a repo to this group"),
            ])
            .pressing(Target::role(Role::Button, "acme/web"))
            .shows("Remove repo acme/web"),
            Scene::of("Settings › Uninstall", Pane::Settings, Worlds::prs)
                .pressing(Target::label("Uninstall PR Watch"))
                .asks(Target::last("Uninstall"))
                .sends("POST /api/setup/uninstall"),
            Scene::of(
                "Settings › Check GitHub access",
                Pane::Settings,
                Worlds::prs,
            )
            .after(&[Target::label("Accounts")])
            .sends("POST /api/settings/github/access"),
            Scene::of("Settings › Test", Pane::Settings, Worlds::prs)
                .after(&[Target::label("Accounts")])
                .typing("Site", "https://acme.atlassian.net")
                .typing("Work email", "octo@work.test")
                .typing("API token", "token")
                .sends("POST /api/settings/jira/test"),
            Scene::of("Settings › Save", Pane::Settings, Worlds::prs)
                .after(&[Target::label("Accounts")])
                .typing("Work email", "octo@work.test")
                .typing("API token", "token")
                .pressing(Target::last("Save"))
                .sends("POST /api/settings/jira/login"),
            Scene::of("Settings › Dark theme", Pane::Settings, Worlds::appearance)
                .after(&[
                    Target::label("General"),
                    Target::role(Role::ComboBox, "Dark theme"),
                ])
                .pressing(Target::label("Darcula"))
                .sends("POST /api/ui"),
            Scene::of(
                "Settings › Reduce animations",
                Pane::Settings,
                Worlds::appearance,
            )
            .after(&[Target::label("General")])
            .pressing(Target::role(Role::CheckBox, "Reduce animations"))
            .sends("POST /api/ui"),
            Scene::of("Settings › Chat tabs", Pane::Settings, Worlds::appearance)
                .after(&[Target::label("General")])
                .pressing(Target::role(Role::ComboBox, "Chat tabs"))
                .shows("Left"),
            Scene::of("Sidebar › Add repo", Pane::Sidebar, Worlds::prs)
                .after(&[Target::label("Add repo")])
                .pressing(Target::label("acme/web"))
                .sends("POST /api/repos/add"),
            Scene::of("Sidebar › Auto review, api", Pane::Sidebar, Worlds::prs)
                .sends("POST /api/action repo-auto-review-off"),
            Scene::of(
                "Welcome › Use Claude Code",
                Pane::Welcome,
                Worlds::welcome_pick_provider,
            )
            .sends("POST /api/settings/set sessions.cli"),
            Scene::of(
                "Welcome › Use Antigravity",
                Pane::Welcome,
                Worlds::welcome_pick_provider,
            )
            .sends("POST /api/settings/set sessions.cli"),
            Scene::of(
                "Welcome › Open Settings › AI provider",
                Pane::Welcome,
                Worlds::welcome_no_provider,
            )
            .shows("Your instructions"),
            Scene::of(
                "Welcome › Save, GitHub token",
                Pane::Welcome,
                Worlds::welcome_github_token,
            )
            .typing("Token", "ghp_test")
            .pressing(Target::label("Save"))
            .sends("POST /api/settings/github/token"),
            Scene::of(
                "Welcome › Create a token ↗, GitHub",
                Pane::Welcome,
                Worlds::welcome_github_token,
            )
            .pressing(Target::label("Create a token ↗"))
            .opens("https://github.com/settings/tokens/new"),
        ]
    }
}
