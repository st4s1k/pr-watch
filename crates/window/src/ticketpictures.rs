use crate::adfpart::AdfPicture;
use crate::loadedpicture::LoadedPicture;
use crate::picturedialog::PictureDialog;
use crate::pictureerror::PictureError;
use crate::prw::Prw;
use crate::reading::Reading;
use eframe::egui::{load::TexturePoll, Context, Image, ImageSource, RichText, Sense, Ui};
use prw_answers::ticketpictures::{PictureSize, TicketPicture};
use prw_ui::theme;
use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::Receiver;

const AT_ONCE: usize = 4;

const NO_NAME: &str = "File: no name, see it in Jira";
const NOT_DRAWN: &str =
    "PR Watch shows png and jpg pictures only. Open the ticket in Jira to see it.";
const NOT_ONE: &str = "Jira has no single file with this name on the ticket.";
const READING: &str = "Reading Jira\u{2026}";

enum Read<T> {
    Waits,
    Got(T),
    Failed(String),
}

impl<T> Read<T> {
    fn of<U>(result: Result<U, String>, got: impl FnOnce(U) -> T) -> Self {
        result.map_or_else(Read::Failed, |value| Read::Got(got(value)))
    }
}

enum Wanted {
    List(String),
    Picture(String, PictureSize),
}

enum Asked {
    List(String, Receiver<Result<Vec<TicketPicture>, String>>),
    Picture(String, PictureSize, Receiver<Result<Vec<u8>, String>>),
}

enum Look {
    Unasked(String),
    Reads,
    Small(String, ImageSource<'static>),
    Not(String),
}

struct Full {
    id: String,
    loaded: Option<LoadedPicture>,
}

#[derive(Default)]
pub struct TicketPictures {
    lists: HashMap<String, Read<Vec<TicketPicture>>>,
    small: HashMap<String, Read<LoadedPicture>>,
    waiting: VecDeque<Wanted>,
    asked: Vec<Asked>,
    full: Option<Full>,
    no_full: HashMap<String, PictureError>,
    pub picture: Option<PictureDialog>,
}

impl TicketPictures {
    pub fn poll(&mut self, prw: &dyn Prw) {
        for asked in std::mem::take(&mut self.asked) {
            self.land(asked);
        }
        while self.asked.len() < AT_ONCE {
            let Some(wanted) = self.waiting.pop_front() else {
                break;
            };
            self.asked.push(match wanted {
                Wanted::List(key) => Asked::List(key.clone(), prw.ticket_pictures(key)),
                Wanted::Picture(id, size) => {
                    Asked::Picture(id.clone(), size, prw.ticket_picture(id, size))
                }
            });
        }
    }

    fn land(&mut self, asked: Asked) {
        match asked {
            Asked::List(key, receiver) => match Reading::recv(&receiver, "Reading the pictures") {
                Some(result) => {
                    self.lists.insert(key, Read::of(result, |list| list));
                }
                None => self.asked.push(Asked::List(key, receiver)),
            },
            Asked::Picture(id, size, receiver) => {
                match Reading::recv(&receiver, "Reading the picture") {
                    Some(result) => self.keep(id, size, result),
                    None => self.asked.push(Asked::Picture(id, size, receiver)),
                }
            }
        }
    }

    fn keep(&mut self, id: String, size: PictureSize, result: Result<Vec<u8>, String>) {
        match size {
            PictureSize::Thumb => {
                let uri = format!("bytes://jira-picture-{id}-small");
                let read = Read::of(result, |bytes| LoadedPicture::new(&uri, bytes));
                self.small.insert(id, read);
            }
            PictureSize::Full => match result {
                Ok(bytes) => {
                    if let Some(full) = self.full.as_mut().filter(|full| full.id == id) {
                        let uri = format!("bytes://jira-picture-{id}-full");
                        full.loaded = Some(LoadedPicture::new(&uri, bytes));
                    }
                }
                Err(why) => {
                    self.no_full.insert(id, PictureError::Unread(why));
                }
            },
        }
    }

