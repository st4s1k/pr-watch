use tokio::time::Instant;

use super::ReadFaults;
use crate::dbwatch::ReadKind;
use crate::readhealth::ReadHealth;

#[test]
fn a_good_icon_read_clears_a_fault_that_only_icon_reads_had() {
    let mut faults = ReadFaults::default();
    faults.started(ReadKind::Icon);
    assert_eq!(faults.failed(Instant::now(), "first".into()), None);
    faults.started(ReadKind::Icon);
    assert_eq!(
        faults.failed(Instant::now(), "second".into()),
        Some(ReadHealth::Failing("second".into()))
    );
    faults.started(ReadKind::Icon);
    assert_eq!(faults.worked(), Some(ReadHealth::Works));
}
