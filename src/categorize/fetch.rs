//! Opt-in page info (`--fetch`, ADR-13): reads only the `<head>` of public pages and
//! returns the meta description, so the model sees more than a bare brand title.
//!
//! Privacy: https only (http is upgraded), no query string, no user:pass, no cookies,
//! no Referer, generic User-Agent; private, loopback and link-local addresses are
//! dropped by the resolver at connect time, so DNS rebinding cannot slip one in;
//! redirects are re-checked hop by hop. A proxy (`--proxy`, else `ALL_PROXY`/`HTTPS_PROXY`)
//! hides the user's IP from sites. Results are cached by URL hash.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::LazyLock;
use std::time::Duration;

use regex::Regex;
use sha2::{Digest, Sha256};
use ureq::config::Config;
use ureq::http::Uri;
use ureq::unversioned::resolver::{DefaultResolver, ResolvedSocketAddrs, Resolver};
use ureq::unversioned::transport::{DefaultConnector, NextTimeout};
use url::{Host, Url};

use super::download;

const MAX_HEAD: u64 = 64 * 1024;
const MAX_REDIRECTS: usize = 3;
const MAX_CHARS: usize = 300;
const WORKERS: usize = 16;
const CACHE_FILE: &str = "page-info.json";
const LOCAL_SUFFIXES: &[&str] = &[".localhost", ".local", ".internal", ".lan", ".home.arpa"];

static META: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?is)<meta\s[^>]*>").unwrap());
static ATTR: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)\b(name|property|content)\s*=\s*(?:"([^"]*)"|'([^']*)')"#).unwrap()
});

/// Description per URL (same order); `None` when skipped, failed or absent.
/// `progress(n)` is called after each URL with the count done so far.
pub fn describe_all(
    urls: &[&str],
    proxy: Option<&ureq::Proxy>,
    progress: impl Fn(usize) + Sync,
) -> Vec<Option<String>> {
    let path = download::cache_root().ok().map(|d| d.join(CACHE_FILE));
    let mut cache: HashMap<String, Option<String>> = path
        .as_ref()
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default();
    let keys: Vec<Option<String>> = urls.iter().map(|u| target(u).map(|t| key(&t))).collect();
    let todo: Vec<usize> = (0..urls.len())
        .filter(|&i| keys[i].as_ref().is_some_and(|k| !cache.contains_key(k)))
        .collect();

    let agent = agent(proxy);
    let (next, done) = (
        AtomicUsize::new(0),
        AtomicUsize::new(urls.len() - todo.len()),
    );
    std::thread::scope(|s| {
        let workers: Vec<_> = (0..WORKERS.min(todo.len()))
            .map(|_| {
                s.spawn(|| {
                    let mut got = Vec::new();
                    loop {
                        let Some(&i) = todo.get(next.fetch_add(1, Ordering::Relaxed)) else {
                            break got;
                        };
                        got.push((i, describe(&agent, urls[i])));
                        progress(done.fetch_add(1, Ordering::Relaxed) + 1);
                    }
                })
            })
            .collect();
        for w in workers {
            for (i, d) in w.join().expect("fetch worker panicked") {
                cache.insert(keys[i].clone().expect("todo has keys"), d);
            }
        }
    });
    if let (Some(p), false) = (&path, todo.is_empty()) {
        // The cache only saves time; a failed write must not fail the run.
        let _ = save(p, &cache);
    }
    keys.iter()
        .map(|k| k.as_ref().and_then(|k| cache.get(k).cloned().flatten()))
        .collect()
}

/// Cache key: SHA-256 of the stripped URL, so the file holds no bookmark URLs.
/// shortcut: entries (failures too) never expire; delete the file to refetch.
fn key(target: &Url) -> String {
    download::hex(Sha256::digest(target.as_str()))
}

/// Atomic write; `NamedTempFile` is created 0600, so the file is readable only by the user.
fn save(path: &std::path::Path, cache: &HashMap<String, Option<String>>) -> anyhow::Result<()> {
    let dir = path.parent().expect("cache file has a parent");
    std::fs::create_dir_all(dir)?;
    let mut tmp = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(&mut tmp, cache)?;
    tmp.flush()?;
    tmp.persist(path)?;
    Ok(())
}

