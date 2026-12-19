#[derive(Default)]
pub struct Shown {
    was: bool,
}

impl Shown {
    pub fn just_opened(&mut self, shown: bool) -> bool {
        let opened = shown && !self.was;
        self.was = shown;
        opened
    }
}