    pub fn show(&mut self, ui: &mut Ui, key: &str, picture: &AdfPicture) {
        let name = picture.name.as_str();
        if name.is_empty() {
            Self::line(ui, NO_NAME);
            return;
        }
        let words = format!("File: {name}");
        if !PictureDialog::draws(name) {
            Self::line(ui, &words).on_hover_text(NOT_DRAWN);
            return;
        }
        match self.look(ui, key, name) {
            Look::Small(id, source) => {
                if PictureDialog::thumb(ui, source.clone(), name) {
                    self.open(ui.ctx(), id, name, source);
                }
                Self::line(ui, &words);
            }
            Look::Not(why) => {
                Self::line(ui, &words).on_hover_text(why);
            }
            Look::Reads => {
                Self::place(ui, picture, &words);
            }
            Look::Unasked(id) => {
                if Self::place(ui, picture, &words) {
                    self.small.insert(id.clone(), Read::Waits);
                    self.waiting
                        .push_back(Wanted::Picture(id, PictureSize::Thumb));
                    ui.ctx().request_repaint();
                }
            }
        }
    }

    fn look(&mut self, ui: &Ui, key: &str, name: &str) -> Look {
        let list = match self.lists.get(key) {
            None => {
                self.lists.insert(key.to_string(), Read::Waits);
                self.waiting.push_back(Wanted::List(key.to_string()));
                ui.ctx().request_repaint();
                return Look::Reads;
            }
            Some(Read::Waits) => return Look::Reads,
            Some(Read::Failed(why)) => return Look::Not(why.clone()),
            Some(Read::Got(list)) => list,
        };
        let Some(one) = list.iter().find(|one| one.name == name) else {
            return Look::Not(NOT_ONE.into());
        };
        match self.small.get(&one.id) {
            None => Look::Unasked(one.id.clone()),
            Some(Read::Waits) => Look::Reads,
            Some(Read::Failed(why)) => Look::Not(why.clone()),
            Some(Read::Got(small)) => match Self::drawn(ui.ctx(), small) {
                Ok(Some(source)) => Look::Small(one.id.clone(), source),
                Ok(None) => Look::Reads,
                Err(why) => Look::Not(why.to_string()),
            },
        }
    }

    fn drawn(
        ctx: &Context,
        loaded: &LoadedPicture,
    ) -> Result<Option<ImageSource<'static>>, PictureError> {
        let source = loaded.source(ctx)?;
        match Image::new(source.clone()).load_for_size(ctx, ctx.content_rect().size()) {
            Ok(TexturePoll::Ready { .. }) => Ok(Some(source)),
            Ok(TexturePoll::Pending { .. }) => Ok(None),
            Err(_) => Err(PictureError::Broken),
        }
    }

    fn line(ui: &mut Ui, words: &str) -> eframe::egui::Response {
        let t = theme::tokens(ui.ctx());
        ui.label(RichText::new(words).color(t.muted))
    }

    fn place(ui: &mut Ui, picture: &AdfPicture, words: &str) -> bool {
        let kept = picture.size.map(|size| {
            let room = PictureDialog::thumb_size(ui, size);
            ui.allocate_exact_size(room, Sense::hover()).0
        });
        let line = Self::line(ui, words).on_hover_text(READING).rect;
        ui.is_rect_visible(kept.map_or(line, |kept| kept.union(line)))
    }

    fn open(&mut self, ctx: &Context, id: String, name: &str, source: ImageSource<'static>) {
        self.picture = Some(PictureDialog {
            name: name.to_string(),
            source,
        });
        let on_its_way = self
            .asked
            .iter()
            .any(|asked| matches!(asked, Asked::Picture(one, PictureSize::Full, _) if *one == id));
        if !on_its_way && !self.no_full.contains_key(&id) {
            self.waiting
                .push_front(Wanted::Picture(id.clone(), PictureSize::Full));
            ctx.request_repaint();
        }
        self.full = Some(Full { id, loaded: None });
    }

    pub fn dialog(&mut self, ctx: &Context) {
        let (Some(open), Some(full)) = (&mut self.picture, &mut self.full) else {
            return;
        };
        if let Some(loaded) = &full.loaded {
            match Self::drawn(ctx, loaded) {
                Ok(Some(source)) => open.source = source,
                Ok(None) => {}
                Err(why) => {
                    self.no_full.insert(full.id.clone(), why);
                    full.loaded = None;
                }
            }
        }
        let words = self
            .no_full
            .get(&full.id)
            .map(|why| format!("Small copy only. {why}"));
        PictureDialog::show_with(ctx, &mut self.picture, words.as_deref());
        if self.picture.is_none() {
            self.full = None;
            self.waiting
                .retain(|one| !matches!(one, Wanted::Picture(_, PictureSize::Full)));
        }
    }
}
