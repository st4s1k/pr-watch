use crate::ship::taken::Taken;
use crate::ship::Replayed;

pub trait Git {
    fn is_commit(&self, sha: &str) -> bool;
    fn dev(&self) -> String;
    fn on_main(&self, sha: &str) -> bool;
    fn dev_tree(&self);
    fn fetch(&self);
    fn main_head(&self) -> String;
    fn subjects(&self, from: &str, to: &str) -> Vec<String>;
    fn take_main(&self) -> Taken;
    fn replay(&self, sha: &str, onto: &str, from: &str) -> Replayed;
    fn set_aside(&self, base: &str);
    fn keep(&self);
    fn touched(&self, from: &str, to: &str, paths: &[String]) -> Option<Vec<String>>;
    fn read(&self, path: &str) -> String;
    fn write(&self, path: &str, text: &str);
}
