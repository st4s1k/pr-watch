use crate::notify::Notice;

#[cfg_attr(any(test, feature = "mocks"), mockall::automock)]
pub trait Notifier: Send + Sync {
    fn send(&self, title: &str, notice: &Notice);
}

#[cfg(any(test, feature = "mocks"))]
#[derive(Clone, Default)]
pub struct KeptNotices(std::sync::Arc<std::sync::Mutex<Vec<(String, Notice)>>>);

#[cfg(any(test, feature = "mocks"))]
impl KeptNotices {
    pub fn all(&self) -> Vec<(String, Notice)> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    pub fn messages(&self) -> Vec<String> {
        self.all()
            .into_iter()
            .map(|(_, notice)| notice.message)
            .collect()
    }
}

#[cfg(any(test, feature = "mocks"))]
impl Notifier for KeptNotices {
    fn send(&self, title: &str, notice: &Notice) {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .push((title.to_string(), notice.clone()));
    }
}

#[cfg(any(test, feature = "mocks"))]
pub struct SilentNotifier;

#[cfg(any(test, feature = "mocks"))]
impl Notifier for SilentNotifier {
    fn send(&self, _title: &str, _notice: &Notice) {}
}
