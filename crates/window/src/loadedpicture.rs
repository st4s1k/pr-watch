use crate::pictureerror::PictureError;
use eframe::egui::{load::Bytes, Context, ImageSource};
use image::ImageReader;
use std::cell::OnceCell;
use std::io::Cursor;

pub struct LoadedPicture {
    uri: String,
    bytes: Bytes,
    fits: OnceCell<Result<(), PictureError>>,
    held_by: OnceCell<Context>,
}

impl LoadedPicture {
    pub fn new(uri: &str, bytes: Vec<u8>) -> Self {
        let bytes = Bytes::from(bytes);
        Self {
            uri: format!("{uri}-{:p}", bytes.as_ptr()),
            bytes,
            fits: OnceCell::new(),
            held_by: OnceCell::new(),
        }
    }

    fn checked(&self, ctx: &Context) -> Result<(), PictureError> {
        let (width, height) = ImageReader::new(Cursor::new(self.bytes.as_ref()))
            .with_guessed_format()
            .map_err(|_| PictureError::Broken)?
            .into_dimensions()
            .map_err(|_| PictureError::Broken)?;
        let most = ctx.input(|input| input.max_texture_side);
        if usize::try_from(width.max(height)).is_ok_and(|side| side <= most) {
            Ok(())
        } else {
            Err(PictureError::TooLarge { width, height })
        }
    }

    pub fn source(&self, ctx: &Context) -> Result<ImageSource<'static>, PictureError> {
        self.fits.get_or_init(|| self.checked(ctx)).clone()?;
        self.held_by.get_or_init(|| ctx.clone());
        Ok(ImageSource::Bytes {
            uri: self.uri.clone().into(),
            bytes: self.bytes.clone(),
        })
    }
}

impl Drop for LoadedPicture {
    fn drop(&mut self) {
        if let Some(ctx) = self.held_by.get() {
            ctx.forget_image(&self.uri);
        }
    }
}
