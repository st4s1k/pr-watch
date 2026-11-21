// What the window asks of `prw`: the one door to it. The window works nothing out itself; a call here reads a pane's
// JSON from `prw serve` or presses a button of the page (Check now).
use crate::myprs::MyPrs;
use std::sync::mpsc::Receiver;

pub trait Prw {
    /// Runs a check of everything now, as the page's Check now does. The receiver gets the answer's words, once: what
    /// `prw run` says, or why it could not.
    fn check_now(&self) -> Receiver<String>;

    /// Reads `/api/my-prs` from `prw serve`: the My PRs band and its optional offline cover, or why the read failed.
    fn my_prs(&self) -> Receiver<Result<MyPrs, String>>;
}