fn agent(proxy: Option<&ureq::Proxy>) -> ureq::Agent {
    let mut config = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(0) // followed by hand so every hop passes `target`
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(5)))
        .user_agent("Mozilla/5.0 (compatible; katalog)")
        .accept("text/html");
    if let Some(p) = proxy {
        config = config.proxy(Some(p.clone()));
    }
    ureq::Agent::with_parts(config.build(), DefaultConnector::new(), PublicOnly)
}

/// Resolves like ureq, then keeps only public addresses, so the address checked is the
/// address connected to. The configured proxy (often 127.0.0.1) is the user's choice and
/// passes through; behind a proxy, the proxy resolves targets and `target`'s name checks apply.
/// shortcut: `ureq::unversioned` may change in a minor ureq release; Cargo.lock pins it.
#[derive(Debug)]
struct PublicOnly;

impl Resolver for PublicOnly {
    fn resolve(
        &self,
        uri: &Uri,
        config: &Config,
        timeout: NextTimeout,
    ) -> Result<ResolvedSocketAddrs, ureq::Error> {
        let all = DefaultResolver::default().resolve(uri, config, timeout)?;
        if config.proxy().is_some_and(|p| uri.host() == Some(p.host())) {
            return Ok(all);
        }
        let mut out = self.empty();
        for a in all.iter().filter(|a| global(a.ip())) {
            out.push(*a);
        }
        if out.is_empty() {
            Err(ureq::Error::HostNotFound)
        } else {
            Ok(out)
        }
    }
}

fn describe(agent: &ureq::Agent, url: &str) -> Option<String> {
    let mut u = target(url)?;
    for _ in 0..=MAX_REDIRECTS {
        let resp = agent.get(u.as_str()).call().ok()?;
        let status = resp.status();
        if status.is_redirection() {
            let loc = resp.headers().get("location")?.to_str().ok()?;
            u = target(u.join(loc).ok()?.as_str())?;
            continue;
        }
        let html = resp
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .is_some_and(|t| t.to_ascii_lowercase().contains("html"));
        if !status.is_success() || !html {
            return None;
        }
        return summarise(&read_head(resp.into_body().into_reader()));
    }
    None
}

/// The URL to request, stripped for privacy, or `None` if it must not be contacted.
fn target(url: &str) -> Option<Url> {
    let mut u = Url::parse(url.trim()).ok()?;
    if !matches!(u.scheme(), "http" | "https") {
        return None;
    }
    u.set_scheme("https").ok()?;
    u.set_username("").ok()?;
    u.set_password(None).ok()?;
    u.set_query(None);
    u.set_fragment(None);
    let ok = match u.host()? {
        Host::Ipv4(ip) => global(IpAddr::V4(ip)),
        Host::Ipv6(ip) => global(IpAddr::V6(ip)),
        Host::Domain(d) => {
            let d = d.trim_end_matches('.').to_ascii_lowercase();
            // Addresses are checked by `PublicOnly` at connect time.
            d.contains('.') && d != "localhost" && !LOCAL_SUFFIXES.iter().any(|s| d.ends_with(s))
        }
    };
    ok.then_some(u)
}

/// Publicly routable. shortcut: hand-rolled because `IpAddr::is_global` is unstable;
/// switch to it once stable.
fn global(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(v4) => global_v4(v4),
        IpAddr::V6(v6) => match v6.to_ipv4_mapped() {
            Some(v4) => global_v4(v4),
            None => global_v6(v6),
        },
    }
}

fn global_v4(ip: Ipv4Addr) -> bool {
    let [a, b, c, _] = ip.octets();
    !(ip.is_private()
        || ip.is_loopback()
        || ip.is_link_local()
        || ip.is_unspecified()
        || ip.is_broadcast()
        || ip.is_documentation()
        || ip.is_multicast()
        || a == 0
        || (a == 100 && (64..128).contains(&b)) // CGNAT 100.64/10
        || (a == 192 && b == 0 && c == 0) // 192.0.0/24
        || (a == 198 && (18..20).contains(&b)) // benchmarking 198.18/15
        || a >= 240)
}

fn global_v6(ip: Ipv6Addr) -> bool {
    let s0 = ip.segments()[0];
    !(ip.is_loopback()
        || ip.is_unspecified()
        || ip.is_multicast()
        || (s0 & 0xfe00) == 0xfc00 // unique local fc00::/7
        || (s0 & 0xffc0) == 0xfe80 // link-local fe80::/10
        || (s0 == 0x2001 && ip.segments()[1] == 0x0db8)) // documentation
}

