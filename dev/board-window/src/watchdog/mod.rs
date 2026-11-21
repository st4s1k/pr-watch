// The watchdog (`prw-dev run watch`, tmux pr-watch-watchdog): every lane (the runners, the tests job, the errors loop, the
// health loop) and every kind of trouble gets a doctor session (doctor.rs; at most 3 in 12 h per lane, no usage gate): a stop
// that is not the maintainer's; a release that failed, fixed and cut again; a stage or session stuck (look.rs), its hung
// process ended by the doctor, else the lane restarted (a build being shipped ships first: nothing is lost). A lane gone with
// no word of its own starts again. The maintainer, 2026-10-08: "I want to be out of the loop if possible ... fixing is your
// responsibility, or rather orchestrators responisiblity, the main runner", then "too narrow of a rule" on one that only
// unstuck runners. It starts again by itself on a new build of the program. After the devboard's Stop nothing starts again;
// a runner or the tests job paused by you gets no doctor until Resume. It also reads PR Watch's moves through prw every 10 min
// and tells the dev chat what flowed wrong (flowlook.rs) and each new health problem (healthlook.rs), and starts the daily jobs (daily.rs).
// The loop is watch.rs; the world comes in as a WatchWorld, the real one in world.rs. Twin of runner/ts/watchdog.ts, which is
// gone; tests/watchlook.rs.
pub mod cure;
pub mod daily;
pub mod dark;
pub mod doctor;
pub mod flowlook;
pub mod healthlook;
pub mod lane;
pub mod look;
pub mod moves;
pub mod seen;
pub mod signal;
pub mod sleep;
pub mod stuck;
pub mod table;
pub mod trouble;
pub mod watch;
pub mod world;

use crate::control::holds::{Holds, Stop};
use crate::reader::procs::Proc;
use crate::session::End;
use crate::Error;
use serde_json::Value;

/// What the watchdog needs of the world. A file name is one in state/
pub trait WatchWorld {
    /// The tools root
    fn tools(&self) -> String;
    /// state/<name>'s text, "" when none
    fn read(&mut self, name: &str) -> String;
    fn write(&mut self, name: &str, text: &str);
    fn there(&mut self, name: &str) -> bool;
    /// That lane's mark (state/lane-<lane>.json), "" when none
    fn lane_mark(&mut self, key: &str, kind: &str) -> String;
    /// The mark kept, a newline after it
    fn set_lane_mark(&mut self, key: &str, kind: &str, text: &str);
    /// A queue.log line
    fn say(&mut self, line: &str);
    /// queue.log's lines, the kept past days first
    fn lines(&mut self) -> Vec<String>;
    /// Now, in seconds since 1970
    fn seconds(&mut self) -> i64;
    /// The wait between two looks
    fn sleep(&mut self, seconds: u64);
    /// Sleeps; Stop ends it early
    fn nap(&mut self, seconds: u64);
    /// The devboard's Stop
    fn stopped(&mut self) -> bool;
    /// One Claude session in the clone
    fn session(&mut self, task: &str, label: &str) -> End;
    /// That tmux session runs
    fn has(&mut self, name: &str) -> bool;
    /// A tmux session started with that command
    fn start(&mut self, name: &str, command: &str);
    fn kill(&mut self, name: &str);
    /// A runner started in its tmux session, `first` the built commit it ships first
    fn start_runner(&mut self, name: &str, first: &str);
    /// A loop started in its tmux session (the tests job, the errors loop, the health loop)
    fn start_loop(&mut self, name: &str);
    /// The holds (state/holds.json)
    fn holds(&mut self) -> Holds;
    /// That lane's stop after its item kept as it was
    fn keep_stop(&mut self, id: &str, stop: &Stop);
    /// A process whose command line matches runs (pgrep -f)
    fn running(&mut self, pattern: &str) -> bool;
    /// That process ended
    fn end(&mut self, pid: &str);
    /// When the newest release tag was cut, seconds since 1970; 0 when none
    fn tag_at(&mut self) -> i64;
    /// That release is tagged on origin
    fn tagged(&mut self, version: &str) -> bool;
    /// main has app changes and an Unreleased section after the newest tag
    fn unreleased(&mut self) -> bool;
    /// The time of the oldest commit after the newest tag that changed a shipped file, seconds since 1970; none when none
    fn fix_at(&mut self) -> Option<i64>;
    /// Why the release chain would wait; none: it can go
    fn cut_waits(&mut self) -> Option<String>;
    /// Every process (ps)
    fn table(&mut self) -> Vec<Proc>;
    /// Every tmux pane: its session's name and its pid
    fn panes(&mut self) -> Vec<(String, String)>;
    /// No Claude session starts: a Pause, the health check red
    fn held(&mut self) -> bool;
    /// A ticket session waits for the Mac: the runners hold
    fn yields(&mut self) -> bool;
    /// The pid that holds the cargo tests lock, "" when none
    fn cargo_lock(&mut self) -> String;
    /// A runner session's steps, as live writes them (<answer>.live)
    fn steps(&mut self, answer: &str) -> String;
    /// When a file was last written to, ms since 1970; a star in its name: the newest that fits
    fn mtime(&mut self, path: &str) -> Option<i64>;
    /// Seconds the Mac's clocks slept since it started; none: not read
    fn asleep(&mut self) -> Option<i64>;
    /// Seconds since 1970 of the newest Claude transcript write; none: not read
    fn claude_at(&mut self) -> Option<f64>;
    /// The Mac is in dark wake now: no screen, slow
    fn dark(&mut self) -> bool;
    /// The watchdog's code as one stamp: it changes with a new build
    fn code(&mut self) -> String;
    /// The watchdog started again on the new program, in its own pane
    fn again(&mut self);
    /// PR Watch's checks are Manual (check_interval 0)
    fn manual_checks(&mut self) -> bool;
    /// What `prw tables --json` gave, or why it gave none
    fn tables(&mut self) -> Result<Value, Error>;
    /// What `prw state moves --since <since> --json` gave
    fn moves(&mut self, since: &str) -> Result<Value, Error>;
    /// `prw-dev run health`'s problems, found in this process
    fn dev_problems(&mut self) -> Vec<crate::control::health::Problem>;
    /// What `prw health --json` gave (exit 1, not green, is a read), or why it gave none
    fn app_health(&mut self) -> Result<Value, Error>;
    /// Words for the dev chat: why it was not reached, none when it was
    fn tell(&mut self, text: &str) -> Option<String>;
    /// What `groom-check tick` printed
    fn groom_tick(&mut self) -> String;
    /// The build files' net: any target/ not in use deleted when the disk is short
    fn target_net(&mut self);
    /// Ends the processes with no parent in the work folders, and says so once
    fn orphan_net(&mut self);
    /// Seconds since the last docs sweep began; none: never
    fn swept_ago(&mut self) -> Option<u64>;
}
