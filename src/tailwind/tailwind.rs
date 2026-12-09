use sha2::{Digest, Sha256};
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

pub(crate) const TAILWIND_VERSION: &str = "4.3.5";
const MAX_DOWNLOAD_BYTES: u64 = 200 * 1024 * 1024;
static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

fn is_trusted_release_host(url: &reqwest::Url) -> bool {
    matches!(
        url.host_str(),
        Some(
            "github.com" | "release-assets.githubusercontent.com" | "objects.githubusercontent.com"
        )
    )
}

fn asset_name(os: &str, arch: &str) -> Result<&'static str, String> {
    match (os, arch) {
        ("linux", "x86_64") => Ok("tailwindcss-linux-x64"),
        ("linux", "aarch64") => Ok("tailwindcss-linux-arm64"),
        ("macos", "x86_64") => Ok("tailwindcss-macos-x64"),
        ("macos", "aarch64") => Ok("tailwindcss-macos-arm64"),
        ("windows", "x86_64") => Ok("tailwindcss-windows-x64.exe"),
        _ => Err(format!(
            "Tailwind CSS {TAILWIND_VERSION} standalone CLI does not support {os}-{arch}"
        )),
    }
}

fn cache_path(asset: &str) -> Result<PathBuf, String> {
    let base = directories::BaseDirs::new()
        .ok_or_else(|| "could not determine the user cache directory".to_string())?;
    Ok(base
        .cache_dir()
        .join("tyrus")
        .join("tools")
        .join(format!("tailwindcss-{TAILWIND_VERSION}"))
        .join(asset))
}

fn validate_executable(path: &Path) -> Result<(), String> {
    let output = Command::new(path)
        .arg("--version")
        .stdin(Stdio::null())
        .output()
        .map_err(|error| format!("could not run the Tailwind CLI: {error}"))?;
    let version = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    if !output.status.success() || !version.to_ascii_lowercase().contains("tailwindcss") {
        return Err("downloaded file did not identify itself as the Tailwind CSS CLI".into());
    }
    Ok(())
}

fn set_executable(_path: &Path) -> Result<(), String> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(_path, fs::Permissions::from_mode(0o755))
            .map_err(|error| format!("could not make the Tailwind CLI executable: {error}"))?;
    }
    Ok(())
}

async fn client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::limited(8))
        .connect_timeout(Duration::from_secs(20))
        .timeout(Duration::from_secs(180))
        .build()
        .map_err(|error| format!("could not create the HTTPS client: {error}"))
}

async fn download_checksum(client: &reqwest::Client, asset: &str) -> Result<String, String> {
    let url = format!(
        "https://github.com/tailwindlabs/tailwindcss/releases/download/v{TAILWIND_VERSION}/sha256sums.txt"
    );
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|error| format!("checksum request failed: {error}"))?;
    if !response.url().scheme().eq_ignore_ascii_case("https") {
        return Err("checksum request redirected to a non-HTTPS URL".into());
    }
    if !is_trusted_release_host(response.url()) {
        return Err("checksum request redirected outside the official GitHub release hosts".into());
    }
    if !response.status().is_success() {
        return Err(format!(
            "checksum server returned HTTP {}",
            response.status()
        ));
    }
    if response
        .content_length()
        .is_some_and(|length| length > 64 * 1024)
    {
        return Err("Tailwind checksum file exceeds the 64 KiB limit".into());
    }
    let bytes = response
        .bytes()
        .await
        .map_err(|error| format!("could not read the checksum file: {error}"))?;
    if bytes.len() > 64 * 1024 {
        return Err("Tailwind checksum file exceeds the 64 KiB limit".into());
    }
    let checksums = std::str::from_utf8(&bytes)
        .map_err(|_| "Tailwind checksum file is not valid UTF-8".to_string())?;
    checksum_for_asset(checksums, asset)
}

fn checksum_for_asset(checksums: &str, asset: &str) -> Result<String, String> {
    checksums
        .lines()
        .filter_map(|line| checksum_entry(line, asset))
        .next()
        .ok_or_else(|| format!("Tailwind checksum file has no entry for `{asset}`"))
}

