pub mod cure;
pub mod daily;
pub mod dark;
pub mod doctor;
pub mod flowlook;
pub mod handover;
pub mod healthlook;
pub mod lane;
pub mod look;
pub mod moves;
pub mod seen;
pub mod signal;
pub mod sleep;
pub mod sonarnet;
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

pub trait WatchWorld {
    fn tools(&self) -> String;
    fn read(&mut self, name: &str) -> String;
    fn write(&mut self, name: &str, text: &str);
    fn there(&mut self, name: &str) -> bool;
    fn lane_mark(&mut self, key: &str, kind: &str) -> String;
    fn set_lane_mark(&mut self, key: &str, kind: &str, text: &str);
    fn say(&mut self, line: &str);
    fn lines(&mut self) -> Vec<String>;
    fn seconds(&mut self) -> i64;
    fn sleep(&mut self, seconds: u64);
    fn nap(&mut self, seconds: u64);
    fn stopped(&mut self) -> bool;
    fn session(&mut self, task: &str, label: &str) -> End;
    fn has(&mut self, name: &str) -> bool;
    fn start(&mut self, name: &str, command: &str);
    fn kill(&mut self, name: &str);
    fn start_runner(&mut self, name: &str, first: &str);
    fn start_loop(&mut self, name: &str);
    fn holds(&mut self) -> Holds;
    fn keep_stop(&mut self, id: &str, stop: &Stop);
    fn running(&mut self, pattern: &str) -> bool;
    fn end(&mut self, pid: &str);
    fn tag_at(&mut self) -> i64;
    fn tagged(&mut self, version: &str) -> bool;
    fn unreleased(&mut self) -> bool;
    fn fix_at(&mut self) -> Option<i64>;
    fn cut_waits(&mut self) -> Option<String>;
    fn table(&mut self) -> Vec<Proc>;
    fn panes(&mut self) -> Vec<(String, String)>;
    fn held(&mut self) -> bool;
    fn dig_queued(&mut self) -> bool {
        false
    }
    fn dig_room(&mut self) -> bool {
        false
    }
    fn yields(&mut self) -> bool;
    fn cargo_lock(&mut self) -> Vec<String>;
    fn steps(&mut self, answer: &str) -> String;
    fn mtime(&mut self, path: &str) -> Option<i64>;
    fn asleep(&mut self) -> Option<i64>;
    fn claude_at(&mut self) -> Option<f64>;
    fn dark(&mut self) -> bool;
    fn code(&mut self) -> String;
    fn again(&mut self);
    fn manual_checks(&mut self) -> bool;
    fn tables(&mut self) -> Result<Value, Error>;
    fn moves(&mut self, since: &str) -> Result<Value, Error>;
    fn dev_problems(&mut self) -> Vec<crate::control::health::Problem>;
    fn app_health(&mut self) -> Result<Value, Error>;
    fn groom_tick(&mut self) -> String;
    fn target_net(&mut self);
    fn orphan_net(&mut self);
    fn sonar_net(&mut self);
    fn away_mode(&mut self) -> bool {
        false
    }
    fn claude_has_room(&mut self) -> bool {
        true
    }
    fn agy_has_room(&mut self) -> bool {
        false
    }
    fn dev_chat_provider(&mut self) -> Option<handover::Provider> {
        None
    }
    fn read_topic(&mut self, _name: &str) -> String {
        String::new()
    }
}
