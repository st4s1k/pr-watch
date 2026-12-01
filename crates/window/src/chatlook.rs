#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChatLook {
    Viewed,
    Behind,
    Hidden,
}

impl ChatLook {
    pub fn of(picked: bool, shown: bool) -> Self {
        match (picked, shown) {
            (true, true) => ChatLook::Viewed,
            (true, false) => ChatLook::Hidden,
            (false, _) => ChatLook::Behind,
        }
    }

    pub fn every(self) -> Option<f64> {
        match self {
            ChatLook::Viewed => Some(3.0),
            ChatLook::Behind => Some(30.0),
            ChatLook::Hidden => None,
        }
    }
}
