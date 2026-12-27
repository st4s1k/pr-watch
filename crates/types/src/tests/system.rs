use super::System;

#[test]
fn system_labels_match_each_platform() {
    assert_eq!(System::Mac.file_manager(), "Finder");
    assert_eq!(System::Windows.file_manager(), "File Explorer");
    assert_eq!(System::Linux.file_manager(), "your file manager");

    assert_eq!(System::Mac.this_computer(), "this Mac");
    assert_eq!(System::Linux.this_computer(), "this computer");
    assert_eq!(System::Windows.this_computer(), "this computer");

    assert_eq!(System::Mac.the_computer(), "the Mac");
    assert_eq!(System::Linux.the_computer(), "this computer");
    assert_eq!(System::Windows.the_computer(), "this computer");

    assert_eq!(System::Mac.os_name(), "macOS");
    assert_eq!(System::Linux.os_name(), "your system");
    assert_eq!(System::Windows.os_name(), "your system");
}
