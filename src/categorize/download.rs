//! Pinned embedding model: cache location, download, size + SHA-256 verification.

use std::io::{IsTerminal, Read, Write};
use std::path::{Path, PathBuf};

use anyhow::{anyhow, bail, ensure, Context, Result};
use sha2::{Digest, Sha256};

/// Hugging Face revision of `BAAI/bge-small-en-v1.5` (research §7).
pub const REVISION: &str = "5c38ec7c405ec4b44b94cc5a9bb96e735b38267a";

/// `(name, sha256, size in bytes)`, in the order `load_files` returns them.
pub const FILES: [(&str, &str, u64); 3] = [
    (
        "config.json",
        "094f8e891b932f2000c92cfc663bac4c62069f5d8af5b5278c4306aef3084750",
        743,
    ),
    (
        "tokenizer.json",
        "d241a60d5e8f04cc1b2b3e9ef7a4921b27bf526d9f6050ab90f9267a1f9e5c66",
        711_396,
    ),
    (
        "model.safetensors",
        "3c9f31665447c8911517620762200d2245a2518d6e7208acc78cd9db317e21ad",
        133_466_304,
    ),
];

/// Lower-case hex encoding.
pub fn hex(d: impl AsRef<[u8]>) -> String {
    d.as_ref().iter().map(|b| format!("{b:02x}")).collect()
}

/// Returns `config.json`, `tokenizer.json` and `model.safetensors` contents, verified.
///
/// `KATALOG_MODEL_DIR` set: read from there, never download. Otherwise read from the
/// cache, downloading (one retry) any file that is missing or fails verification.
pub fn load_files() -> Result<[Vec<u8>; 3]> {
    let override_dir = std::env::var_os("KATALOG_MODEL_DIR").map(PathBuf::from);
    let dir = match &override_dir {
        Some(d) => d.clone(),
        None => model_dir()?,
    };
    let mut out = Vec::with_capacity(FILES.len());
    for (name, sha, size) in FILES {
        let path = dir.join(name);
        let bytes = if override_dir.is_some() {
            read_verified(&path, name, sha, size)?
        } else {
            match read_verified(&path, name, sha, size) {
                Ok(b) => b,
                Err(_) => {
                    std::fs::create_dir_all(&dir)
                        .with_context(|| format!("cannot create {}", dir.display()))?;
                    download(&dir, name, sha, size).or_else(|_| download(&dir, name, sha, size))?;
                    read_verified(&path, name, sha, size)?
                }
            }
        };
        out.push(bytes);
    }
    out.try_into()
        .map_err(|_| anyhow!("model: expected {} files", FILES.len()))
}

fn read_verified(path: &Path, name: &str, sha: &str, size: u64) -> Result<Vec<u8>> {
    let bytes =
        std::fs::read(path).with_context(|| format!("{name}: cannot read {}", path.display()))?;
    ensure!(
        bytes.len() as u64 == size && hex(Sha256::digest(&bytes)) == sha,
        "{name}: size or checksum mismatch"
    );
    Ok(bytes)
}

fn download(dir: &Path, name: &str, sha: &str, size: u64) -> Result<()> {
    let url = format!("https://huggingface.co/BAAI/bge-small-en-v1.5/resolve/{REVISION}/{name}");
    fetch(dir, name, &url, sha, size).map_err(|e| {
        anyhow!(
            "model download failed: {url}: {e:#}\nhint: run with --no-model to categorise by domain rules only"
        )
    })
}

fn fetch(dir: &Path, name: &str, url: &str, sha: &str, size: u64) -> Result<()> {
    let agent: ureq::Agent = ureq::Agent::config_builder()
        .https_only(true)
        .build()
        .into();
    let resp = agent.get(url).call()?;
    // Streamed: `read_to_vec` would cap the body at 10 MB.
    let mut r = resp.into_body().into_reader();
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    let (mut h, mut n, mut buf) = (Sha256::new(), 0u64, vec![0u8; 64 * 1024]);
    let tty = std::io::stderr().is_terminal();
    let mut last_mb = u64::MAX;
    loop {
        let k = r.read(&mut buf)?;
        if k == 0 {
            break;
        }
        n += k as u64;
        ensure!(n <= size, "{name}: larger than expected");
        h.update(&buf[..k]);
        tmp.write_all(&buf[..k])?;
        if tty && n / 1_000_000 != last_mb {
            last_mb = n / 1_000_000;
            eprint!("\rdownloading model {last_mb}/{} MB", size / 1_000_000);
        }
    }
    if tty {
        eprint!("\r\x1b[K");
    }
    ensure!(
        n == size && hex(h.finalize()) == sha,
        "{name}: checksum mismatch"
    );
    tmp.persist(dir.join(name))?;
    Ok(())
}

fn model_dir() -> Result<PathBuf> {
    Ok(cache_root()?.join("bge-small-en-v1.5").join(REVISION))
}

/// `$XDG_CACHE_HOME` or `$HOME/.cache` on Linux, `$HOME/Library/Caches` on macOS, then `katalog`.
pub(crate) fn cache_root() -> Result<PathBuf> {
    let base = if cfg!(target_os = "macos") {
        home()?.join("Library/Caches")
    } else if let Some(x) = std::env::var_os("XDG_CACHE_HOME").filter(|x| !x.is_empty()) {
        PathBuf::from(x)
    } else {
        home()?.join(".cache")
    };
    Ok(base.join("katalog"))
}

fn home() -> Result<PathBuf> {
    match std::env::var_os("HOME").filter(|h| !h.is_empty()) {
        Some(h) => Ok(PathBuf::from(h)),
        None => bail!("HOME is not set; set KATALOG_MODEL_DIR to a model directory"),
    }
}
