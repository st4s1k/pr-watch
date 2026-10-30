//! The fake docker: answers any call with the text of `FAKE_DOCKER_HOST`, as `docker context inspect --format ...`
//! answers the current context's endpoint.
fn main() {
    println!("{}", std::env::var("FAKE_DOCKER_HOST").unwrap_or_default());
}
