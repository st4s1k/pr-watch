pub trait ShipJoins {
    fn joined(&self, _title: &str) -> Option<String> {
        None
    }
    fn add_joined(&self, _title: &str, _text: &str) {}
    fn drop_joined(&self, _title: &str) {}
    fn close_joins(&self, _title: &str) -> Option<String> {
        None
    }
    fn open_joins(&self, _title: &str) {}
}
