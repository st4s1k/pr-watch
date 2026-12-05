pub trait ShipJoins {
    fn joined(&self, _title: &str) -> Option<String> {
        None
    }
    fn drop_joined(&self, _title: &str) {}
    fn close_joins(&self, _title: &str) -> Option<String> {
        None
    }
    fn open_joins(&self, _title: &str) {}
}
