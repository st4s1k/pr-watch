use eframe::egui::{Context, Id, RichText};
use prw_types::statedir::StateDirError;
use prw_ui::dialog::Dialog;
use prw_ui::dialogfoot::{Foot, Press, Pressed};
use prw_ui::theme::{self, semibold};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub title: String,
    pub text: String,
}

impl Refusal {
    pub fn of(bundle: &Path, review_bin: &Path, deliver_bin: &Path) -> Option<Refusal> {
        let path = bundle.to_string_lossy();
        if path.contains("/AppTranslocation/") || path.starts_with("/Volumes/") {
            return Some(Refusal {
                title: "Move PR Watch to Applications first".into(),
                text: "Drag PR Watch from the disk image to the Applications folder, then open it from there."
                    .into(),
            });
        }
        let missing = match (review_bin.is_file(), deliver_bin.is_file()) {
            (false, false) => Some("bin/pr-watch and bin/ticket-workflow"),
            (false, true) => Some("bin/pr-watch"),
            (true, false) => Some("bin/ticket-workflow"),
            (true, true) => None,
        };
        missing.map(|which| Refusal {
            title: "PR Watch cannot find its program".into(),
            text: format!(
                "{which} is missing from this copy. Download PR Watch again, then open it."
            ),
        })
    }

    pub fn no_database(why: &str) -> Refusal {
        Refusal {
            title: "PR Watch cannot open its database".into(),
            text: format!("{}. Nothing was changed.", why.trim_end_matches('.')),
        }
    }

    pub fn no_settings(why: &StateDirError) -> Refusal {
        Refusal {
            title: "PR Watch cannot find its settings".into(),
            text: match why {
                StateDirError::NotAConfigFile(_) => {
                    format!("{why}\nCorrect or remove PR_WATCH_CONFIG, then open PR Watch again.")
                }
                StateDirError::NoHome
                | StateDirError::FlagWithoutFolder
                | StateDirError::NoCurrentFolder(_) => why.to_string(),
            },
        }
    }

    pub fn show(&self, ctx: &Context) -> bool {
        let modal = Dialog::modal(ctx, Id::unique("prw-refusal")).show(ctx, |ui| {
            let t = theme::tokens(ui.ctx());
            ui.set_max_width(Dialog::max_width(ui, theme::ASK_WIDTH));
            ui.label(RichText::new(&self.title).font(semibold(theme::HEADING)));
            ui.add_space(theme::ROW_GAP);
            ui.label(RichText::new(&self.text).color(t.muted));
            ui.add_space(theme::SECTION_GAP);
            let foot = Foot {
                cancel: None,
                presses: &[Press::main("Quit")],
                first: false,
            };
            foot.show(ui) == Pressed::Press(0)
        });
        modal.inner
    }
}
