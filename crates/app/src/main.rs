use std::process::ExitCode;

#[cfg(feature = "dev")]
fn dev_path(path: &str, home: &str, nvm_bin: Option<&str>) -> String {
    prw_dev::dockpath::DockPath::fixed(path, home, nvm_bin)
}

fn main() -> ExitCode {
    #[cfg(feature = "dev")]
    {
        let path = std::env::var("PATH").unwrap_or_default();
        let home = std::env::var("HOME").unwrap_or_default();
        let nvm_bin = std::env::var("NVM_BIN").ok();
        std::env::set_var("PATH", dev_path(&path, &home, nvm_bin.as_deref()));
    }
    prw_app::runner::Runner::main()
}

#[cfg(all(test, feature = "dev"))]
#[path = "tests/main_dev.rs"]
mod tests;
