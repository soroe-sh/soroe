#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::fs;
use std::path::{Path, PathBuf};

use soroe_core::application::{
    FoundRoot, NoRoot, RepositoryLayout, RootRequest, Surroundings, find_root,
};
use soroe_core::domain::Standpoint;
use soroe_core::infrastructure::Checkouts;

struct Scratch {
    base: PathBuf,
}

impl Scratch {
    fn new(name: &str) -> Self {
        let base = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("soroe-root-finding-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(&base).unwrap();
        Self {
            base: base.canonicalize().unwrap(),
        }
    }

    fn path(&self, relative: &str) -> PathBuf {
        self.base.join(relative)
    }

    fn make(&self, relative: &str) -> PathBuf {
        let path = self.path(relative);
        fs::create_dir_all(&path).unwrap();
        path
    }

    fn layout(&self) -> Checkouts {
        Checkouts::bounded_by([self.base.clone()])
    }

    fn surroundings(&self, relative: &str) -> Surroundings {
        self.layout().surroundings(&self.path(relative))
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn segments(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| text.to_string()).collect()
}

#[test]
fn the_nearest_working_tree_above_holds_the_directory() {
    let scratch = Scratch::new("nearest");
    scratch.make("repo/.git");
    scratch.make("repo/docs/decisions");
    scratch.make("repo/crates/core/src");
    assert_eq!(
        scratch.surroundings("repo/crates/core/src"),
        Surroundings::Checkout {
            top: scratch.path("repo"),
            below_top: segments(&["crates", "core", "src"]),
        }
    );
    assert_eq!(
        scratch.surroundings("repo"),
        Surroundings::Checkout {
            top: scratch.path("repo"),
            below_top: Vec::new(),
        }
    );
}

#[test]
fn a_worktree_or_a_submodule_marked_by_a_git_file_is_a_working_tree() {
    let scratch = Scratch::new("git-file");
    scratch.make("tree/src");
    fs::write(scratch.path("tree/.git"), "gitdir: /elsewhere\n").unwrap();
    assert_eq!(
        scratch.surroundings("tree/src"),
        Surroundings::Checkout {
            top: scratch.path("tree"),
            below_top: segments(&["src"]),
        }
    );
}

#[test]
fn a_nested_working_tree_stops_the_walk_even_without_knowledge() {
    let scratch = Scratch::new("nested");
    scratch.make("repo/.git");
    scratch.make("repo/docs/decisions");
    scratch.make("repo/vendor/other/.git");
    scratch.make("repo/vendor/other/src");
    assert_eq!(
        scratch.surroundings("repo/vendor/other/src"),
        Surroundings::Checkout {
            top: scratch.path("repo/vendor/other"),
            below_top: segments(&["src"]),
        }
    );
}

#[test]
fn a_git_directory_or_a_bare_repository_has_no_working_tree() {
    let scratch = Scratch::new("bare");
    for relative in [
        "bare.git/objects",
        "bare.git/refs/heads",
        "repo/.git/objects",
        "repo/.git/refs",
    ] {
        scratch.make(relative);
    }
    fs::write(scratch.path("bare.git/HEAD"), "ref: refs/heads/main\n").unwrap();
    fs::write(scratch.path("repo/.git/HEAD"), "ref: refs/heads/main\n").unwrap();
    assert_eq!(
        scratch.surroundings("bare.git/refs/heads"),
        Surroundings::GitDirectory(scratch.path("bare.git"))
    );
    assert_eq!(
        scratch.surroundings("repo/.git/refs"),
        Surroundings::GitDirectory(scratch.path("repo/.git"))
    );
}

#[test]
fn the_walk_stops_below_a_ceiling_and_names_the_knowledge_it_met() {
    let scratch = Scratch::new("ceiling");
    scratch.make("plain/docs/scopes");
    scratch.make("plain/src");
    assert_eq!(
        scratch.surroundings("plain/src"),
        Surroundings::NoCheckout {
            knowledge: Some(scratch.path("plain")),
        }
    );
    scratch.make("above/.git");
    scratch.make("above/below/deep");
    let bounded = Checkouts::bounded_by([scratch.path("above/below")]);
    assert_eq!(
        bounded.surroundings(&scratch.path("above/below/deep")),
        Surroundings::NoCheckout { knowledge: None }
    );
    assert_eq!(
        bounded.surroundings(&scratch.path("above/below")),
        Surroundings::Checkout {
            top: scratch.path("above"),
            below_top: segments(&["below"]),
        }
    );
}

#[test]
fn a_ceiling_that_is_not_absolute_is_ignored() {
    let scratch = Scratch::new("relative-ceiling");
    scratch.make("repo/.git");
    scratch.make("repo/src");
    let layout = Checkouts::bounded_by([scratch.base.clone(), PathBuf::from("repo")]);
    assert!(matches!(
        layout.surroundings(&scratch.path("repo/src")),
        Surroundings::Checkout { .. }
    ));
}

#[test]
fn a_named_directory_is_walked_from_where_it_really_is() {
    let scratch = Scratch::new("named");
    scratch.make("repo/.git");
    scratch.make("repo/src/core");
    let through_parents = scratch.path("repo/src/core/../..");
    assert_eq!(
        scratch.layout().surroundings(&through_parents),
        Surroundings::Checkout {
            top: scratch.path("repo"),
            below_top: Vec::new(),
        }
    );
    assert_eq!(
        find_root(
            &scratch.layout(),
            RootRequest::Named(scratch.path("repo/src"))
        ),
        Err(NoRoot::BelowTheRoot {
            named: scratch.path("repo/src"),
            top: scratch.path("repo"),
        })
    );
    scratch.make("repo/src/docs/decisions");
    assert_eq!(
        find_root(
            &scratch.layout(),
            RootRequest::Named(scratch.path("repo/src"))
        ),
        Ok(FoundRoot {
            directory: scratch.path("repo/src"),
            standpoint: Standpoint::at_the_root(),
        })
    );
}

#[test]
fn a_path_below_the_root_is_split_into_segments() {
    let scratch = Scratch::new("below");
    let root = scratch.make("repo");
    let layout = scratch.layout();
    assert_eq!(
        layout.segments_below(&root, &root.join("docs/README.md")),
        Some(segments(&["docs", "README.md"]))
    );
    assert_eq!(
        layout.segments_below(&root, &root.join("a/../../x")),
        Some(segments(&["a", "..", "..", "x"]))
    );
    assert_eq!(layout.segments_below(&root, &scratch.path("other/x")), None);
}

#[cfg(unix)]
#[test]
fn a_path_through_a_link_to_the_root_is_below_the_root() {
    let scratch = Scratch::new("link");
    let root = scratch.make("repo");
    scratch.make("repo/docs");
    std::os::unix::fs::symlink(&root, scratch.path("alias")).unwrap();
    assert_eq!(
        scratch
            .layout()
            .segments_below(&root, &scratch.path("alias/docs/README.md")),
        Some(segments(&["docs", "README.md"]))
    );
}
