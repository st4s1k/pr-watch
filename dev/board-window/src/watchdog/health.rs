use crate::reader::procs::Proc;
use crate::Error;
use serde_json::Value;

pub trait Health {
    fn table(&self) -> Vec<Proc>;
    fn yields(&self) -> bool;
    fn cargo_lock(&self) -> Vec<String>;
    fn steps(&self, answer: &str) -> String;
    fn asleep(&self) -> Option<i64>;
    fn claude_at(&self) -> Option<f64>;
    fn dark(&self) -> bool;
    fn manual_checks(&self) -> bool;
    fn tables(&self) -> Result<Value, Error>;
    fn moves(&self, since: &str) -> Result<Value, Error>;
    fn dev_problems(&self) -> Vec<crate::control::health::Problem>;
    fn app_health(&self) -> Result<Value, Error>;
    fn target_net(&self);
    fn orphan_net(&self);
    fn sonar_net(&self);
}
