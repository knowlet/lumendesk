//! Generates the notice-override table from `third-party/overrides.json`, the
//! reviewed manifest, so the table and its source of truth cannot drift.

use std::{env, fmt::Write as _, fs, path::Path};

fn main() {
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").unwrap();
    let third_party = Path::new(&manifest_dir).join("third-party");
    let manifest_path = third_party.join("overrides.json");
    println!("cargo:rerun-if-changed={}", manifest_path.display());

    let manifest: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(&manifest_path).unwrap()).unwrap();
    let text = |value: &serde_json::Value, key: &str| -> String {
        let s = value[key]
            .as_str()
            .unwrap_or_else(|| panic!("overrides.json: `{key}` must be a string"));
        format!("{s:?}")
    };

    // lookup() only matches crates.io registry identities.
    const REGISTRY: &str = "registry+https://github.com/rust-lang/crates.io-index";
    let mut out = String::from("static OVERRIDES: &[Override] = &[\n");
    for entry in manifest["entries"].as_array().unwrap() {
        assert_eq!(
            entry["source"], REGISTRY,
            "overrides.json: non-registry source"
        );
        write!(
            out,
            "Override {{ name: {}, version: {}, license: {}, checksum: {}, notices: &[",
            text(entry, "name"),
            text(entry, "version"),
            text(entry, "declared_license"),
            text(entry, "archive_sha256"),
        )
        .unwrap();
        for notice in entry["notice_files"].as_array().unwrap() {
            let relative = notice["file"].as_str().unwrap();
            assert!(
                relative.starts_with("notices/") && !relative.contains(".."),
                "overrides.json: notice file {relative} must stay under third-party/notices"
            );
            let file = third_party.join(relative);
            let meta = std::fs::symlink_metadata(&file)
                .unwrap_or_else(|_| panic!("missing notice file {}", file.display()));
            assert!(
                meta.file_type().is_file(),
                "notice file {} must be a regular file, not a symlink",
                file.display()
            );
            println!("cargo:rerun-if-changed={}", file.display());
            write!(
                out,
                "Notice {{ path: {}, bytes: include_bytes!(concat!(env!(\"CARGO_MANIFEST_DIR\"), \"/third-party/\", {:?})), provenance: {} }},",
                text(notice, "archive_path"),
                relative,
                text(notice, "url"),
            )
            .unwrap();
        }
        out.push_str("], review: &[");
        let review = entry["remaining_review"]
            .as_array()
            .expect("overrides.json: `remaining_review` must be an array");
        for note in review {
            write!(out, "{:?},", note.as_str().unwrap()).unwrap();
        }
        out.push_str("] },\n");
    }
    out.push_str("];\n");

    fs::write(
        Path::new(&env::var("OUT_DIR").unwrap()).join("license_overrides.rs"),
        out,
    )
    .unwrap();
}
