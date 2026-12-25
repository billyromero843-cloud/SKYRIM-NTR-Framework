//! Validate with the game loader, without starting a game or creating a save.
use framework_core::{
    Runtime,
    game_graph::GameGraphs,
    packages::{diagnostics, load_package},
};
use serde_json::json;
fn main() {
    let Some(dir) = std::env::args_os().nth(1) else {
        eprintln!("Usage: packcheck <pack folder or parent directory> [--json]");
        std::process::exit(2)
    };
    let path = std::path::Path::new(&dir);
    let (packs, mut errors) = if path.join("manifest.json").is_file() {
        match load_package(
            path.canonicalize().unwrap_or_else(|_| path.to_owned()),
            &mut Runtime::default(),
        ) {
            Ok(m) => (vec![json!({"id":m.id,"version":m.version})], vec![]),
            Err(e) => (vec![], vec![format!("{}: {e}", path.display())]),
        }
    } else {
        let (game, errors) = GameGraphs::scan(path);
        (
            game.installed_versions()
                .map(|(id, version)| json!({"id":id,"version":version}))
                .collect(),
            errors,
        )
    };
    if packs.is_empty() && errors.is_empty() {
        errors.push(format!(
            "{}: 未找到内容包 / No packs found. Select a manifest folder or its parent.",
            path.display()
        ));
    }
    let diagnostics = diagnostics::check(path, &errors);
    let mut warnings = vec![];
    for d in &diagnostics {
        if d.severity == "warning" {
            warnings.push(d.to_string())
        } else {
            errors.push(d.to_string())
        }
    }
    let ok = errors.is_empty();
    if std::env::args_os().nth(2).is_some_and(|a| a == "--json") {
        println!(
            "{}",
            json!({"ok":ok,"packs":packs,"errors":errors,"warnings":warnings,"diagnostics":diagnostics})
        );
        if !ok {
            std::process::exit(1)
        }
        return;
    }
    for error in errors.iter().chain(&warnings) {
        eprintln!("{error}");
    }
    for p in packs {
        println!(
            "{} {} {}",
            if ok { "OK" } else { "Loaded" },
            p["id"].as_str().unwrap(),
            p["version"].as_str().unwrap()
        );
    }
    if !ok {
        eprintln!("验证失败 / Validation failed: {}", path.display());
        std::process::exit(1);
    }
}
