use crate::HostError;

#[derive(Debug)]
pub struct Keyed<K, T> {
    pub key: K,
    pub result: Result<Option<T>, HostError>,
}
