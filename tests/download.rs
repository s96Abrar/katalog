use std::fs;

use katalog::categorize::download::{self, hex, FILES, REVISION};
use sha2::{Digest, Sha256};

fn assert_verified(files: &[Vec<u8>; 3]) {
    for (bytes, (_, sha, size)) in files.iter().zip(FILES) {
        assert_eq!(bytes.len() as u64, size);
        assert_eq!(hex(Sha256::digest(bytes)), sha);
    }
}

#[test]
fn hex_of_sha256_abc() {
    assert_eq!(
        hex(Sha256::digest(b"abc")),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
}

#[test]
fn model_dir_with_wrong_config_is_an_error_naming_the_file() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("config.json"), b"{}").unwrap();
    std::env::set_var("KATALOG_MODEL_DIR", dir.path());
    let err = download::load_files().unwrap_err();
    std::env::remove_var("KATALOG_MODEL_DIR");
    assert!(format!("{err:#}").contains("config.json"), "{err:#}");
}

/// Needs network (~133 MB from Hugging Face). Run: `cargo test --test download -- --ignored`
#[test]
#[ignore = "downloads ~133 MB from Hugging Face"]
fn downloads_then_repairs_corrupt_cache() {
    let home = tempfile::tempdir().unwrap();
    std::env::set_var("HOME", home.path());
    std::env::set_var("XDG_CACHE_HOME", home.path().join("xdg"));
    std::env::remove_var("KATALOG_MODEL_DIR");

    let base = if cfg!(target_os = "macos") {
        home.path().join("Library/Caches")
    } else {
        home.path().join("xdg")
    };
    let cached = base.join("katalog/bge-small-en-v1.5").join(REVISION);

    assert_verified(&download::load_files().expect("first load downloads"));

    fs::write(cached.join("config.json"), b"junk").unwrap();
    assert_verified(&download::load_files().expect("second load re-downloads"));
}
