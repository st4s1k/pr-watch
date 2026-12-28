#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Credits {
    #[default]
    Off,
    On,
}

impl Credits {
    pub fn from_bool(allow: bool) -> Self {
        if allow {
            Self::On
        } else {
            Self::Off
        }
    }

    pub fn is_on(self) -> bool {
        self == Self::On
    }
}
