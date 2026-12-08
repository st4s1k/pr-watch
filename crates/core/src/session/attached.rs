pub trait Attached: Send + Sync {
    fn keys(&self, bytes: Vec<u8>) -> bool;
    fn resize(&self, cols: u16, rows: u16);
    fn close(&self);
}
