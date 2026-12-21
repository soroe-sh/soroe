#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

struct Layer {
    directory: &'static str,
    decisions: &'static str,
    must_not_name: &'static [&'static str],
}

const DOMAIN: Layer = Layer {
    directory: "crates/soroe-core/src/domain",
    decisions: "D-0027",
    must_not_name: &[
        "application::",
        "crate::application",
        "infrastructure::",
        "crate::infrastructure",
        "std::{",
        "std as ",
        "extern crate",
        "std::path",
        "std::fs",
        "std::io",
        "std::env",
        "std::process",
        "std::net",
        "std::os",
        "r#",
        "include!",
        "#[path",
    ],
};

const APPLICATION: Layer = Layer {
    directory: "crates/soroe-core/src/application",
    decisions: "D-0027",
    must_not_name: &[
        "infrastructure::",
        "crate::infrastructure",
        "std::{",
        "std as ",
        "extern crate",
        "std::fs",
        "std::io",
        "std::env",
        "std::process",
        "std::net",
        "std::os",
        "r#",
        "include!",
        "#[path",
    ],
};

const SURFACE_OUTSIDE_ITS_COMPOSITION_ROOT: Layer = Layer {
    directory: "crates/soroe-cli/src",
    decisions: "D-0009, D-0027",
    must_not_name: &[
        "infrastructure::",
        "soroe_core::infrastructure",
        "soroe_core::{",
        "std::{",
        "std as ",
        "extern crate",
        "std::fs",
        "std::net",
        "std::os",
        "r#",
        "include!",
        "#[path",
    ],
};

const COMPOSITION_ROOT: &str = "crates/soroe-cli/src/main.rs";

const SURFACE_WITHOUT_A_COMPOSITION_ROOT: Layer = Layer {
    directory: "crates/soroe-mcp/src",
    decisions: "D-0009, D-0027",
    must_not_name: &[
        "infrastructure::",
        "soroe_core::infrastructure",
        "soroe_core::{",
        "std::{",
        "std as ",
        "extern crate",
        "std::fs",
        "std::net",
        "std::env",
        "std::process",
        "std::os",
        "::r#",
        "r#std",
        "r#soroe_core",
        "include!",
        "#[path",
    ],
};

const LOCAL_PAGE: Layer = Layer {
    directory: "crates/soroe-ui/src",
    decisions: "D-0009, D-0027, D-0039",
    must_not_name: &[
        "infrastructure::",
        "soroe_core::infrastructure",
        "soroe_core::{",
        "std::{",
        "std as ",
        "extern crate",
        "std::fs",
        "std::path",
        "std::env",
        "std::process",
        "File::",
        "std::os",
        "r#",
        "include!",
        "#[path",
    ],
};

const HARNESS_HOOKS: Layer = Layer {
    directory: "crates/soroe-hooks/src",
    decisions: "D-0009, D-0027, D-0040",
    must_not_name: &[
        "infrastructure::",
        "soroe_core::infrastructure",
        "soroe_core::{",
        "std::{",
        "std as ",
        "extern crate",
        "std::fs",
        "std::path",
        "std::net",
        "std::env",
        "std::process",
        "File::",
        "std::os",
        "::r#",
        "r#std",
        "r#soroe_core",
        "include!",
        "#[path",
    ],
};

fn repository() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn rust_files_under(directory: &Path, files: &mut Vec<PathBuf>) {
    let mut entries: Vec<PathBuf> = fs::read_dir(directory)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            rust_files_under(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "rs") {
            files.push(path);
        }
    }
}

fn names_it_must_not(source: &str, layer: &Layer) -> Vec<String> {
    source
        .lines()
        .enumerate()
        .flat_map(|(index, line)| {
            layer
                .must_not_name
                .iter()
                .filter(move |forbidden| line.contains(**forbidden))
                .map(move |forbidden| format!("line {}: {forbidden}", index + 1))
        })
        .collect()
}

fn breaches_of(layer: &Layer, exempt: Option<&str>) -> Vec<String> {
    let root = repository();
    let mut files = Vec::new();
    rust_files_under(&root.join(layer.directory), &mut files);
    assert!(!files.is_empty(), "{} holds no Rust file", layer.directory);
    let mut breaches = Vec::new();
    for file in files {
        let relative = file.strip_prefix(&root).unwrap().display().to_string();
        if exempt == Some(relative.as_str()) {
            continue;
        }
        let source = fs::read_to_string(&file).unwrap();
        for breach in names_it_must_not(&source, layer) {
            breaches.push(format!("{relative}, {breach}"));
        }
    }
    breaches
}

fn assert_respected(layer: &Layer, exempt: Option<&str>) {
    let breaches = breaches_of(layer, exempt);
    assert!(
        breaches.is_empty(),
        "{} reaches outwards ({}):\n{}",
        layer.directory,
        layer.decisions,
        breaches.join("\n")
    );
}

#[test]
fn the_domain_depends_on_nothing_but_itself() {
    assert_respected(&DOMAIN, None);
}

#[test]
fn the_application_depends_on_the_domain_and_its_own_ports() {
    assert_respected(&APPLICATION, None);
}

#[test]
fn a_surface_reaches_the_infrastructure_only_where_it_wires_things_together() {
    assert_respected(
        &SURFACE_OUTSIDE_ITS_COMPOSITION_ROOT,
        Some(COMPOSITION_ROOT),
    );
}

