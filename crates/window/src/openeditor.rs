use crate::toolparts::{self, Answer};
use eframe::egui::Ui;
use prw_ui::theme;

pub trait Editor: PartialEq + Clone {
    const KIND: &'static str;

    fn was(&self) -> &str;
}

struct Edited<E> {
    opened: E,
    now: E,
}

impl<E: Editor> Edited<E> {
    fn of(editor: E) -> Self {
        Edited {
            opened: editor.clone(),
            now: editor,
        }
    }

    fn changed(&self) -> bool {
        self.now != self.opened
    }

    fn question(&self) -> String {
        match self.now.was() {
            "" => format!("Your new {} is not saved.", E::KIND),
            name => format!("Your changes to {name} are not saved."),
        }
    }
}

struct Wanted<W> {
    press: W,
    brought_into_view: bool,
}

pub struct OpenEditor<E, W> {
    edited: Option<Edited<E>>,
    wanted: Option<Wanted<W>>,
}

impl<E, W> Default for OpenEditor<E, W> {
    fn default() -> Self {
        OpenEditor {
            edited: None,
            wanted: None,
        }
    }
}

impl<E: Editor, W> OpenEditor<E, W> {
    pub fn open(&mut self, editor: E) {
        self.edited = Some(Edited::of(editor));
        self.wanted = None;
    }

    pub fn close(&mut self) {
        self.edited = None;
        self.wanted = None;
    }

    pub fn is_open(&self) -> bool {
        self.edited.is_some()
    }

    pub fn is_asking(&self) -> bool {
        self.wanted.is_some()
    }

    pub fn now(&self) -> Option<&E> {
        self.edited.as_ref().map(|edited| &edited.now)
    }

    pub fn now_mut(&mut self) -> Option<&mut E> {
        self.edited.as_mut().map(|edited| &mut edited.now)
    }

    pub fn keep(&mut self, now: E) {
        if let Some(edited) = &mut self.edited {
            edited.now = now;
        }
    }

    pub fn free_for(&mut self, press: W) -> Option<W> {
        if !self.edited.as_ref().is_some_and(Edited::changed) {
            self.wanted = None;
            return Some(press);
        }
        self.wanted = Some(Wanted {
            press,
            brought_into_view: false,
        });
        None
    }

    pub fn ask(&mut self, ui: &mut Ui) -> Option<W> {
        let question = self.edited.as_ref()?.question();
        let wanted = self.wanted.as_mut()?;
        let drawn = ui.scope(|ui| {
            ui.add_space(theme::ROW_GAP);
            toolparts::confirm(ui, &question, "Discard them")
        });
        if !std::mem::replace(&mut wanted.brought_into_view, true) {
            drawn.response.scroll_to_me(None);
        }
        match drawn.inner {
            Answer::Yes => {
                self.edited = None;
                self.wanted.take().map(|wanted| wanted.press)
            }
            Answer::No => {
                self.wanted = None;
                None
            }
            Answer::Waiting => None,
        }
    }
}
