#[path = "../build_support/reviewed_file.rs"]
mod reviewed_file;

use reviewed_file::reviewed_file;
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT: AtomicU64 = AtomicU64::new(0);

struct Temp(PathBuf);
impl Temp {
    fn new() -> Self {
        let path = std::env::temp_dir().canonicalize().unwrap().join(format!(
            "lumendesk-reviewed-files-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::SeqCst)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn make_reviewed_tree(&self) {
        fs::create_dir_all(self.0.join("third-party/notices/nested")).unwrap();
        fs::write(self.0.join("third-party/overrides.json"), "{}").unwrap();
        fs::write(self.0.join("third-party/notices/nested/LICENSE"), "fixture").unwrap();
    }
    fn check(&self, path: &str) -> std::io::Result<PathBuf> {
        reviewed_file(&self.0, Path::new(path))
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn accepts_regular_manifest_and_nested_notice() {
    let temp = Temp::new();
    temp.make_reviewed_tree();
    for path in [
        "third-party/overrides.json",
        "third-party/notices/nested/LICENSE",
    ] {
        assert_eq!(temp.check(path).unwrap(), temp.0.join(path));
    }
}

#[test]
fn rejects_missing_directory_leaf_and_non_relative_paths() {
    let temp = Temp::new();
    temp.make_reviewed_tree();
    for path in [
        "",
        "third-party/notices/nested",
        "third-party/notices/MISSING",
        "third-party/../third-party/overrides.json",
        "third-party/overrides.json/child",
    ] {
        assert!(temp.check(path).is_err(), "accepted {path}");
    }
    assert!(reviewed_file(&temp.0, &temp.0.join("third-party/overrides.json")).is_err());
}

#[cfg(unix)]
#[test]
fn rejects_each_symlink_component_even_when_leaf_is_regular() {
    use std::os::unix::fs::symlink;
    for component in [
        "third-party",
        "third-party/notices",
        "third-party/notices/nested",
        "third-party/notices/nested/LICENSE",
        "third-party/overrides.json",
    ] {
        let temp = Temp::new();
        temp.make_reviewed_tree();
        let path = temp.0.join(component);
        let relocated = temp.0.join("relocated");
        fs::rename(&path, &relocated).unwrap();
        symlink(&relocated, &path).unwrap();
        let leaf = if component.ends_with("overrides.json") {
            "third-party/overrides.json"
        } else {
            "third-party/notices/nested/LICENSE"
        };
        // All paths still resolve to a normal file using metadata() (old check).
        assert!(fs::metadata(temp.0.join(leaf)).unwrap().is_file());
        assert!(temp.check(leaf).is_err(), "accepted link at {component}");
    }
}
