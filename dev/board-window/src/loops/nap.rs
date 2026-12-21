use super::passworld::{PassWorld, IDLE_WAIT, NEW_CODE, STOP_WAIT};
use super::pick::Pick;
use crate::control::pause::REACHED;
use crate::control::restart::RESTART_WHY;
use crate::session::waits::LOOK;
use crate::standing::{Stage, Stop, WaitWhy};

pub struct Nap;

impl Nap {
    pub fn of(w: &mut dyn PassWorld, seconds: u64) {
        Self::until(w, seconds, &mut |_| false);
    }

    fn until<W: PassWorld + ?Sized>(w: &mut W, seconds: u64, stir: &mut dyn FnMut(&mut W) -> bool) {
        let mut looks = seconds.div_ceil(LOOK);
        while looks > 0 && !w.came() && !stir(w) {
            w.sleep(LOOK.min(seconds));
            looks -= 1;
        }
    }

    pub fn stop<W: PassWorld + ?Sized>(
        w: &mut W,
        seconds: u64,
        stir: &mut dyn FnMut(&mut W) -> bool,
    ) {
        Self::until(w, seconds, stir);
        if w.came() {
            w.say(STOP_WAIT);
        }
    }

    pub fn idle<'w>(
        w: &mut (dyn PassWorld + 'w),
        words: &str,
        code: &str,
        stir: &mut dyn FnMut(&mut (dyn PassWorld + 'w)) -> bool,
    ) -> bool {
        if !w.idle() {
            w.say(words);
        }
        w.set_idle(true);
        w.standing_stage(Stage::Idle, "");
        Self::stop(w, IDLE_WAIT, stir);
        Self::new_code(w, code)
    }

    pub fn start_wait(w: &mut dyn PassWorld) {
        let mut said = false;
        while w.restart_held() {
            if !said {
                w.standing_wait(Some(WaitWhy::Hold), None);
                w.say(&format!("waits: {RESTART_WHY}"));
                said = true;
            }
            w.sleep(LOOK);
        }
        if said {
            w.standing_wait(None, None);
        }
    }

    pub fn code_matters(lane: &str, changed: &[String]) -> bool {
        const CORE_PREFIXES: [&str; 10] = [
            "dev/runner/",
            "dev/board-window/src/loops/",
            "dev/board-window/src/ship/",
            "dev/board-window/src/session/",
            "dev/board-window/src/control/",
            "dev/board-window/src/queue/",
            "dev/board-window/src/reader/",
            "dev/board-window/src/cmds/usage",
            "dev/board-window/src/cmds/devhome",
            "dev/board-window/src/cmds/files",
        ];
        const CORE_FILES: [&str; 6] = [
            "dev/board-window/src/program.rs",
            "dev/board-window/src/paths.rs",
            "dev/board-window/src/error.rs",
            "dev/board-window/src/main.rs",
            "dev/board-window/src/lib.rs",
            "dev/board-window/src/run.rs",
        ];
        if lane == "tools" {
            return true;
        }
        changed.iter().any(|path| {
            CORE_PREFIXES.iter().any(|p| path.starts_with(p))
                || CORE_FILES.iter().any(|f| path == f)
        })
    }

    pub fn new_code(w: &mut dyn PassWorld, code: &str) -> bool {
        if w.came() || w.code() == code {
            return false;
        }
        if let Some(files) = w.code_diff() {
            if !Self::code_matters(&w.lane_name(), &files) {
                return false;
            }
        }
        w.standing_stop(Stop::Restart);
        w.say(NEW_CODE);
        w.restart_me();
        true
    }

    pub fn pause_here(w: &mut dyn PassWorld, pick: &Pick) -> bool {
        let at = w.pause_mark();
        let at = at.trim();
        let id = pick.name.strip_suffix(".json").unwrap_or(&pick.name);
        let why = format!("{REACHED} before \"{}\"", pick.title);
        if !at.is_empty() && at == id {
            if w.wait_now() != why {
                w.waiting(&why);
                w.standing_wait(Some(WaitWhy::Paused), None);
                w.say(&format!("waits: {why}"));
            }
            w.sleep(LOOK);
            return true;
        }
        if w.wait_now().starts_with(REACHED) {
            w.waiting("");
            w.standing_wait(None, None);
        }
        false
    }
}
