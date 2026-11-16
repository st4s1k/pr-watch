// The ship lock, held for a step.
use super::World;

/// The ship lock, held: let go when dropped, so every way out lets go (a lock left behind would stop every push)
pub(crate) struct Held<'a, W: World + ?Sized = dyn World>(pub &'a mut W);

impl<'a, W: World + ?Sized> Held<'a, W> {
    pub(crate) fn take(w: &'a mut W, what: &str, next: &str) -> Held<'a, W> {
        w.hold(what, next);
        Held(w)
    }
}

impl<W: World + ?Sized> Drop for Held<'_, W> {
    fn drop(&mut self) {
        self.0.let_go();
    }
}
