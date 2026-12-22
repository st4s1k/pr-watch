use super::scene::{Scene, Target};
use super::scenes_panel::PanelScenes;
use super::worlds::Worlds;
use crate::common::fixed::Fixed;
use eframe::egui::Role;
use prw_window::pane::Pane;
use prw_window::panel::{
    BannerButton, PanelAnswer, PanelBack, PanelBanner, PanelPauseNote, PanelProviderNote, PanelTone,
};
use prw_window::updateline::Note;
use prw_window::welcome::Welcome;
use prw_window::whatsnew::WhatsNew;

pub struct BarScenes;

impl BarScenes {
    fn over(change: fn(&mut PanelAnswer)) -> Fixed {
        let mut fixed = PanelScenes::working_day();
        change(fixed.panel.as_mut().expect("the panel world has an answer"));
        fixed
    }

    fn pause_note(answer: &mut PanelAnswer) {
        answer.pause_note = Some(PanelPauseNote {
            text: "Pause is now Manual: press Check now, or pick 5 min to check by itself again."
                .into(),
            back: Some(PanelBack {
                seconds: 300,
                text: "Back to 5 min".into(),
            }),
        });
    }

    fn provider_note(answer: &mut PanelAnswer) {
        answer.provider_note = Some(PanelProviderNote {
            text: "Antigravity is signed in too. New sessions still run on Claude Code.".into(),
        });
    }

    fn plus_migration(answer: &mut PanelAnswer) {
        answer.plus_migration = Some(true);
    }

    fn banner(answer: &mut PanelAnswer, button: BannerButton) {
        answer.banner = Some(PanelBanner {
            text: "The watcher runs from another copy, with its settings, not this copy.".into(),
            detail: String::new(),
            tone: PanelTone::Amber,
            button,
        });
    }

    fn updated() -> Fixed {
        let mut fixed = Self::over(|_| {});
        fixed.welcome = Some(Welcome::default());
        fixed.news = Some(WhatsNew {
            ok: true,
            entries: vec![Note {
                title: "v1.4.0 · 2026-01-02".into(),
                ..Note::default()
            }],
            ..WhatsNew::default()
        });
        fixed
    }

    pub fn all() -> Vec<Scene> {
        vec![
            Scene::of("Top bar › Check now", Pane::List, Worlds::prs).sends("POST /api/action run"),
            Scene::of("Top bar › Settings", Pane::List, Worlds::prs).shows("AI provider"),
            Scene::of("Top bar › Update now", Pane::List, Worlds::update_button)
                .after(&[Target::label("Update")])
                .sends("POST /api/update"),
            Scene::of("Top bar › Shut down", Pane::List, || Self::over(|_| {}))
                .sends("POST /api/action shutdown")
                .asks(Target::last("Shut down")),
            Scene::of("Top bar › Power on", Pane::List, PanelScenes::shut_down)
                .sends("POST /api/action power-on"),
            Scene::of("Top bar › Every", Pane::List, || Self::over(|_| {}))
                .after(&[Target::role(Role::ComboBox, "Every")])
                .pressing(Target::label("5 min"))
                .sends("POST /api/action interval"),
            Scene::of("Top bar › Working hours", Pane::List, || {
                Self::over(|_| {})
            })
            .after(&[Target::role(Role::ComboBox, "Every")])
            .pressing(Target::role(Role::CheckBox, "Working hours"))
            .sends("POST /api/action hours"),
            Scene::of("Top bar › Check steps", Pane::List, || {
                Self::over(|answer| answer.state.at = None)
            })
            .pressing(Target::label("2 min ago"))
            .shows("Check steps"),
            Scene::of("Top bar › Notifications", Pane::List, || {
                Self::over(|_| {})
            })
            .sends("POST /api/action notify-off"),
            Scene::of("Top bar › Theme", Pane::List, Worlds::appearance)
                .after(&[Target::label("Theme")])
                .pressing(Target::label("Darcula"))
                .sends("POST /api/ui"),
            Scene::of("Top bar › Status", Pane::List, || {
                Worlds::prs()
                    .answering("/api/errors", r#"{"summary":{"open":0},"errors":[]}"#)
                    .answering(
                        "/api/sessions",
                        r#"{"rows":[],"page":1,"pages":1,"total":0,"live":0,"rogue":0}"#,
                    )
            })
            .shows("Nothing needs a look"),
            Scene::of("Top bar › Load", Pane::List, Worlds::prs).shows("Mac load"),
            Scene::of("Status bar › What's new", Pane::List, || {
                Self::over(|_| {})
            })
            .shows("The window stays in the menu bar"),
            Scene::of(
                "Status bar › Don't show this after updates",
                Pane::List,
                Self::updated,
            )
            .after(&[Target::label("Don't show this after updates")])
            .pressing(Target::label("Close"))
            .sends("POST /api/settings/set update_show_whats_new"),
            Scene::of("Status bar › Close the failure", Pane::List, Worlds::prs)
                .after(&[Target::label("Check now")])
                .hides("Close the failure"),
            Scene::of("Top bar › Got it", Pane::List, || {
                Self::over(Self::pause_note)
            })
            .sends("POST /api/action pause-note-seen"),
            Scene::of("Top bar › Back to 5 min", Pane::List, || {
                Self::over(Self::pause_note)
            })
            .sends("POST /api/action interval"),
            Scene::of("Top bar › Run it from here", Pane::List, || {
                Self::over(|answer| Self::banner(answer, BannerButton::Take))
            })
            .sends("POST /api/action take-watcher"),
            Scene::of("Top bar › Open Settings", Pane::List, || {
                Self::over(|answer| Self::banner(answer, BannerButton::Settings))
            })
            .shows("AI provider"),
            Scene::of("Top bar › Got it, provider note", Pane::List, || {
                Self::over(Self::provider_note)
            })
            .pressing(Target::label("Got it"))
            .sends("POST /api/action provider-note-seen"),
            Scene::of("Top bar › AI provider settings", Pane::List, || {
                Self::over(Self::provider_note)
            })
            .sends("POST /api/action provider-note-seen"),
            Scene::of("Top bar › Install PR Watch Plus", Pane::List, || {
                Self::over(Self::plus_migration)
            })
            .sends("POST /api/update/plus"),
            Scene::of("Top bar › Keep reviews only", Pane::List, || {
                Self::over(Self::plus_migration)
            })
            .sends("POST /api/action migration-plus-dismiss"),
            Scene::of("Settings › Check for updates", Pane::Settings, Worlds::prs)
                .after(&[Target::label("General")])
                .sends("POST /api/update/check"),
        ]
    }
}
