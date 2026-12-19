use crate::notify::Notice;

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait Notifier: Send + Sync {
    fn send(&self, title: &str, notice: &Notice);
}

#[cfg(any(test, feature = "mocks"))]
pub struct SilentNotifier;

#[cfg(any(test, feature = "mocks"))]
impl Notifier for SilentNotifier {
    fn send(&self, _title: &str, _notice: &Notice) {}
}
