use crate::notify::Notice;

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait Notifier: Send + Sync {
    fn send(&self, title: &str, notice: &Notice);
}
