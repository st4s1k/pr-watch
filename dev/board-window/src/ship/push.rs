// The doctor's push (it was runner/ts/push.ts; `prw-dev run push <sha>`): a built commit pushed to main and released, under the
// ship lock, so the runners and a doctor's push take turns. It is replayed over main first when main got a release or another
// runner's item since its base (the work folder `ship`). No network, VPN off or GitHub down: the push waits for it (1, 2, 4, 8,
// then every 10 min), replayed again over main each time main moved meanwhile. Then its item leaves its queue (mark.rs). The
// runners' own ship (ship.rs) pushes through here too.
use super::world::Real;
use super::{mark, release, short, Held, World, MAIN};
use crate::reader::items::lanes;
use std::path::Path;

const REPLAYS: u32 = 3; // main may move again while a session settles a clash: replayed at most 3 times

/// Seconds before the next push after `tries` failed: 1, 2, 4, 8 min, then every 10 min
pub fn push_wait(tries: u32) -> u64 {
    (60 << (tries.max(1) - 1).min(4)).min(600)
}

/// Whether that lane's push (LANE) is released at once: the app's, bugs' (2026-10-23) and the Refactor lane's (2026-11-06, the
/// maintainer picked it: the Rust app is the one people run). The cut itself skips when no shipped file changed
pub fn releases(lane: &str) -> bool {
    matches!(lane, "" | "bugs" | "refactor")
}

/// The lane's bump: minor for the queue's features, patch for the bugs, "" for any other
pub fn lane_kind(lane: &str) -> &'static str {
    match lane {
        "" => "minor",
        "bugs" => "patch",
        _ => "",
    }
}

/// The bigger of two bumps: minor wins, else the one that is set
pub fn bigger(a: &str, b: &str) -> String {
    if a == "minor" || b == "minor" { "minor".to_string() } else if a.is_empty() { b.to_string() } else { a.to_string() }
}

/// `sha` replayed over main when main moved (all its commits not on main): the sha on top of main, "" when it could not (said in
/// queue.log)
fn over_main(w: &mut dyn World, sha: &str) -> String {
    let mut sha = sha.to_string();
    let mut tries = 0;
    while !w.is_ancestor(MAIN, &sha) {
        if tries == REPLAYS {
            w.say(&format!("  main moved under {} again and again: stopping (rebase by hand)", short(&sha)));
            return String::new();
        }
        if tries > 0 {
            w.fetch();
        }
        let moved = w.replay(&sha);
        if moved.is_empty() {
            w.say(&format!("  main moved under {}: stopping (rebase by hand)", short(&sha)));
            return String::new();
        }
        w.say(&format!("  {} replayed over main: {}", short(&sha), short(&moved)));
        sha = moved;
        tries += 1;
    }
    sha
}

/// `sha` pushed to main, replayed over it first when main moved, and again each time main moved while the push waited
/// (2026-10-14: main moved during 5 h without the network, and the lane stopped once it came back): the sha pushed, "" when it
/// could not
fn to_main(w: &mut dyn World, sha: &str) -> String {
    w.fetch();
    let mut sha = sha.to_string();
    for tries in 1.. {
        sha = over_main(w, &sha);
        if sha.is_empty() || w.push(&sha) {
            break;
        }
        let wait = push_wait(tries);
        if tries == 1 || tries % 6 == 0 {
            w.say(&format!("  push failed (GitHub not reachable?): trying again every {} min", wait / 60));
        }
        w.sleep(wait);
        w.fetch();
    }
    sha
}

/// `sha` pushed to main, replayed over it first when main moved: the sha that landed, none when it could not (said in queue.log)
pub fn push_only(w: &mut dyn World, sha: &str) -> Option<String> {
    let pushed = to_main(w, sha);
    if pushed.is_empty() {
        return None;
    }
    w.shipped(&pushed);
    w.say(&format!("  pushed {} to main", short(&pushed)));
    Some(pushed)
}

/// Under the ship lock: `sha` pushed, then main released (a Queue, Bugs or Refactor item; a test fix or a tools item only pushes
/// and goes out with the next release). `cut`: release_cut, which waits for the bugs of the last release, or release_decided, a
/// doctor's, which does not. `noted`: the queue folder whose record says the item is on main before the release
/// starts (a ship's; a release takes minutes). The sha that landed, none when the push could not land
pub fn push_and_release(w: &mut dyn World, lane: &str, sha: &str, noted: Option<&str>, cut: fn(&mut dyn World)) -> Option<String> {
    let build = short(sha);
    let held = Held::take(w, &format!("push and release of {build}"), &format!("pushes {build} and releases"));
    let pushed = push_only(&mut *held.0, sha)?;
    if let Some(folder) = noted {
        mark::note_pushed(&mut *held.0, folder, &pushed);
    }
    if releases(lane) {
        let kind = bigger(&held.0.kind_left(), lane_kind(lane)); // the lane's bump, kept until a cut lands
        held.0.keep_kind(&kind);
        cut(&mut *held.0);
    }
    Some(pushed)
}

/// The doctor's push for that lane's runner: `sha` pushed and released, then its item out of its queue (the folder `own`, or any
/// lane's that has it), marked with the sha that landed. False when the push did not land
pub fn push_and_mark(w: &mut dyn World, lane: &str, own: &str, sha: &str) -> bool {
    let Some(pushed) = push_and_release(w, lane, sha, None, release::release_decided) else { return false };
    let folders: Vec<&str> = lanes().map(|(folder, _)| folder).collect();
    mark::mark_pushed_in(w, own, &folders, &pushed);
    true
}

/// `prw-dev run push <sha>`: 0 pushed, 1 not pushed, 2 a wrong call
pub fn main(tools: &Path, args: &[String]) -> i32 {
    let [sha] = args else {
        eprintln!("usage: prw-dev run push <sha>");
        return 2;
    };
    super::world::by_runner();
    let mut w = Real::at(tools, "");
    let (lane, own) = (w.lane.env.clone(), w.lane.folder.clone());
    i32::from(!push_and_mark(&mut w, &lane, &own, sha))
}
