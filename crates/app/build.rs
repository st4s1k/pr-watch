fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        let mut resource = winresource::WindowsResource::new();
        resource.set("FileDescription", "PR Watch");
        resource.set("ProductName", "PR Watch");
        if let Err(why) = resource.compile() {
            println!("cargo:warning=pr-watch.exe has no description: {why}");
        }
    }
}
