pub trait Clock {
    fn seconds(&self) -> i64;
    fn sleep(&self, seconds: u64);
    fn nap(&self, seconds: u64);
}
