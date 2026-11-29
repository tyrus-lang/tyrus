use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::{HashMap, HashSet};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

pub(super) const LUCIDE_STATIC_VERSION: &str = "1.75.0";
const INDEX_URL: &str = "https://unpkg.com/lucide-static@1.75.0/icons/?meta";
const PACKAGE_URL: &str = "https://unpkg.com/lucide-static@1.75.0/icons/";
const MAX_INDEX_BYTES: usize = 16 * 1024 * 1024;
const MAX_ICON_BYTES: usize = 64 * 1024;
const MAX_ICON_COUNT: usize = 10_000;
static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Deserialize)]
struct IconIndex {
    package: String,
    version: String,
    prefix: String,
    files: Vec<IconFile>,
}

#[derive(Debug, Deserialize)]
struct IconFile {
    path: String,
    size: usize,
    #[serde(rename = "type")]
    content_type: String,
    integrity: String,
}

pub(super) fn load_icons(
    slugs: impl IntoIterator<Item = String>,
) -> Result<HashMap<String, String>, String> {
    let mut slugs = slugs
        .into_iter()
        .collect::<HashSet<_>>()
        .into_iter()
        .collect::<Vec<_>>();
    slugs.sort();
    if slugs.is_empty() {
        return Ok(HashMap::new());
    }
    let cache = cache_dir()?;
    secure_cache_dir(&cache)?;
    let index = load_index(&cache)?;
    let files = index
        .files
        .into_iter()
        .map(|file| (file.path.clone(), file))
        .collect::<HashMap<_, _>>();
    if let Some(icons) = read_all_cached_icons(&slugs, &cache, &files)? {
        return Ok(icons);
    }
    let mut icons = HashMap::with_capacity(slugs.len());
    for slug in slugs {
        validate_slug(&slug)?;
        let metadata = icon_metadata(&files, &slug)?;
        let integrity = parse_sha256_integrity(&metadata.integrity)?;
        let icon = load_icon(&cache, &slug, metadata, &integrity)?;
        icons.insert(slug, icon);
    }
    Ok(icons)
}

fn icon_metadata<'a>(
    files: &'a HashMap<String, IconFile>,
    slug: &str,
) -> Result<&'a IconFile, String> {
    validate_slug(slug)?;
    let path = format!("/icons/{slug}.svg");
    files
        .get(&path)
        .ok_or_else(|| format!("Lucide icon `{slug}` does not exist in v{LUCIDE_STATIC_VERSION}"))
}

fn read_all_cached_icons(
    slugs: &[String],
    cache: &Path,
    files: &HashMap<String, IconFile>,
) -> Result<Option<HashMap<String, String>>, String> {
    let mut icons = HashMap::with_capacity(slugs.len());
    for slug in slugs {
        let metadata = icon_metadata(files, slug)?;
        if metadata.content_type != "image/svg+xml"
            || metadata.size == 0
            || metadata.size > MAX_ICON_BYTES
        {
            return Err(format!(
                "Lucide metadata for `{slug}` has an invalid type or size"
            ));
        }
        let integrity = parse_sha256_integrity(&metadata.integrity)?;
        let path = cache.join(format!("{slug}.svg"));
        let Some(svg) = read_cached_icon(&path, slug, metadata, &integrity)? else {
            return Ok(None);
        };
        icons.insert(slug.clone(), svg);
    }
    Ok(Some(icons))
}

fn cache_dir() -> Result<PathBuf, String> {
    let base = directories::BaseDirs::new().ok_or_else(|| {
        "could not determine the user cache directory for Lucide icons".to_string()
    })?;
    Ok(base
        .cache_dir()
        .join("tyrus")
        .join("icons")
        .join(format!("lucide-static-{LUCIDE_STATIC_VERSION}")))
}

