// The two reasons the app does not start: it runs from the disk image (or a quarantined copy), where an update could not replace
// it; or its program is missing from this copy. The window says which, with a Quit, and starts nothing.
use eframe::egui::{Context, Id, Modal, RichText};
use prw_ui::theme::{self, semibold};
use std::path::Path;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Refusal {
    pub title: String,
    pub text: String,
}

impl Refusal {
    /// Why the app at `bundle` must not start, with `program` (`bin/prw`) that it needs.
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
                text: "bin/prw is missing from this copy. Download PR Watch again, then open it."
                    .into(),
            });
        }
        None
    }

    /// Draws the question over the window; gives true when Quit is pressed.
    pub fn show(&self, ctx: &Context) -> bool {
        let modal = Modal::new(Id::unique("prw-refusal")).show(ctx, |ui| {
            let t = theme::tokens(ui.ctx());
            ui.set_max_width(theme::ASK_WIDTH);
            ui.label(RichText::new(&self.title).font(semibold(theme::HEADING)));
            ui.add_space(theme::ROW_GAP);
            ui.label(RichText::new(&self.text).color(t.muted));
            ui.add_space(theme::SECTION_GAP);
            ui.button("Quit").clicked()
        });
        modal.inner
    }
}
