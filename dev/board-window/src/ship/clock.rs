pub trait Clock {
    fn sleep(&self, seconds: u64);
    fn seconds(&self) -> i64;
    fn tag_at(&self) -> Option<i64>;
    fn gate_wait(&self) -> Option<i64>;
}