fn checksum_entry(line: &str, asset: &str) -> Option<String> {
    let fields = line.split_whitespace().collect::<Vec<_>>();
    let checksum = fields.iter().copied().find_map(|field| {
        let normalized = field.trim_matches(|character: char| !character.is_ascii_hexdigit());
        is_sha256(normalized).then_some(normalized)
    })?;
    let has_asset = fields.iter().any(|field| {
        let normalized = field
            .trim_matches(|character: char| {
                matches!(character, '"' | '\'' | '(' | ')' | '[' | ']' | ',')
            })
            .trim_start_matches("./")
            .trim_start_matches('*');
        Path::new(normalized)
            .file_name()
            .and_then(|name| name.to_str())
            == Some(asset)
    });
    has_asset.then(|| checksum.to_ascii_lowercase())
}

fn is_sha256(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

async fn download_to(
    client: &reqwest::Client,
    url: &str,
    output: &mut File,
) -> Result<String, String> {
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|error| format!("request failed: {error}"))?;
    if !response.url().scheme().eq_ignore_ascii_case("https") {
        return Err("download redirected to a non-HTTPS URL".into());
    }
    if !is_trusted_release_host(response.url()) {
        return Err("download redirected outside the official GitHub release hosts".into());
    }
    if !response.status().is_success() {
        return Err(format!("server returned HTTP {}", response.status()));
    }
    if response
        .content_length()
        .is_some_and(|length| length > MAX_DOWNLOAD_BYTES)
    {
        return Err(format!(
            "download exceeds the {MAX_DOWNLOAD_BYTES}-byte limit"
        ));
    }

    let mut response = response;
    let mut downloaded = 0_u64;
    let mut digest = Sha256::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| format!("could not read the download: {error}"))?
    {
        downloaded = downloaded
            .checked_add(chunk.len() as u64)
            .ok_or_else(|| "download size overflowed".to_string())?;
        if downloaded > MAX_DOWNLOAD_BYTES {
            return Err(format!(
                "download exceeds the {MAX_DOWNLOAD_BYTES}-byte limit"
            ));
        }
        output
            .write_all(&chunk)
            .map_err(|error| format!("could not save the Tailwind CLI: {error}"))?;
        digest.update(&chunk);
    }
    output
        .flush()
        .map_err(|error| format!("could not flush the Tailwind CLI: {error}"))?;
    Ok(digest
        .finalize()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect())
}

fn install_once(asset: &str) -> Result<PathBuf, String> {
    let destination = cache_path(asset)?;
    if destination.is_file() && validate_executable(&destination).is_ok() {
        return Ok(destination);
    }
    if destination.exists() {
        fs::remove_file(&destination)
            .map_err(|error| format!("could not remove the invalid cached CLI: {error}"))?;
    }
    let parent = destination
        .parent()
        .ok_or_else(|| "invalid Tailwind cache path".to_string())?;
    fs::create_dir_all(parent)
        .map_err(|error| format!("could not create the Tailwind cache: {error}"))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(parent, fs::Permissions::from_mode(0o700))
            .map_err(|error| format!("could not secure the Tailwind cache: {error}"))?;
    }

    let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let temporary = parent.join(format!(
        ".tailwindcss-{}-{sequence}.download",
        std::process::id()
    ));
    eprintln!("note: downloading official Tailwind CSS CLI v{TAILWIND_VERSION} ({asset})");
    let result = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
            .map_err(|error| format!("could not create a temporary download: {error}"))?;
        let url = format!(
            "https://github.com/tailwindlabs/tailwindcss/releases/download/v{TAILWIND_VERSION}/{asset}"
        );
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|error| format!("could not start the HTTPS downloader: {error}"))?;
        let (expected_checksum, actual_checksum) = runtime.block_on(async {
            let client = client().await?;
            let expected_checksum = download_checksum(&client, asset).await?;
            let actual_checksum = download_to(&client, &url, &mut file).await?;
            Ok::<_, String>((expected_checksum, actual_checksum))
        })?;
        if expected_checksum != actual_checksum {
            return Err(format!(
                "Tailwind CLI SHA-256 mismatch (expected {expected_checksum}, got {actual_checksum})"
            ));
        }
        drop(file);
        set_executable(&temporary)?;
        validate_executable(&temporary)?;
        fs::rename(&temporary, &destination)
            .map_err(|error| format!("could not install the Tailwind CLI in cache: {error}"))?;
        Ok(destination.clone())
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    result
}

