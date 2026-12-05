use super::Setup;
use crate::buildsdisk::BuildsDisk;

pub struct BuildsPart;

impl BuildsPart {
    pub fn ensure(s: &mut Setup) {
        println!("Builds disk");
        let disk = BuildsDisk::of(&Setup::home());
        match disk.make() {
            Ok(did) if did.is_empty() => {
                s.say(format!("builds: there at {}", disk.mount().display()));
            }
            Ok(did) => did.iter().for_each(|line| s.say(format!("builds: {line}"))),
            Err(why) => {
                s.say(format!("builds: {why}"));
                s.need("prw-dev run setup builds");
            }
        }
    }
}
