#[derive(Clone, Debug, thiserror::Error)]
pub enum PictureError {
    #[error("{0}")]
    Unread(String),
    #[error("The picture is too large to show here: {width} x {height} pixels.")]
    TooLarge { width: u32, height: u32 },
    #[error("This picture can't be shown.")]
    Broken,
}
