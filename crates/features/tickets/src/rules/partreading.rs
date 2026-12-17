pub struct Hand {
    pub kept_note: bool,
    pub left: bool,
    pub step_done: bool,
}

pub struct Ended {
    pub done: bool,
    pub finished: bool,
    pub noted: bool,
}

pub struct PartReading {
    pub mine: bool,
    pub reopened: bool,
    pub handed: bool,
    pub hand: Hand,
    pub ended: Ended,
}

impl PartReading {
    pub fn by_hand(&self) -> bool {
        let hand = &self.hand;
        self.mine && (hand.kept_note || (hand.left && !hand.step_done))
    }

    pub fn over(&self) -> bool {
        let ended = &self.ended;
        let ends = ended.done || ended.finished || ended.noted || self.hand.step_done;
        !self.reopened && (self.handed || (!self.by_hand() && ends))
    }
}

#[cfg(test)]
#[path = "tests/partreading.rs"]
mod tests;
