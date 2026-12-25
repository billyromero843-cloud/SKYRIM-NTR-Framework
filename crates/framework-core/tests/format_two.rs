use framework_core::{Runtime, packages::load_package};
use std::{fs, path::Path};

#[test]
fn invalid_definitions_never_replace_valid_graphs() {
    let original = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/samples/author.inn");
    let parent = std::env::temp_dir().join(format!(
        "ntr-validate-v2-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let root = parent.join("author.inn");
    fs::create_dir_all(&root).unwrap();
    for file in fs::read_dir(&original).unwrap() {
        let file = file.unwrap();
        fs::copy(file.path(), root.join(file.file_name())).unwrap();
    }
    let mut runtime = Runtime::default();
    load_package(&root, &mut runtime).unwrap();
    let graph = runtime.graph("author.inn:conversation").cloned().unwrap();
    for (file, a, b) in [
        ("events.json", "\"defer\": {", "\"unreachable\": {"),
        (
            "events.json",
            "\"sourceEvent\": \"author.inn:meeting\"",
            "\"sourceEvent\": \"missing:meeting\"",
        ),
        ("events.json", "\"absenceHours\"", "\"absenseHours\""),
        ("events.json", "\"min\": 60", "\"min\": 110"),
        (
            "events.json",
            "\"cooldownHours\": 72",
            "\"cooldownHours\": -1",
        ),
        ("materials.json", "\"key\": \"desk\"", "\"key\": \"absent\""),
        ("materials.json", "\"adult\": true", "\"adult\": false"),
        (
            "conversation.json",
            "\"slot\": \"subject\"",
            "\"slot\": \"typo\"",
        ),
        ("manifest.json", "\"definitions\"", "\"definitons\""),
    ] {
        let data = fs::read_to_string(original.join(file)).unwrap();
        assert!(data.contains(a));
        fs::write(root.join(file), data.replace(a, b)).unwrap();
        assert!(load_package(&root, &mut runtime).is_err(), "accepted {b}");
        assert_eq!(runtime.graph("author.inn:conversation"), Some(&graph));
        fs::write(root.join(file), data).unwrap();
    }
    fs::remove_dir_all(parent).unwrap();
}
