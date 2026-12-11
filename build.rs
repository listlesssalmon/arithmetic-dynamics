// Bind checkpoints to search code and inputs. The fingerprint detects local
// changes; it is neither a signature nor proof of how a run was produced.
use std::{
    fs,
    path::{Path, PathBuf},
};

include!("src/fingerprint.rs");

fn sources(directory: &Path, entries: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).expect("read source directory") {
        let path = entry.expect("read source path").path();
        if path.is_dir() {
            sources(&path, entries);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            entries.push(path);
        }
    }
}

fn main() {
    let mut paths: Vec<PathBuf> = [
        "Cargo.toml",
        "Cargo.lock",
        "build.rs",
        "data/pte.tsv",
        "data/extra-pte.tsv",
        "data/cycles-sets.tsv",
        "data/tails-sets.tsv",
    ]
    .into_iter()
    .map(PathBuf::from)
    .collect();
    sources(Path::new("src"), &mut paths);
    paths.sort();
    println!("cargo:rerun-if-changed=src");
    let mut encoded = Vec::new();
    for path in paths {
        println!("cargo:rerun-if-changed={}", path.display());
        let bytes = fs::read(path).expect("read fingerprint input");
        encoded.extend_from_slice(&(bytes.len() as u64).to_le_bytes());
        encoded.extend_from_slice(&bytes);
    }
    for key in ["TARGET", "PROFILE", "CARGO_FEATURE_MANUSCRIPT_CERTIFICATES"] {
        encoded.extend_from_slice(std::env::var(key).unwrap_or_default().as_bytes());
        encoded.push(0);
    }
    println!(
        "cargo:rustc-env=SEARCH_BUILD_ID={:016x}",
        fingerprint(&encoded)
    );
}
