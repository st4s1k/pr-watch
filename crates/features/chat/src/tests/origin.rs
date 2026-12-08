use super::*;
use serde_json::json;

struct World {
    state_dir: StateDir,
    conn: Connection,
    orders: PathBuf,
}

impl World {
    fn new(name: &str) -> World {
        let root =
            std::env::temp_dir().join(format!("prw-chat-origin-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let orders = root.join("clones").join("orders");
        std::fs::create_dir_all(&orders).unwrap();
        let state_dir = StateDir::new(root.join("state"));
        std::fs::create_dir_all(state_dir.config().parent().unwrap()).unwrap();
        let config =
            json!({"repos": [{"repo": "acme/orders", "name": "orders", "folder": orders}]});
        std::fs::write(state_dir.config(), config.to_string()).unwrap();
        let conn = prw_store::store::open(&state_dir.db()).unwrap();
        World {
            state_dir,
            conn,
            orders,
        }
    }

    fn origin(&self, args: Value) -> Origin {
        let chat = Chat {
            id: "0a1b2c3d".into(),
            spec: "Chat".into(),
            args,
            session: String::new(),
            state: "stopped".into(),
            hold: String::new(),
            at: 0,
            last: 0,
            seen: 0,
            model: String::new(),
            effort: String::new(),
            restart: false,
        };
        Origin::of(&self.state_dir, &self.conn, &chat)
    }
}

#[test]
fn a_ticket_chat_starts_in_the_tickets_folder_with_its_repo_from_the_start_of_the_ticket() {
    let world = World::new("ticket");
    let kept = json!({"repo": "orders", "folder": "x", "branch": ""}).to_string();
    Keep::on(&world.conn)
        .note_put(TICKET_WORK, "API-5110", &kept)
        .unwrap();
    let origin = world.origin(json!({"key": "API-5110"}));
    assert_eq!(
        origin.folder,
        world.state_dir.ticket_work(&"API-5110".parse().unwrap())
    );
    assert_eq!(
        (
            origin.ticket.as_str(),
            origin.repo.as_str(),
            origin.pr.as_str()
        ),
        ("API-5110", "orders", "")
    );

    let bare = world.origin(json!({"key": "API-9"}));
    assert_eq!(
        bare.folder,
        world.state_dir.ticket_work(&"API-9".parse().unwrap())
    );
    assert_eq!(
        bare.repo, "",
        "no start of the ticket and no repo in the args"
    );
    let told = world.origin(json!({"key": "API-9", "repo": "orders"}));
    assert_eq!(told.repo, "orders");
}

#[test]
fn a_pr_chat_starts_in_your_folder_of_the_repo() {
    let world = World::new("pr");
    let origin = world.origin(json!({"pr": "orders#186", "key": "API-5380"}));
    assert_eq!(origin.folder, world.orders);
    assert_eq!(
        (
            origin.ticket.as_str(),
            origin.repo.as_str(),
            origin.pr.as_str()
        ),
        ("API-5380", "orders", "186")
    );

    let no_ticket = world.origin(json!({"pr": "orders#186"}));
    assert_eq!(no_ticket.ticket, "");

    let unknown = world.origin(json!({"pr": "billing#7"}));
    assert_eq!(
        unknown.folder,
        world.state_dir.chat_folder("0a1b2c3d"),
        "a repo with no folder of yours gives the chat's own"
    );
}

#[test]
fn a_clean_chat_starts_in_its_own_folder_named_by_its_id() {
    let world = World::new("clean");
    let origin = world.origin(json!({}));
    assert_eq!(origin.folder, world.state_dir.chat_folder("0a1b2c3d"));
    assert_eq!(
        (
            origin.ticket.as_str(),
            origin.repo.as_str(),
            origin.pr.as_str()
        ),
        ("0a1b2c3d", "", "")
    );
}

#[test]
fn a_chat_keeps_the_apps_first_words_for_every_start_it_has() {
    let world = World::new("first");
    assert_eq!(world.origin(json!({"needed": "7f3a2b1c"})).first, "");
    Origin::keep_first(
        &world.conn,
        "0a1b2c3d",
        "PRJ-1's session says a ticket is needed.",
    );
    assert_eq!(
        world.origin(json!({"needed": "7f3a2b1c"})).first,
        "PRJ-1's session says a ticket is needed."
    );
}

#[test]
fn a_repo_chat_starts_in_your_folder_of_the_repo() {
    let world = World::new("repo");
    let origin = world.origin(json!({"repo": "orders"}));
    assert_eq!(origin.folder, world.orders);
    assert_eq!(
        (
            origin.ticket.as_str(),
            origin.repo.as_str(),
            origin.pr.as_str()
        ),
        ("0a1b2c3d", "orders", "")
    );

    let unknown = world.origin(json!({"repo": "billing"}));
    assert_eq!(
        unknown.folder,
        world.state_dir.chat_folder("0a1b2c3d"),
        "a repo with no folder of yours gives the chat's own"
    );
}

#[test]
fn a_clean_chat_with_a_folder_arg_runs_in_that_folder() {
    let world = World::new("folder-arg");
    let there = world.orders.join("elsewhere");
    let origin = world.origin(json!({"folder": there, "repo": "orders"}));
    assert_eq!(origin.folder, there);
}
