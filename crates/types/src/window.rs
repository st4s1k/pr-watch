#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Window {
    Shown,
    Hidden,
}

impl Window {
    pub fn word(self) -> &'static str {
        match self {
            Window::Shown => "shown",
            Window::Hidden => "hidden",
        }
    }

    pub fn from_word(word: &str) -> Option<Self> {
        match word {
            "shown" => Some(Window::Shown),
            "hidden" => Some(Window::Hidden),
            _ => None,
        }
    }
}
