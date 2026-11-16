// An item of one queue folder, as `Queue::items_in` lists it.

/// An item of a folder: its file name without an extension, its title
pub(crate) struct Found {
    pub(crate) name: String,
    pub(crate) title: String,
}
