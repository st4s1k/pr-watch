use super::release::ShipRelease;

pub(crate) struct Held<'a>(pub &'a dyn ShipRelease);

impl<'a> Held<'a> {
    pub(crate) fn take(release: &'a dyn ShipRelease, what: &str, next: &str) -> Held<'a> {
        release.hold(what, next);
        Held(release)
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        self.0.let_go();
    }
}
