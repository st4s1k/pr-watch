use crate::codespan::{self, CodeJob};
use crate::theme;
use egui::{text::TextFormat, Color32, FontId, Response, TextWrapMode, Ui};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Piece {
    Text(String),
    Code(String),
    Bold(Vec<Piece>),
}

pub struct InlineText;

impl InlineText {
    pub fn draw(ui: &mut Ui, pieces: &[Piece], colour: Color32) -> Response {
        let regular = theme::regular(theme::BODY);
        let bold = theme::semibold(theme::BODY);
        let mut job = CodeJob::new(regular.clone(), theme::INLINE_CODE_SIZE);
        Self::append(ui, &mut job, pieces, [&regular, &bold], false, colour);
        codespan::label(ui, job.finish(), TextWrapMode::Wrap, false)
    }

    fn append(
        ui: &Ui,
        job: &mut CodeJob,
        pieces: &[Piece],
        fonts: [&FontId; 2],
        bold: bool,
        colour: Color32,
    ) {
        for piece in pieces {
            let font = fonts[usize::from(bold)].clone();
            match piece {
                Piece::Text(text) => {
                    job.plain(text, TextFormat::simple(font, colour));
                }
                Piece::Code(code) => {
                    job.code(ui, code, TextFormat::simple(font, colour));
                }
                Piece::Bold(inner) => Self::append(ui, job, inner, fonts, true, colour),
            }
        }
    }
}
