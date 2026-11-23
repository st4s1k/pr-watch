// What the app does around the window when `prw window --app` runs it as the PR Watch app: stop everything at Quit, say it
// leaves for an update's swap, keep a failure of its own in Errors, and move itself to the Trash. `prw` is the
// owner of each (it holds the dashboard server and its state folder); the window asks through this door, so a test hands it a fake.
use crate::systemerror::SystemError;
use std::sync::mpsc::Receiver;

pub trait Around: Send + Sync {
    /// `prw quit`, on a thread of its own: the watcher off (marked "quit", so the next start powers it on), the review sessions
    /// and the timer ended, the dashboard stopped. The receiver gets what it said when it is done.
    fn stop_everything(&self) -> Receiver<String>;

    /// Tells the dashboard this app leaves for an update's swap, with its window as it was: the dashboard opens the app again
    /// once this one has gone. Waits for the answer a moment.
    fn leaving(&self, shown: bool);

    /// A failure of the app's own goes to Errors (`prw report`) and to the dashboard's log.
    fn report(&self, message: &str, detail: &str);

    /// An uninstall ran: the dashboard is not started again, as it stops by itself.
    fn uninstalled(&self);

    /// The last step of an uninstall: the app moves itself to the Trash.
    fn trash_app(&self) -> Result<(), SystemError>;
}