fn secure_cache_dir(path: &Path) -> Result<(), String> {
    fs::create_dir_all(path)
        .map_err(|error| format!("could not create the Lucide cache: {error}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700))
            .map_err(|error| format!("could not secure the Lucide cache: {error}"))?;
    }
    Ok(())
}

fn load_index(cache: &Path) -> Result<IconIndex, String> {
    let path = cache.join("icons-index.json");
    if let Ok(bytes) = fs::read(&path) {
        if let Ok(index) = parse_index(&bytes) {
            return Ok(index);
        }
        let _ = fs::remove_file(&path);
    }
    retry_network(|| fetch_index(&path))
}

fn parse_index(bytes: &[u8]) -> Result<IconIndex, String> {
    if bytes.len() > MAX_INDEX_BYTES {
        return Err("Lucide icon index exceeds the 16 MiB limit".into());
    }
    let index: IconIndex = serde_json::from_slice(bytes)
        .map_err(|_| "Lucide icon index is not valid JSON".to_string())?;
    if index.package != "lucide-static"
        || index.version != LUCIDE_STATIC_VERSION
        || index.prefix != "/icons/"
    {
        return Err(
            "Lucide icon index package, version, or prefix does not match the pinned release"
                .into(),
        );
    }
    if index.files.len() > MAX_ICON_COUNT {
        return Err("Lucide icon index contains too many files".into());
    }
    Ok(index)
}

fn fetch_index(destination: &Path) -> Result<IconIndex, String> {
    eprintln!("note: downloading Lucide v{LUCIDE_STATIC_VERSION} icon index from UNPKG");
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("could not start the Lucide downloader: {error}"))?;
    let bytes = runtime.block_on(async { request_bytes(INDEX_URL, MAX_INDEX_BYTES).await })?;
    let index = parse_index(&bytes)?;
    atomic_write(destination, &bytes)?;
    Ok(index)
}

fn load_icon(
    cache: &Path,
    slug: &str,
    metadata: &IconFile,
    expected: &[u8; 32],
) -> Result<String, String> {
    if metadata.content_type != "image/svg+xml"
        || metadata.size == 0
        || metadata.size > MAX_ICON_BYTES
    {
        return Err(format!(
            "Lucide metadata for `{slug}` has an invalid type or size"
        ));
    }
    let destination = cache.join(format!("{slug}.svg"));
    if let Some(svg) = read_cached_icon(&destination, slug, metadata, expected)? {
        return Ok(svg);
    }
    retry_network(|| fetch_icon(slug, metadata, expected, &destination))
}

fn read_cached_icon(
    path: &Path,
    slug: &str,
    metadata: &IconFile,
    expected: &[u8; 32],
) -> Result<Option<String>, String> {
    let Ok(bytes) = fs::read(path) else {
        return Ok(None);
    };
    if bytes.len() != metadata.size || Sha256::digest(&bytes).as_slice() != expected {
        let _ = fs::remove_file(path);
        return Ok(None);
    }
    let svg = String::from_utf8(bytes)
        .map_err(|_| format!("cached Lucide icon `{slug}` is not valid UTF-8"))?;
    if super::lucide::parse_lucide_svg(&svg).is_err() {
        let _ = fs::remove_file(path);
        return Ok(None);
    }
    Ok(Some(svg))
}

fn fetch_icon(
    slug: &str,
    metadata: &IconFile,
    expected: &[u8; 32],
    destination: &Path,
) -> Result<String, String> {
    let url = format!("{PACKAGE_URL}{slug}.svg");
    eprintln!(
        "note: downloading Lucide icon `{slug}` ({} bytes)",
        metadata.size
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|error| format!("could not start the Lucide downloader: {error}"))?;
    let bytes = runtime.block_on(async { request_bytes(&url, MAX_ICON_BYTES).await })?;
    if bytes.len() != metadata.size {
        return Err(format!(
            "Lucide icon `{slug}` size does not match its verified index metadata"
        ));
    }
    if Sha256::digest(&bytes).as_slice() != expected {
        return Err(format!(
            "Lucide icon `{slug}` SHA-256 does not match its verified index metadata"
        ));
    }
    let svg =
        String::from_utf8(bytes).map_err(|_| format!("Lucide icon `{slug}` is not valid UTF-8"))?;
    super::lucide::parse_lucide_svg(&svg)
        .map_err(|error| format!("Lucide icon `{slug}` failed SVG validation: {error}"))?;
    atomic_write(destination, svg.as_bytes())?;
    Ok(svg)
}

