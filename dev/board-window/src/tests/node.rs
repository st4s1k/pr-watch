use super::*;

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
