//! Offline adapter entry point. This is NOT an SKSE plugin yet.
use framework_api::{GameHost, TextRef};
use framework_core::Runtime;
use std::{collections::BTreeMap, convert::Infallible};

struct ConsoleHost;
impl GameHost for ConsoleHost {
    type Error = Infallible;
    fn notify(&mut self, text: &str) -> Result<(), Self::Error> {
        println!("{text}");
        Ok(())
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut runtime = Runtime::default();
    runtime.register_locale(
        "core",
        "en-US",
        include_str!("../../../resources/locales/en-US.json"),
    )?;
    runtime.register_locale(
        "core",
        "zh-CN",
        include_str!("../../../resources/locales/zh-CN.json"),
    )?;
    runtime.set_default_locale("core", "en-US");
    let mut args = std::env::args_os().skip(1);
    if let Some(command) = args.next() {
        if command != "check-pack" {
            return Err("usage: framework-skyrim [check-pack <package-directory>]".into());
        }
        let path = args
            .next()
            .ok_or("check-pack requires a package directory")?;
        if args.next().is_some() {
            return Err("check-pack accepts exactly one package directory".into());
        }
        let manifest =
            framework_core::packages::load_package(std::path::PathBuf::from(path), &mut runtime)?;
        println!(
            "Validated package {} {} (manifest and resource JSON)",
            manifest.id, manifest.version
        );
        return Ok(());
    }
    let text = TextRef {
        owner: "core".into(),
        key: "notification.ready".into(),
        args: BTreeMap::new(),
    };
    let mut host = ConsoleHost;
    host.notify(&runtime.resolve("en-US", &text)?)?;
    host.notify(&runtime.resolve("zh-CN", &text)?)?;
    Ok(())
}
