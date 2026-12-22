use prw_dev::cmds::devhome::DevHome;
use prw_dev::queue::partfiles::PartFiles;
use std::fs;
use std::path::PathBuf;

fn tools(name: &str) -> PathBuf {
    let tools = std::env::temp_dir().join(format!("prw-partfiles-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&tools);
    fs::create_dir_all(DevHome::of(&tools).join("state/items")).unwrap();
    tools
}

#[test]
fn drop_and_clear_leave_a_set_aside_part() {
    let tools = tools("leave");
    let files = PartFiles::new(&tools, "tools", "Big item");
    let items = DevHome::of(&tools).join("state/items");
    let refused = items.join("tools-big-item.part-1.refused");
    fs::write(&refused, "kept\n").unwrap();
    fs::write(items.join("tools-big-item.part-1.item"), "part\n").unwrap();
    fs::write(items.join("tools-big-item.part-2.item"), "next\n").unwrap();

    files.drop(1);
    files.clear();

    assert_eq!(fs::read_to_string(&refused).unwrap(), "kept\n");
    assert!(!items.join("tools-big-item.part-1.item").exists());
    assert!(!items.join("tools-big-item.part-2.item").exists());
    assert_eq!(files.of(1), None);
    fs::remove_dir_all(&tools).unwrap();
}

#[test]
fn set_aside_moves_the_parts_own_file() {
    let tools = tools("own");
    let files = PartFiles::new(&tools, "tools", "Big item");
    let items = DevHome::of(&tools).join("state/items");
    fs::write(items.join("tools-big-item.part-1.item"), "part\n").unwrap();

    let aside = files.set_aside(1, &files.of(1).unwrap());

    let refused = items.join("tools-big-item.part-1.refused");
    assert_eq!(aside, Some(refused.clone()));
    assert_eq!(fs::read_to_string(&refused).unwrap(), "part\n");
    assert!(!items.join("tools-big-item.part-1.item").exists());
    fs::remove_dir_all(&tools).unwrap();
}

#[test]
fn set_aside_moves_the_plain_file_of_that_part() {
    let tools = tools("plain");
    let files = PartFiles::new(&tools, "tools", "Big item");
    let items = DevHome::of(&tools).join("state/items");
    let text = "Words.\nBuilt in 2 parts.\nPart 1 built.\n";
    fs::write(items.join("tools-big-item.item"), text).unwrap();

    let aside = files.set_aside(1, &files.of(1).unwrap());

    let refused = items.join("tools-big-item.part-1.refused");
    assert_eq!(aside, Some(refused.clone()));
    assert_eq!(fs::read_to_string(&refused).unwrap(), text);
    assert!(!items.join("tools-big-item.item").exists());
    fs::remove_dir_all(&tools).unwrap();
}

#[test]
fn set_aside_of_a_file_that_is_gone_answers_none() {
    let tools = tools("none");
    let files = PartFiles::new(&tools, "tools", "Big item");

    assert_eq!(files.set_aside(1, &files.path(1)), None);
    assert_eq!(
        fs::read_dir(DevHome::of(&tools).join("state/items"))
            .unwrap()
            .count(),
        0
    );
    fs::remove_dir_all(&tools).unwrap();
}
