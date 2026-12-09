use eframe::egui::{Context, Id, Modal, RichText};
use prw_ui::dialogfoot::{Foot, Press, Pressed};
use prw_ui::theme::{self, semibold};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub title: String,
    pub text: String,
}

impl Refusal {
    pub fn of(bundle: &Path, program: &Path) -> Option<Refusal> {
        let path = bundle.to_string_lossy();
        if path.contains("/AppTranslocation/") || path.starts_with("/Volumes/") {
            return Some(Refusal {
                title: "Move PR Watch to Applications first".into(),
                text: "Drag PR Watch from the disk image to the Applications folder, then open it from there."
                    .into(),
            });
        }
        if !program.is_file() {
            return Some(Refusal {
                title: "PR Watch cannot find its program".into(),
                text: "bin/ticket-workflow is missing from this copy. Download PR Watch again, then open it."
                    .into(),
            });
        }
        None
    }

    pub fn show(&self, ctx: &Context) -> bool {
        let modal = Modal::new(Id::unique("prw-refusal")).show(ctx, |ui| {
            let t = theme::tokens(ui.ctx());
            ui.set_max_width(theme::ASK_WIDTH);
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
