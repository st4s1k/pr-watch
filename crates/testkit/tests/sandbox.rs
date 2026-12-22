use std::fs;

use testkit::Sandbox;

#[test]
fn a_sandbox_never_takes_a_folder_that_a_dead_process_of_the_same_id_left() {
    let first = Sandbox::new("");
    let name = first.root().file_name().unwrap().to_str().unwrap();
    let (stem, count) = name.rsplit_once('-').unwrap();
    let next: usize = count.parse::<usize>().unwrap() + 1;
    let left = first.root().with_file_name(format!("{stem}-{next}"));
    fs::create_dir_all(left.join("bin")).unwrap();
    fs::write(left.join("bin").join("held.txt"), "held").unwrap();

    let second = Sandbox::new("");

    let kept = fs::read_to_string(left.join("bin").join("held.txt"));
    let taken = second.root() == left;
    drop(second);
    let _ = fs::remove_dir_all(&left);
    assert!(!taken, "the folder of the dead process");
    assert_eq!(kept.unwrap(), "held");
}
