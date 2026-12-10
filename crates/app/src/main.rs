use std::process::ExitCode;

#[cfg(feature = "dev")]
fn dev_path(path: &str, home: &str) -> String {
    prw_dev::dockpath::DockPath::fixed(path, home)
}

fn main() -> ExitCode {
    #[cfg(feature = "dev")]
    {
        let path = std::env::var("PATH").unwrap_or_default();
        let home = std::env::var("HOME").unwrap_or_default();
        std::env::set_var("PATH", dev_path(&path, &home));
    }
    prw_app::runner::Runner::main()
}

#[cfg(all(test, feature = "dev"))]
#[path = "tests/main_dev.rs"]
mod tests;
