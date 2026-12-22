use notify::event::{AccessKind, AccessMode, CreateKind, DataChange, ModifyKind, RemoveKind};
use notify::Event;
use notify::EventKind;
use prw_dev::filechange::*;

#[test]
fn a_read_is_no_change_and_a_write_a_create_or_a_removal_is() {
    let of = |kind| FileChange::of(&Ok(Event::new(kind))).is_some();
    assert!(!of(EventKind::Access(AccessKind::Open(AccessMode::Any))));
    assert!(!of(EventKind::Access(AccessKind::Close(AccessMode::Read))));
    assert!(of(EventKind::Modify(ModifyKind::Data(DataChange::Any))));
    assert!(of(EventKind::Create(CreateKind::File)));
    assert!(of(EventKind::Remove(RemoveKind::File)));
    assert!(FileChange::of(&Err(notify::Error::generic("gone"))).is_none());
}
