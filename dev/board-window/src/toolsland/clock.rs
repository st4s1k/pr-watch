pub trait Clock {
    fn sleep(&self, seconds: u64);
}