/// Bytes up to `</head>` or `<body>`, capped at `MAX_HEAD`; the rest is never downloaded.
fn read_head(r: impl Read) -> String {
    let (mut r, mut buf, mut chunk) = (r.take(MAX_HEAD), Vec::new(), [0u8; 8192]);
    while let Ok(n @ 1..) = r.read(&mut chunk) {
        buf.extend_from_slice(&chunk[..n]);
        let lower = buf.to_ascii_lowercase();
        if lower
            .windows(7)
            .any(|w| w == b"</head>" || w.starts_with(b"<body"))
        {
            break;
        }
    }
    String::from_utf8_lossy(&buf).into_owned()
}

/// `<meta name="description">`, else `og:description`; whitespace collapsed, capped.
fn summarise(head: &str) -> Option<String> {
    let (mut desc, mut og) = (None, None);
    for tag in META.find_iter(head) {
        let (mut key, mut content) = (String::new(), None);
        for c in ATTR.captures_iter(tag.as_str()) {
            let v = c.get(2).or(c.get(3)).map_or("", |m| m.as_str());
            if c[1].eq_ignore_ascii_case("content") {
                content = Some(v);
            } else {
                key = v.to_ascii_lowercase();
            }
        }
        match (key.as_str(), content) {
            ("description", Some(c)) if desc.is_none() => desc = Some(c),
            ("og:description", Some(c)) if og.is_none() => og = Some(c),
            _ => {}
        }
    }
    let text = html_escape::decode_html_entities(desc.or(og)?).into_owned();
    let text: String = text
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(MAX_CHARS)
        .collect();
    (!text.is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_strips_private_parts_and_upgrades_to_https() {
        let u = target("http://user:pw@93.184.215.14/a/b?token=x#frag").unwrap();
        assert_eq!(u.as_str(), "https://93.184.215.14/a/b");
    }

    #[test]
    fn target_refuses_local_and_non_web() {
        for url in [
            "http://localhost/admin",
            "https://router/",
            "https://nas.local/",
            "https://app.internal/",
            "http://127.0.0.1/",
            "http://10.0.0.1/",
            "http://192.168.1.1/",
            "http://169.254.169.254/latest/meta-data",
            "http://100.64.0.1/",
            "http://[::1]/",
            "http://[fd00::1]/",
            "http://[fe80::1]/",
            "http://[::ffff:192.168.1.1]/",
            "ftp://ftp.example.com/",
            "file:///etc/passwd",
            "javascript:alert(1)",
        ] {
            assert!(target(url).is_none(), "{url}");
        }
    }

    #[test]
    fn resolver_drops_private_addresses() {
        let uri: Uri = "https://localhost/".parse().unwrap();
        let got = PublicOnly.resolve(&uri, &Config::default(), NextTimeout::default());
        assert!(matches!(got, Err(ureq::Error::HostNotFound)), "{got:?}");
    }

    #[test]
    fn summarise_prefers_description_then_og() {
        let h = r#"<meta property="og:description" content="OG"><META CONTENT='Real &amp; good'
            NAME="Description">"#;
        assert_eq!(summarise(h).as_deref(), Some("Real & good"));
        let h = r#"<meta property="og:description" content="  Only   og  ">"#;
        assert_eq!(summarise(h).as_deref(), Some("Only og"));
        assert_eq!(summarise("<title>x</title>"), None);
        assert_eq!(summarise(r#"<meta name="description" content="  ">"#), None);
    }

    #[test]
    fn summarise_caps_length() {
        let h = format!(r#"<meta name="description" content="{}">"#, "é".repeat(500));
        assert_eq!(summarise(&h).unwrap().chars().count(), MAX_CHARS);
    }

    #[test]
    fn read_head_stops_at_end_of_head() {
        let page = format!("<head><title>t</title></head>{}", "x".repeat(200_000));
        let head = read_head(page.as_bytes());
        assert!(head.len() < 8192 + 1, "read {} bytes", head.len());
        assert!(read_head("y".repeat(200_000).as_bytes()).len() as u64 <= MAX_HEAD);
    }
}