pub(crate) fn ensure_cli() -> Result<PathBuf, String> {
    let asset = asset_name(std::env::consts::OS, std::env::consts::ARCH)?;
    Ok(retry_install(
        || install_once(asset),
        || std::thread::sleep(Duration::from_secs(5)),
    ))
}

fn retry_install<T>(mut install: impl FnMut() -> Result<T, String>, mut wait: impl FnMut()) -> T {
    loop {
        match install() {
            Ok(value) => return value,
            Err(error) => {
                eprintln!("warning: Tailwind CSS setup failed: {error}");
                eprintln!("note: retrying in 5 seconds; press Ctrl+C to cancel");
                wait();
            }
        }
    }
}

pub(crate) fn compile_css(
    cli: &Path,
    project_dir: &Path,
    target_dir: &Path,
    css: &str,
    minify: bool,
) -> Result<String, String> {
    fs::create_dir_all(target_dir)
        .map_err(|error| format!("could not create Tailwind work directory: {error}"))?;
    let sequence = TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed);
    let stem = format!("tailwindcss-{}-{sequence}", std::process::id());
    let input = target_dir.join(format!("{stem}.input.css"));
    let output = target_dir.join(format!("{stem}.output.css"));
    let source = format!(
        "@import \"tailwindcss\";\n@source \"../../src\";\n@source \"../../index.html\";\n{css}"
    );
    fs::write(&input, source)
        .map_err(|error| format!("could not write Tailwind input CSS: {error}"))?;

    let mut command = Command::new(cli);
    command
        .arg("-i")
        .arg(&input)
        .arg("-o")
        .arg(&output)
        .current_dir(project_dir)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if minify {
        command.arg("--minify");
    }
    let result = command
        .output()
        .map_err(|error| format!("could not start the Tailwind CLI: {error}"))
        .and_then(|result| {
            if result.status.success() {
                fs::read_to_string(&output)
                    .map_err(|error| format!("could not read Tailwind output CSS: {error}"))
            } else {
                let stderr = String::from_utf8_lossy(&result.stderr);
                Err(format!("Tailwind CSS build failed: {}", stderr.trim()))
            }
        });
    let _ = fs::remove_file(input);
    let _ = fs::remove_file(output);
    result
}

#[cfg(test)]
mod tests {
    use super::{
        TAILWIND_VERSION, asset_name, checksum_entry, checksum_for_asset, is_trusted_release_host,
        retry_install,
    };
    #[cfg(unix)]
    use super::{TEMP_SEQUENCE, compile_css};
    #[cfg(unix)]
    use std::fs;
    #[cfg(unix)]
    use std::os::unix::fs::PermissionsExt;
    #[cfg(unix)]
    use std::path::PathBuf;
    #[cfg(unix)]
    use std::sync::atomic::Ordering;

