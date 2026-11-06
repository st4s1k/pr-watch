//! On Windows the host carries the description "PR Watch Session", which Task Manager shows.
fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        let mut resource = winresource::WindowsResource::new();
        resource.set("FileDescription", "PR Watch Session");
        resource.set("ProductName", "PR Watch");
        if let Err(why) = resource.compile() {
            println!("cargo:warning=the host has no description: {why}");
        }
    }
}
