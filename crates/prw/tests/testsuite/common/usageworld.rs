use std::fs;
use std::io::Write;
use std::time::{Duration, SystemTime};

use serde_json::{json, Value};

use super::ghworld::{answer, node, world_for};
use super::server::Server;
use super::{tag_env, World};

pub const WRITTEN: u64 = 1_793_790_000;
pub const PATH: &str = "/api/oauth/usage";
pub const PLAN: &str = r#"{"five_hour": {"utilization": 52, "resets_at": "2026-11-04T14:00:00.000000+00:00"},
    "seven_day": {"utilization": 37, "resets_at": "2026-11-08T00:00:00+00:00"}}"#;

pub fn world(w: &World) {
    let pr = node(
        202,
        "ann",
        "Fix a thing",
        json!({"additions": 12, "deletions": 0}),
    );
    w.s.world(
        &json!({"answers": [
            answer(&["api", "user"], &[], "me\n".into()),
            answer(&["api", "repos/acme/orders"], &[], "{\"n\": \"acme/orders\"}".into()),
            answer(&["api", "repos/acme/orders/pulls?state=open&per_page=100"], &[], "202\n".into()),
            answer(&["api", "graphql"], &["name=orders"], world_for(&[(202, pr)]).to_string()),
        ]})
        .to_string(),
    );
}

fn log_line(id: &str, output: u64) -> String {
    json!({"type": "assistant", "timestamp": "2026-11-04T10:00:00.000Z", "requestId": format!("r-{id}"),
        "message": {"id": id, "model": "claude-opus-4", "usage": {"output_tokens": output}}})
    .to_string()
}

fn written(file: &std::path::Path) {
    let at = SystemTime::UNIX_EPOCH + Duration::from_secs(WRITTEN);
    fs::File::options()
        .write(true)
        .open(file)
        .unwrap()
        .set_modified(at)
        .unwrap();
}

pub fn plant_log(w: &World, name: &str, output: u64) {
    let folder = w.s.home().join(".claude/projects/-work");
    fs::create_dir_all(&folder).unwrap();
    let line = log_line("m1", output);
    let file = folder.join(format!("{name}.jsonl"));
    fs::write(&file, format!("{line}\n{line}\n")).unwrap();
    written(&file);
}

pub fn add_reply(w: &World, name: &str, id: &str, output: u64) {
    let file =
        w.s.home()
            .join(".claude/projects/-work")
            .join(format!("{name}.jsonl"));
    let line = log_line(id, output);
    let mut open = fs::File::options().append(true).open(&file).unwrap();
    writeln!(open, "{line}\n{line}").unwrap();
    written(&file);
}

pub fn api(server: &Server, path: &str) -> Value {
    server.api("GET", path, &json!(null)).json()
}

pub fn usage_server(w: &World, now: &str, address: &str) -> Server {
    usage_server_of(w, now, address, None)
}

pub fn usage_server_of(w: &World, now: &str, address: &str, plan_type: Option<&str>) -> Server {
    let notify = w.log("notified");
    let (args, log) = (w.log("yours-args"), w.log("yours"));
    let mut env = tag_env(&args, &log).to_vec();
    env.extend([
        ("PRW_NOW", now),
        ("PRW_PLAN_ADDRESS", address),
        ("PRW_PLAN_TOKEN", "token"),
        ("PRW_ZONE_OFFSET_MINUTES", "0"),
        ("PRW_NOTIFY_LOG", notify.to_str().unwrap()),
    ]);
    if let Some(plan_type) = plan_type {
        env.push(("PRW_PLAN_TYPE", plan_type));
    }
    Server::start(&w.s, &env)
}
