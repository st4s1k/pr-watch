use crate::adfpart::AdfPicture;
use crate::loadedpicture::LoadedPicture;
use crate::picturedialog::PictureDialog;
use crate::pictureerror::PictureError;
use crate::picturegrid::{Chip, PictureGrid, Tile};
use crate::prw::Prw;
use crate::reading::Reading;
use crate::ticketfiles::{Found, TicketFiles};
use eframe::egui::{load::TexturePoll, Context, Image, ImageSource, Ui};
use prw_answers::ticketpictures::{PictureSize, TicketPicture};
use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::Receiver;

const AT_ONCE: usize = 4;

const NO_NAME: &str = "no name";
const NO_NAME_TIP: &str = "No filename in Jira. Open the ticket in Jira to see it.";
const NOT_DRAWN: &str =
    "PR Watch shows png, jpg, webp and gif pictures only. Open the ticket in Jira to see it.";

enum SmallCopy {
    Waits,
    Got(LoadedPicture),
    Failed(String),
}

enum Wanted {
    List(String),
    Picture(String, PictureSize),
}

enum Asked {
    List(Receiver<Result<Vec<TicketPicture>, String>>),
    Picture(String, PictureSize, Receiver<Result<Vec<u8>, String>>),
}

enum Entry {
    Tile(Tile),
    Chip(Chip),
}

struct Full {
    id: String,
    loaded: Option<LoadedPicture>,
}

#[derive(Default)]
pub struct TicketPictures {
    files: TicketFiles,
    small: HashMap<String, SmallCopy>,
    waiting: VecDeque<Wanted>,
    asked: Vec<Asked>,
    full: Option<Full>,
    no_full: HashMap<String, PictureError>,
    pub picture: Option<PictureDialog>,
}

impl TicketPictures {
    pub fn text_changed(&mut self) {
        self.files.text_changed();
    }

    pub fn poll(&mut self, prw: &dyn Prw) {
        for asked in std::mem::take(&mut self.asked) {
            self.land(asked);
        }
        while self.asked.len() < AT_ONCE {
            let Some(wanted) = self.waiting.pop_front() else {
                break;
            };
            self.asked.push(match wanted {
                Wanted::List(key) => Asked::List(prw.ticket_pictures(key)),
                Wanted::Picture(id, size) => {
                    Asked::Picture(id.clone(), size, prw.ticket_picture(id, size))
                }
            });
        }
    }

    fn land(&mut self, asked: Asked) {
        match asked {
            Asked::List(receiver) => match Reading::recv(&receiver, "Reading the pictures") {
                Some(answer) => self.files.land(answer),
                None => self.asked.push(Asked::List(receiver)),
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
                let copy = match result {
                    Ok(bytes) => SmallCopy::Got(LoadedPicture::new(&uri, bytes)),
                    Err(why) => SmallCopy::Failed(why),
                };
                self.small.insert(id, copy);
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

    pub fn show_group(&mut self, ui: &mut Ui, key: &str, pictures: &[AdfPicture]) {
        let mut tiles = Vec::new();
        let mut chips = Vec::new();
        for picture in pictures {
            match self.entry(ui, key, picture) {
                Entry::Tile(tile) => tiles.push(tile),
                Entry::Chip(chip) => chips.push(chip),
            }
        }
        let action = PictureGrid::show(ui, &tiles, &chips);
        for id in action.ask {
            if !self.small.contains_key(&id) {
                self.small.insert(id.clone(), SmallCopy::Waits);
                self.waiting
                    .push_back(Wanted::Picture(id, PictureSize::Thumb));
                ui.ctx().request_repaint();
            }
        }
        if let Some(open) = action.open {
            self.open(ui.ctx(), open.id, &open.name, open.source);
        }
        if !self.asked.is_empty() || !self.waiting.is_empty() {
            ui.ctx().request_repaint();
        }
    }

    fn entry(&mut self, ui: &Ui, key: &str, picture: &AdfPicture) -> Entry {
        let name = picture.name.as_str();
        let id = picture.id.as_str();
        if name.is_empty() && id.is_empty() {
            return Entry::Chip(Chip::Unsupported {
                name: NO_NAME.into(),
                tip: NO_NAME_TIP.into(),
            });
        }
        if !name.is_empty() && !PictureDialog::draws(name) {
            return Entry::Chip(Chip::Unsupported {
                name: name.into(),
                tip: NOT_DRAWN.into(),
            });
        }
        let one = match self.files.find(name, id) {
            Found::One(one) => one,
            Found::Asks => {
                self.waiting.push_back(Wanted::List(key.to_string()));
                ui.ctx().request_repaint();
                return Entry::Tile(Tile::Loading {
                    name: Self::display_name(name),
                });
            }
            Found::Reads => {
                return Entry::Tile(Tile::Loading {
                    name: Self::display_name(name),
                });
            }
            Found::Not(why) => {
                if name.is_empty() && why == TicketFiles::NOT_FOUND {
                    return Entry::Chip(Chip::Unsupported {
                        name: NO_NAME.into(),
                        tip: NO_NAME_TIP.into(),
                    });
                }
                return Entry::Chip(Chip::Failed {
                    name: Self::display_name(name),
                    why: why.into(),
                });
            }
        };
        let shown_name = if name.is_empty() {
            one.name.as_str()
        } else {
            name
        };
        if !PictureDialog::draws(shown_name) {
            return Entry::Chip(Chip::Unsupported {
                name: shown_name.into(),
                tip: NOT_DRAWN.into(),
            });
        }
        match self.small.get(&one.id) {
            None => Entry::Tile(Tile::Unasked {
                id: one.id.clone(),
                name: shown_name.into(),
            }),
            Some(SmallCopy::Waits) => Entry::Tile(Tile::Loading {
                name: shown_name.into(),
            }),
            Some(SmallCopy::Failed(why)) => Entry::Chip(Chip::Failed {
                name: shown_name.into(),
                why: why.clone(),
            }),
            Some(SmallCopy::Got(small)) => match Self::drawn(ui.ctx(), small) {
                Ok(Some(source)) => Entry::Tile(Tile::Loaded {
                    id: one.id.clone(),
                    name: shown_name.into(),
                    source,
                }),
                Ok(None) => Entry::Tile(Tile::Loading {
                    name: shown_name.into(),
                }),
                Err(why) => Entry::Chip(Chip::Failed {
                    name: shown_name.into(),
                    why: why.to_string(),
                }),
            },
        }
    }

    fn display_name(name: &str) -> String {
        if name.is_empty() {
            NO_NAME.into()
        } else {
            name.into()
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
        if !self.asked.is_empty() || !self.waiting.is_empty() {
            ctx.request_repaint();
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
