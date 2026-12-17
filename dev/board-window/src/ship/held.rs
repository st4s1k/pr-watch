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

pub trait LandingTurn {
    fn enter(&self, what: &str, next: &str);
    fn leave(&self);
}

pub(crate) struct Door<'a>(&'a dyn LandingTurn);

impl<'a> Door<'a> {
    pub(crate) fn take(turn: &'a dyn LandingTurn, what: &str, next: &str) -> Door<'a> {
        turn.enter(what, next);
        Door(turn)
    }
}

impl Drop for Door<'_> {
    fn drop(&mut self) {
        self.0.leave();
    }
}
