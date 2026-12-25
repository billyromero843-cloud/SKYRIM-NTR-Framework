//! Validate with the game loader, without starting a game or creating a save.
use framework_core::game_graph::GameGraphs;
fn main() {
    let Some(dir) = std::env::args_os().nth(1) else {
        eprintln!("Usage: packcheck <directory containing pack folders>");
        std::process::exit(2)
    };
    let path = std::path::Path::new(&dir);
    let (game, errors) = GameGraphs::scan(path);
    if std::env::args_os().nth(2).is_some_and(|a| a == "--json") {
        let packs = game
            .installed_versions()
            .map(|(id, version)| serde_json::json!({"id":id,"version":version}))
            .collect::<Vec<_>>();
        let ok = !packs.is_empty() && errors.is_empty();
        println!(
            "{}",
            serde_json::json!({"ok":ok,"packs":packs,"errors":errors})
        );
        if !ok {
            std::process::exit(1)
        }
        return;
    }
    for error in &errors {
        eprintln!("{error}");
    }
    for (id, version) in game.installed_versions() {
        println!("OK {id} {version}");
    }
    if !errors.is_empty() || game.installed_versions().next().is_none() {
        eprintln!("Validation failed or empty directory: {}", path.display());
        std::process::exit(1);
    }
}
