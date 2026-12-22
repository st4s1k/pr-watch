use prw_dev::node::*;
use std::os::unix::fs::{symlink, PermissionsExt};

#[test]
fn the_newest_node_comes_first_by_number() {
    let paths = [
        "/h/.nvm/versions/node/v9.11.2/bin/node",
        "/h/.nvm/versions/node/v24.1.0/bin/node",
        "/h/.nvm/versions/node/v22.18.0/bin/node",
    ];
    let sorted = Node::newest_first(paths.iter().map(std::string::ToString::to_string).collect());
    assert_eq!(sorted, [paths[1], paths[2], paths[0]]);
}

#[test]
fn find_returns_canonical_path_when_node_is_a_link() {
    let root = std::env::temp_dir().join(format!("prw-node-link-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let real_bin = root.join("real/bin");
    let link_bin = root.join("link/bin");
    std::fs::create_dir_all(&real_bin).unwrap();
    std::fs::create_dir_all(&link_bin).unwrap();

    let real_node = real_bin.join("node");
    std::fs::write(&real_node, "#!/bin/sh\necho strip\n").unwrap();
    std::fs::set_permissions(&real_node, std::fs::Permissions::from_mode(0o755)).unwrap();

    let link_node = link_bin.join("node");
    symlink(&real_node, &link_node).unwrap();

    let prev = std::env::var_os("PATH");
    unsafe { std::env::set_var("PATH", &link_bin) };
    let found = Node::find();
    match prev {
        Some(v) => unsafe { std::env::set_var("PATH", v) },
        None => unsafe { std::env::remove_var("PATH") },
    }

    let expected = real_node.canonicalize().unwrap();
    let _ = std::fs::remove_dir_all(&root);
    assert_eq!(found, Some(expected));
}
