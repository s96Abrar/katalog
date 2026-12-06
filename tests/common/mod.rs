use std::path::PathBuf;

use katalog::model::Bookmark;

fn fixtures_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// Raw bytes of `tests/fixtures/<name>` (file name with extension).
pub fn fixture(name: &str) -> Vec<u8> {
    std::fs::read(fixtures_dir().join(name)).expect("fixture exists")
}

/// Frozen expected bookmarks `tests/fixtures/expected/<name>.json` (name without extension).
pub fn expected(name: &str) -> Vec<Bookmark> {
    let path = fixtures_dir().join("expected").join(format!("{name}.json"));
    let bytes = std::fs::read(path).expect("expected file exists");
    serde_json::from_slice(&bytes).expect("expected file is a Bookmark array")
}