fn atomic_write(destination: &Path, bytes: &[u8]) -> Result<(), String> {
    let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let temporary =
        destination.with_extension(format!("{}.{}.download", std::process::id(), sequence));
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)
        .map_err(|error| format!("could not create a temporary Lucide cache file: {error}"))?;
    let result = (|| {
        file.write_all(bytes)
            .map_err(|error| format!("could not write a Lucide cache file: {error}"))?;
        file.sync_all()
            .map_err(|error| format!("could not flush a Lucide cache file: {error}"))?;
        drop(file);
        fs::rename(&temporary, destination)
            .map_err(|error| format!("could not install a Lucide cache file: {error}"))
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}

fn validate_slug(slug: &str) -> Result<(), String> {
    if slug.is_empty()
        || slug.starts_with('-')
        || slug.ends_with('-')
        || slug.contains("--")
        || !slug
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
    {
        return Err(format!("invalid Lucide icon slug `{slug}`"));
    }
    Ok(())
}

fn parse_sha256_integrity(integrity: &str) -> Result<[u8; 32], String> {
    let encoded = integrity
        .strip_prefix("sha256-")
        .ok_or_else(|| "Lucide metadata has no SHA-256 integrity value".to_string())?;
    let decoded = BASE64
        .decode(encoded)
        .map_err(|_| "Lucide metadata contains an invalid SHA-256 integrity value".to_string())?;
    decoded
        .try_into()
        .map_err(|_| "Lucide metadata SHA-256 digest has an invalid length".to_string())
}

fn trusted_url(url: &reqwest::Url) -> bool {
    url.scheme() == "https" && matches!(url.host_str(), Some("unpkg.com" | "app.unpkg.com"))
}

async fn request_bytes(url: &str, limit: usize) -> Result<Vec<u8>, String> {
    let client = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::limited(5))
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(120))
        .build()
        .map_err(|error| format!("temporary: could not create HTTPS client: {error}"))?;
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|error| format!("temporary: Lucide request failed: {error}"))?;
    if !trusted_url(response.url()) {
        return Err("Lucide request redirected outside the trusted HTTPS CDN hosts".into());
    }
    if response.status().is_server_error() || response.status().as_u16() == 429 {
        return Err(format!(
            "temporary: UNPKG returned HTTP {}",
            response.status()
        ));
    }
    if !response.status().is_success() {
        return Err(format!("UNPKG returned HTTP {}", response.status()));
    }
    if response
        .content_length()
        .is_some_and(|length| length > limit as u64)
    {
        return Err(format!("Lucide response exceeds the {limit}-byte limit"));
    }
    let mut response = response;
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| format!("temporary: could not read Lucide response: {error}"))?
    {
        if bytes
            .len()
            .checked_add(chunk.len())
            .is_none_or(|size| size > limit)
        {
            return Err(format!("Lucide response exceeds the {limit}-byte limit"));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

fn retry_network<T>(mut operation: impl FnMut() -> Result<T, String>) -> Result<T, String> {
    loop {
        match operation() {
            Ok(value) => return Ok(value),
            Err(error) if is_temporary_network_error(&error) => {
                eprintln!("warning: {error}");
                eprintln!("note: retrying Lucide download in 5 seconds; press Ctrl+C to cancel");
                std::thread::sleep(Duration::from_secs(5));
            }
            Err(error) => return Err(error),
        }
    }
}

fn is_temporary_network_error(error: &str) -> bool {
    error.starts_with("temporary:")
}

#[cfg(test)]
mod tests {
    use super::{
        IconFile, IconIndex, LUCIDE_STATIC_VERSION, icon_metadata, is_temporary_network_error,
        parse_index, parse_sha256_integrity, read_all_cached_icons, read_cached_icon,
        validate_slug,
    };
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD;
    use sha2::{Digest, Sha256};
    use std::fs;

    #[test]
    fn pinned_index_is_checked_and_contains_only_sha256_icon_entries() {
        let bytes = format!(
            r#"{{"package":"lucide-static","version":"{LUCIDE_STATIC_VERSION}","prefix":"/icons/","files":[{{"path":"/icons/minus.svg","size":42,"type":"image/svg+xml","integrity":"sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA="}}]}}"#
        );
        let index = parse_index(bytes.as_bytes()).unwrap();
        assert_eq!(index.files[0].path, "/icons/minus.svg");
        assert_eq!(
            parse_sha256_integrity(&index.files[0].integrity).unwrap(),
            [0; 32]
        );
        assert!(
            parse_index(
                br#"{"package":"lucide-static","version":"latest","prefix":"/icons/","files":[]}"#
            )
            .is_err()
        );
    }

    #[test]
    fn icon_slugs_are_single_safe_path_segments() {
        for slug in [
            "minus",
            "square-arrow-left-enter",
            "screen-share",
            "heading-1",
        ] {
            validate_slug(slug).unwrap();
        }
        for slug in ["", "../minus", "-minus", "minus-", "a--b", "Minus"] {
            assert!(
                validate_slug(slug).is_err(),
                "unexpectedly accepted `{slug}`"
            );
        }
    }

    #[test]
    fn only_transient_transport_failures_are_retried() {
        assert!(is_temporary_network_error(
            "temporary: UNPKG returned HTTP 503 Service Unavailable"
        ));
        assert!(!is_temporary_network_error(
            "Lucide icon `missing` does not exist in v1.75.0"
        ));
        assert!(!is_temporary_network_error(
            "Lucide icon SHA-256 does not match metadata"
        ));
    }

    #[test]
    fn cached_icon_metadata_keeps_the_svg_type_and_size_fields() {
        let file = IconFile {
            path: "/icons/minus.svg".into(),
            size: 42,
            content_type: "image/svg+xml".into(),
            integrity: "sha256-AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=".into(),
        };
        let index = IconIndex {
            package: "lucide-static".into(),
            version: LUCIDE_STATIC_VERSION.into(),
            prefix: "/icons/".into(),
            files: vec![file],
        };
        assert_eq!(index.files[0].size, 42);
        assert_eq!(index.files[0].content_type, "image/svg+xml");
    }

    #[test]
    fn verified_cached_icon_is_read_offline_and_corruption_is_rejected() {
        let directory = std::env::temp_dir().join(format!(
            "tyrus-lucide-cache-test-{}-{}",
            std::process::id(),
            std::thread::current().name().unwrap_or("test")
        ));
        fs::create_dir_all(&directory).unwrap();
        let path = directory.join("minus.svg");
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M5 12h14"/></svg>"#;
        fs::write(&path, svg).unwrap();
        let metadata = IconFile {
            path: "/icons/minus.svg".into(),
            size: svg.len(),
            content_type: "image/svg+xml".into(),
            integrity: String::new(),
        };
        let digest: [u8; 32] = Sha256::digest(svg.as_bytes()).into();
        assert_eq!(
            read_cached_icon(&path, "minus", &metadata, &digest).unwrap(),
            Some(svg.to_string())
        );
        fs::write(&path, "tampered").unwrap();
        assert_eq!(
            read_cached_icon(&path, "minus", &metadata, &digest).unwrap(),
            None
        );
        assert!(!path.exists());
        fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn complete_cached_import_set_builds_offline_and_unknown_slugs_fail_early() {
        let directory =
            std::env::temp_dir().join(format!("tyrus-lucide-offline-test-{}", std::process::id()));
        fs::create_dir_all(&directory).unwrap();
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path d="M5 12h14"/></svg>"#;
        let digest = Sha256::digest(svg.as_bytes());
        fs::write(directory.join("square-arrow-left-enter.svg"), svg).unwrap();
        let index = IconIndex {
            package: "lucide-static".into(),
            version: LUCIDE_STATIC_VERSION.into(),
            prefix: "/icons/".into(),
            files: vec![IconFile {
                path: "/icons/square-arrow-left-enter.svg".into(),
                size: svg.len(),
                content_type: "image/svg+xml".into(),
                integrity: format!("sha256-{}", STANDARD.encode(digest)),
            }],
        };
        let files = index
            .files
            .into_iter()
            .map(|file| (file.path.clone(), file))
            .collect::<std::collections::HashMap<_, _>>();
        let cached =
            read_all_cached_icons(&["square-arrow-left-enter".to_string()], &directory, &files)
                .unwrap()
                .expect("a fully cached import set should not need network access");
        assert_eq!(cached["square-arrow-left-enter"], svg);
        assert!(icon_metadata(&files, "missing-icon").is_err());
        fs::remove_dir_all(directory).unwrap();
    }
}
