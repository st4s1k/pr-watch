use jiff::Timestamp;

pub trait Clock {
    fn seconds(&self) -> i64;
    fn clock(&self) -> String;
    fn sleep(&self, seconds: u64);
    fn now(&self) -> Timestamp;
    fn nap(&self, seconds: u64) {
        self.sleep(seconds);
    }
}
