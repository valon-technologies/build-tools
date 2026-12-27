use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use serde_json::Value;

fn write(root: &Path, path: &str, source: &str) {
    let file = root.join(path);
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, source).unwrap();
}

fn run(root: &Path) -> Output {
    Command::new(env!("CARGO_BIN_EXE_implicit-reexport"))
        .args(["check", "--format", "json", "--project"])
        .arg(root)
        .output()
        .unwrap()
}

#[test]
fn exempts_a_provider_without_exempting_its_own_imports() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    write(
        root,
        "pyproject.toml",
        "[tool.implicit-reexport]\nprovider-exclude = [\"legacy/**\"]\n",
    );
    write(root, "origin.py", "class Item: ...\n");
    write(root, "provider.py", "from origin import Item\n");
    write(root, "legacy/__init__.py", "");
    write(root, "legacy/provider.py", "from origin import Item\n");
    write(root, "legacy/consumer.py", "from provider import Item\n");
    write(
        root,
        "consumer.py",
        "from legacy.provider import Item\nfrom provider import Item\n",
    );

    let result = run(root);
    assert_eq!(result.status.code(), Some(1), "{result:?}");
    let findings: Value = serde_json::from_slice(&result.stdout).unwrap();
    let findings = findings.as_array().unwrap();
    assert_eq!(findings.len(), 2);
    assert_eq!(findings[0]["path"], "consumer.py");
    assert_eq!(findings[0]["line"], 2);
    assert_eq!(findings[1]["path"], "legacy/consumer.py");
    assert!(
        findings
            .iter()
            .all(|finding| finding["provider"] == "provider")
    );
}

#[test]
fn recognizes_explicit_exports_and_direct_submodules() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    write(
        root,
        "pkg/origin.py",
        "class Alias: ...\nclass Listed: ...\n",
    );
    write(
        root,
        "pkg/__init__.py",
        "from .origin import Alias as Alias, Listed\n__all__ = ['Listed']\n",
    );
    write(
        root,
        "consumer.py",
        "from pkg import Alias, Listed, origin\n",
    );

    let result = run(root);
    assert!(result.status.success(), "{result:?}");
    assert_eq!(&result.stdout, b"[]\n");
}
