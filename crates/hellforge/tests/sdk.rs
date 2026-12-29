//! The features `sdk-1` and later, against HellForge's header and against what the docs say.

use std::fs;
use std::path::{Path, PathBuf};

use hellforge::sys::HF_MOD_SDK_VERSION;

/// What is only for a later SDK as a whole, so that its functions of the same one do not say so again.
const MODULES: [(&str, u32); 9] = [
    ("armory.rs", 22),
    ("content/boosters.rs", 21),
    ("content/placing.rs", 23),
    ("coop.rs", 16),
    ("shots.rs", 11),
    ("ui/mod.rs", 19),
    ("ui/tab.rs", 23),
    ("world/effect.rs", 22),
    ("world/find.rs", 22),
];

fn source(file: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(file);
    fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()))
}

#[test]
fn each_sdk_has_a_feature_that_turns_on_the_one_before() {
    let manifest = source("Cargo.toml");
    let has = |line: &str| assert!(manifest.lines().any(|found| found == line), "Cargo.toml has no {line}");
    has("sdk-1 = []");
    (2..=HF_MOD_SDK_VERSION).for_each(|sdk| has(&format!("sdk-{sdk} = [\"sdk-{}\"]", sdk - 1)));
    has(&format!("nightly = [\"sdk-{HF_MOD_SDK_VERSION}\"]"));
    assert!(!manifest.contains(&format!("sdk-{}", HF_MOD_SDK_VERSION + 1)), "a feature for an SDK that is not there");
}

#[test]
fn modules_for_a_later_sdk_have_its_feature() {
    for (file, sdk) in MODULES {
        let (parent, name) = match file.trim_end_matches("/mod.rs").trim_end_matches(".rs").split_once('/') {
            Some(("world", name)) => ("world.rs".to_owned(), name),
            Some((parent, name)) => (format!("{parent}/mod.rs"), name),
            None => ("lib.rs".to_owned(), file.split(['.', '/']).next().unwrap()),
        };
        let declaration = format!("#[cfg(feature = \"sdk-{sdk}\")]\n");
        let parent = source(&format!("src/{parent}"));
        let found = ["", "pub "].iter().any(|public| parent.contains(&format!("{declaration}{public}mod {name};")));
        assert!(found, "{name} is there without sdk-{sdk}");
    }
}

/// `Needs mod SDK 6.`, also where the line breaks in it.
fn needed(docs: &str) -> Option<u32> {
    let (_, rest) = docs.split_once("Needs mod SDK ")?;
    rest.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

/// The `N` of an `sdk-N` or a `since(N)`.
fn gate(code: &str) -> Option<u32> {
    let (_, rest) = code.split_once("\"sdk-").or_else(|| code.split_once("since("))?;
    rest.split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

#[test]
fn what_needs_an_sdk_has_its_feature() {
    let exports = source("src/content/mod.rs");
    // The feature before the `pub use` that has the name.
    let export = |name: &str| {
        let named = |list: &str| list.split(|c: char| !c.is_alphanumeric()).any(|word| word == name);
        let (list, before) = exports
            .match_indices("pub use ")
            .map(|(at, _)| (exports[at..].split(';').next().unwrap_or_default(), &exports[..at]))
            .find(|(list, _)| named(list))?;
        assert!(!list.is_empty());
        before.trim_end().lines().last().and_then(gate)
    };

    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files: Vec<PathBuf> = vec![root.clone()];
    let (mut checked, mut wrong) = (0, Vec::new());
    while let Some(path) = files.pop() {
        if path.is_dir() {
            files.extend(fs::read_dir(&path).unwrap().map(|entry| entry.unwrap().path()));
            continue;
        }
        let file = path.strip_prefix(&root).unwrap().to_str().unwrap().replace('\\', "/");
        let whole = MODULES.iter().find(|(module, _)| *module == file).map_or(1, |(_, sdk)| *sdk);
        let (mut docs, mut code) = (String::new(), String::new());
        for (number, line) in fs::read_to_string(&path).unwrap().lines().enumerate() {
            let line = line.trim();
            if let Some(doc) = line.strip_prefix("///") {
                docs += doc;
                continue;
            }
            code += line;
            if line.starts_with("#[") {
                continue;
            }
            let found = match line.strip_prefix("def ") {
                Some(name) => export(name.trim_end_matches(';')),
                None => gate(&code),
            };
            // Of what has no docs, only a function has to say it.
            if needed(&docs).is_some() || code.contains("since(") {
                checked += 1;
                if found.unwrap_or(whole).max(whole) != needed(&docs).unwrap_or(0) {
                    wrong.push(format!("{file}:{}: {line}: docs {:?}, feature {found:?}", number + 1, needed(&docs)));
                }
            }
            docs.clear();
            code.clear();
        }
    }
    assert!(checked > 150, "only {checked} were found");
    assert!(wrong.is_empty(), "the docs and the features differ:\n{}", wrong.join("\n"));
}
