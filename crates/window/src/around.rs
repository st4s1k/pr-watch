use crate::systemerror::SystemError;
use std::sync::mpsc::Receiver;

pub trait Around: Send + Sync {
    fn stop_everything(&self, reason: &str) -> Receiver<String>;

    fn leaving(&self, shown: bool, reason: &str) -> Receiver<String>;

    fn report(&self, message: &str, detail: &str);

    fn uninstalled(&self);

    fn trash_app(&self) -> Result<(), SystemError>;
}
