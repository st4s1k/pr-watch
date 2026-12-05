use super::handover::Provider;
use crate::session::End;

pub trait Sessions {
    fn session(&self, task: &str, label: &str) -> End;
    fn has(&self, name: &str) -> bool;
    fn start(&self, name: &str, command: &str);
    fn kill(&self, name: &str);
    fn start_runner(&self, name: &str, first: &str);
    fn start_loop(&self, name: &str);
    fn running(&self, pattern: &str) -> bool;
    fn end(&self, pid: &str);
    fn panes(&self) -> Vec<(String, String)>;
    fn away_mode(&self) -> bool {
        false
    }
    fn claude_has_room(&self) -> bool {
        true
    }
    fn agy_has_room(&self) -> bool {
        false
    }
    fn dev_chat_provider(&self) -> Option<Provider> {
        None
    }
}
