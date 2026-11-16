// The flags a caller gives a session's real world (world.rs).

/// What the caller's flags say of this world: another queue.log tag than the lane's (the watchdog's), another runner whose
/// Pause holds it (none: ""), the file that gets each answer file's path, another name in a lock (the watchdog's doctor: a
/// lock its push holds says "a doctor"), and the lock a caller in this process holds (a replay under the ship lock; none: HELD's)
#[derive(Default, Clone)]
pub struct Flags {
    pub tag: Option<String>,
    pub pauses: Option<String>,
    pub started: String,
    pub who: Option<String>,
    pub held: Option<String>,
}
