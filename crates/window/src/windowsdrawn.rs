use crate::keys::Act;
use crate::search::Found;

#[derive(Default)]
pub struct WindowsDrawn {
    pub added: Option<String>,
    pub found: Option<Found>,
    pub acts: Vec<Act>,
    pub doubled: bool,
}