    #[cfg(unix)]
    fn scratch_dir(label: &str) -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "tyrus-tailwind-{label}-{}-{}",
            std::process::id(),
            TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        path
    }

    #[test]
    fn standalone_assets_cover_the_supported_native_platforms() {
        assert_eq!(
            asset_name("linux", "x86_64").unwrap(),
            "tailwindcss-linux-x64"
        );
        assert_eq!(
            asset_name("linux", "aarch64").unwrap(),
            "tailwindcss-linux-arm64"
        );
        assert_eq!(
            asset_name("macos", "x86_64").unwrap(),
            "tailwindcss-macos-x64"
        );
        assert_eq!(
            asset_name("macos", "aarch64").unwrap(),
            "tailwindcss-macos-arm64"
        );
        assert_eq!(
            asset_name("windows", "x86_64").unwrap(),
            "tailwindcss-windows-x64.exe"
        );
        assert!(asset_name("linux", "riscv64").is_err());
        assert!(!TAILWIND_VERSION.is_empty());
    }

    #[test]
    fn checksum_lookup_requires_an_exact_asset_name() {
        let checksums = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef  tailwindcss-linux-x64\n";
        assert_eq!(
            checksum_for_asset(checksums, "tailwindcss-linux-x64").unwrap(),
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef"
        );
        assert!(checksum_for_asset(checksums, "tailwindcss-linux-arm64").is_err());
    }

    #[test]
    fn checksum_lookup_accepts_common_manifest_layouts() {
        let checksum = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
        for line in [
            format!("{checksum}  ./tailwindcss-linux-x64"),
            format!("*tailwindcss-linux-x64 {checksum}"),
            format!("SHA256 (tailwindcss-linux-x64) = {checksum}"),
        ] {
            assert_eq!(
                checksum_entry(&line, "tailwindcss-linux-x64").as_deref(),
                Some(checksum)
            );
        }
        assert!(
            checksum_entry(
                "not-a-checksum  tailwindcss-linux-x64",
                "tailwindcss-linux-x64"
            )
            .is_none()
        );
    }

    #[test]
    fn redirects_must_remain_on_https_github_release_hosts() {
        assert!(is_trusted_release_host(
            &reqwest::Url::parse("https://github.com/tailwindlabs/tailwindcss").unwrap()
        ));
        assert!(is_trusted_release_host(
            &reqwest::Url::parse("https://release-assets.githubusercontent.com/file").unwrap()
        ));
        assert!(!is_trusted_release_host(
            &reqwest::Url::parse("https://example.com/file").unwrap()
        ));
    }

    #[test]
    fn failed_installs_retry_before_returning_success() {
        let mut attempts = 0;
        let mut waits = 0;
        let installed = retry_install(
            || {
                attempts += 1;
                if attempts < 3 {
                    Err("temporary network error".to_string())
                } else {
                    Ok("ready")
                }
            },
            || waits += 1,
        );
        assert_eq!(installed, "ready");
        assert_eq!(attempts, 3);
        assert_eq!(waits, 2);
    }

    #[cfg(unix)]
    #[test]
    fn compiler_invokes_tailwind_with_tyrus_sources_and_preserves_scoped_css() {
        let root = scratch_dir("compile");
        let project = root.join("project");
        let target = project.join("target/web");
        fs::create_dir_all(project.join("src")).unwrap();
        fs::write(project.join("index.html"), "<main></main>").unwrap();
        let cli = root.join("fake-tailwindcss");
        fs::write(
            &cli,
            "#!/bin/sh\nwhile [ \"$#\" -gt 0 ]; do\n  case \"$1\" in\n    -i) input=\"$2\"; shift 2;;\n    -o) output=\"$2\"; shift 2;;\n    --minify) minify=yes; shift;;\n    *) exit 10;;\n  esac\ndone\ngrep -Fq '@import \"tailwindcss\";' \"$input\" || exit 11\ngrep -Fq '@source \"../../src\";' \"$input\" || exit 12\ngrep -Fq '.card[data-tyr=\"component\"]' \"$input\" || exit 13\ntest \"$minify\" = yes || exit 14\nprintf '.text-red-500 { color: red; }' > \"$output\"\n",
        )
        .unwrap();
        fs::set_permissions(&cli, fs::Permissions::from_mode(0o755)).unwrap();

        let css = compile_css(
            &cli,
            &project,
            &target,
            ".card[data-tyr=\"component\"] { padding: 1rem; }",
            true,
        )
        .unwrap();

        assert_eq!(css, ".text-red-500 { color: red; }");
        assert_eq!(fs::read_dir(&target).unwrap().count(), 0);
        fs::remove_dir_all(root).unwrap();
    }
}
