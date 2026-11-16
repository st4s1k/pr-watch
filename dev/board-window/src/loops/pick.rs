// An item the loops pick from the lane's queue (lanequeue.rs): the tools loop (tools.rs) and the build loop (build.rs) take it alike.

/// An item the loop picked: its file's name (<id>.json), its title, its whole text (what the runner counts its builds by)
/// and its size (S, M, L or XL)
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pick {
    pub name: String,
    pub title: String,
    pub text: String,
    pub size: String,
}
