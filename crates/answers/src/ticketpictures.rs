#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TicketPicture {
    pub id: String,
    pub name: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PictureSize {
    Thumb,
    Full,
}

impl PictureSize {
    pub const THUMB_WIDTH: u32 = 480;
    pub const THUMB_HEIGHT: u32 = 240;
}
