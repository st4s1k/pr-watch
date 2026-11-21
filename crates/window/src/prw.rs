// What the window asks of `prw`: the one door to it. The window works nothing out itself; a call here is a button of the
// page pressed (Check now), and its answer comes back as words for the status bar.
use std::sync::mpsc::Receiver;

pub trait Prw {
    /// Runs a check of everything now, as the page's Check now does. The receiver gets the answer's words, once: what
    /// `prw run` says, or why it could not.
    fn check_now(&self) -> Receiver<String>;
}
