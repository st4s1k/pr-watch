use crate::heard::Heard;
use crate::loginitem::{AskedStore, MemAsked};
use crate::presence::Knock;
use crate::prw::never;
use crate::systemerror::SystemError;
use eframe::egui::Context;
use prw_answers::uninstall::AppFate;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, SyncSender};
use std::time::Duration;

pub type Knocking = Box<dyn Iterator<Item = Knock> + Send>;

pub trait Around: Send + Sync {
    fn stop_everything(&self, reason: &str) -> Receiver<String>;

    fn leaving(&self, shown: bool, reason: &str) -> Receiver<String>;

    fn leaving_to(&self, bundle: &Path, shown: bool, reason: &str) -> Receiver<String>;

    fn report(&self, message: &str, detail: &str);

    fn uninstalled(&self);

    fn app_after_uninstall(&self) -> AppFate;

    fn trash_app(&self) -> Result<(), SystemError>;

    fn wait_exit(&self, _done: Option<Receiver<String>>, _reason: &str) {}

    fn watch_swap(&self, _program: PathBuf, _every: Duration, _wake: Context) -> Receiver<()> {
        never()
    }

    fn forward_knock(&self, _from: Knocking, _knocks: SyncSender<Knock>, _ctx: Context) {}

    fn setup_notices(&self, _heard: SyncSender<Heard>, _ctx: Context, _allow: bool) {}

    fn login_asked(&self, _path: PathBuf) -> Box<dyn AskedStore> {
        Box::new(MemAsked::default())
    }
}