#[test]
fn the_mcp_server_reaches_knowledge_only_through_the_application() {
    assert_respected(&SURFACE_WITHOUT_A_COMPOSITION_ROOT, None);
}

#[test]
fn the_local_page_reaches_knowledge_only_through_the_application() {
    assert_respected(&LOCAL_PAGE, None);
}

#[test]
fn the_harness_hooks_reach_knowledge_only_through_the_application_and_do_no_input_or_output() {
    assert_respected(&HARNESS_HOOKS, None);
}

#[test]
fn the_core_depends_on_the_standard_library_only() {
    let output = Command::new(env!("CARGO"))
        .current_dir(repository())
        .args([
            "tree",
            "--package",
            "soroe-core",
            "--edges",
            "normal,build,dev",
            "--prefix",
            "none",
            "--target",
            "all",
            "--offline",
        ])
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "cargo could not resolve soroe-core, so it cannot be shown to depend on the standard library only (D-0036):\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let tree = String::from_utf8_lossy(&output.stdout);
    let dependencies: Vec<&str> = tree
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .filter(|line| !line.starts_with("soroe-core "))
        .collect();
    assert!(
        dependencies.is_empty(),
        "soroe-core depends on more than the standard library (D-0036): {}",
        dependencies.join(", ")
    );
}

#[test]
fn a_forbidden_name_is_found_with_its_line() {
    let source = "use std::fmt;\nuse std::fs;\nuse crate::infrastructure::KnowledgeFiles;\n";
    assert_eq!(
        names_it_must_not(source, &DOMAIN),
        [
            "line 2: std::fs",
            "line 3: infrastructure::",
            "line 3: crate::infrastructure"
        ]
    );
}

#[test]
fn a_grouped_import_cannot_hide_a_forbidden_name() {
    assert_eq!(
        names_it_must_not("use std::{fmt, fs};\n", &DOMAIN),
        ["line 1: std::{"]
    );
}

#[test]
fn a_renamed_standard_library_cannot_hide_a_forbidden_name() {
    for layer in [
        &DOMAIN,
        &APPLICATION,
        &SURFACE_OUTSIDE_ITS_COMPOSITION_ROOT,
        &SURFACE_WITHOUT_A_COMPOSITION_ROOT,
        &LOCAL_PAGE,
        &HARNESS_HOOKS,
    ] {
        assert_eq!(
            names_it_must_not(
                "use std as standard;\nextern crate std as base;\nfn f() { standard::fs::read(\"x\"); }\n",
                layer
            ),
            ["line 1: std as ", "line 2: std as ", "line 2: extern crate"],
            "{}",
            layer.directory
        );
    }
}

#[test]
fn an_allowed_import_is_left_alone() {
    assert_eq!(
        names_it_must_not("use std::collections::{BTreeMap, BTreeSet};\n", &DOMAIN),
        Vec::<String>::new()
    );
}

#[test]
fn the_operating_system_extensions_of_the_standard_library_are_refused() {
    for layer in [
        &DOMAIN,
        &APPLICATION,
        &SURFACE_OUTSIDE_ITS_COMPOSITION_ROOT,
        &SURFACE_WITHOUT_A_COMPOSITION_ROOT,
        &LOCAL_PAGE,
        &HARNESS_HOOKS,
    ] {
        assert_eq!(
            names_it_must_not(
                "fn f() { std::os::unix::fs::symlink(\"a\", \"b\").ok(); }\n",
                layer
            ),
            ["line 1: std::os"],
            "{}",
            layer.directory
        );
    }
}

#[test]
fn a_raw_identifier_cannot_hide_a_forbidden_name() {
    for layer in [
        &DOMAIN,
        &APPLICATION,
        &SURFACE_OUTSIDE_ITS_COMPOSITION_ROOT,
        &LOCAL_PAGE,
    ] {
        assert_eq!(
            names_it_must_not("fn f() { std::r#fs::read(\"x\"); }\n", layer),
            ["line 1: r#"],
            "{}",
            layer.directory
        );
    }
    for layer in [&SURFACE_WITHOUT_A_COMPOSITION_ROOT, &HARNESS_HOOKS] {
        assert_eq!(
            names_it_must_not(
                "fn f() { std::r#fs::read(\"x\"); r#std::io::stdin(); }\n",
                layer
            ),
            ["line 1: ::r#", "line 1: r#std"],
            "{}",
            layer.directory
        );
    }
}

#[test]
fn an_included_file_cannot_hide_a_forbidden_name() {
    for layer in [
        &DOMAIN,
        &APPLICATION,
        &SURFACE_OUTSIDE_ITS_COMPOSITION_ROOT,
        &SURFACE_WITHOUT_A_COMPOSITION_ROOT,
        &LOCAL_PAGE,
        &HARNESS_HOOKS,
    ] {
        assert_eq!(
            names_it_must_not("include!(\"hidden.rs\");\n", layer),
            ["line 1: include!"],
            "{}",
            layer.directory
        );
    }
}

#[test]
fn a_module_loaded_from_another_path_is_refused() {
    for layer in [
        &DOMAIN,
        &APPLICATION,
        &SURFACE_OUTSIDE_ITS_COMPOSITION_ROOT,
        &SURFACE_WITHOUT_A_COMPOSITION_ROOT,
        &LOCAL_PAGE,
        &HARNESS_HOOKS,
    ] {
        assert_eq!(
            names_it_must_not("#[path = \"hidden.rs\"]\nmod hidden;\n", layer),
            ["line 1: #[path"],
            "{}",
            layer.directory
        );
    }
}
