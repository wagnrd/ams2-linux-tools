//! Pinned, verified ReShade setup download (D8, updated 2026-12-25).
//!
//! `reshade install` without `--payload` downloads exactly one pinned upstream
//! release over HTTPS, verifies its SHA-256, and returns the setup executable
//! bytes in memory for [`crate::reshade::payload::DllPayload`] extraction. Nothing
//! is cached or written to disk before validation.
//!
//! Network access is user-visible: the CLI prints the URL/version/license notice
//! before calling [`fetch_pinned_setup`], and an explicit `--payload` never
//! reaches this module (P5).

use std::sync::Arc;
use std::time::Duration;

use crate::error::{Error, Result};
use crate::sha256::sha256_hex;

/// ReShade release pinned for auto-download. Bumping it requires updating
/// [`RESHADE_SETUP_URL`], [`RESHADE_SETUP_SHA256`] and the docs (D8).
pub const RESHADE_VERSION: &str = "6.9.1";
/// Official upstream URL for the pinned release.
pub const RESHADE_SETUP_URL: &str = "https://reshade.me/downloads/ReShade_Setup_6.9.1.exe";
/// SHA-256 of `ReShade_Setup_6.9.1.exe` (verified 2026-12-24 from upstream).
pub const RESHADE_SETUP_SHA256: &str =
    "383354d97bab8378bcc132e2e214010f7220f45021903108754bc4dac01b8eca";
/// License notice for the downloaded ReShade package (docs/03-domain-notes.md).
pub const RESHADE_LICENSE: &str = "BSD-3-Clause-style (Copyright 2014 Patrick Mours)";

/// Upper bound for the downloaded setup package (same as payload loader's
/// package guard; the real setup exe is ~4.2 MiB).
pub const MAX_SETUP_BYTES: usize = 64 * 1024 * 1024;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(15);
const READ_TIMEOUT: Duration = Duration::from_secs(30);
const GLOBAL_TIMEOUT: Duration = Duration::from_secs(120);
const MAX_REDIRECTS: u32 = 5;

/// Download the pinned ReShade setup executable and verify its checksum.
///
/// Returns raw setup-exe bytes in memory; no game-dir or state mutation happens
/// here. Any transport, HTTP, size or checksum failure is [`Error::Download`].
pub fn fetch_pinned_setup() -> Result<Vec<u8>> {
    fetch_pinned_setup_with(|url| http_get_limited(url, MAX_SETUP_BYTES))
}

/// Testable core of [`fetch_pinned_setup`]: validates the URL scheme, invokes
/// the supplied transport, enforces the size cap, and checks the pinned hash
/// before returning any bytes.
fn fetch_pinned_setup_with<F>(fetch: F) -> Result<Vec<u8>>
where
    F: FnOnce(&str) -> Result<Vec<u8>>,
{
    fetch_verified(
        RESHADE_SETUP_URL,
        RESHADE_SETUP_SHA256,
        MAX_SETUP_BYTES,
        fetch,
    )
}

fn fetch_verified<F>(
    url: &str,
    expected_sha256: &str,
    max_bytes: usize,
    fetch: F,
) -> Result<Vec<u8>>
where
    F: FnOnce(&str) -> Result<Vec<u8>>,
{
    if !url.starts_with("https://") {
        return Err(Error::Download(format!(
            "refusing non-HTTPS download URL: {url}"
        )));
    }
    let bytes = fetch(url)?;
    if bytes.len() > max_bytes {
        return Err(Error::Download(format!(
            "download from {url} is {} bytes, above the {max_bytes} byte limit",
            bytes.len()
        )));
    }
    let actual = sha256_hex(&bytes);
    if !actual.eq_ignore_ascii_case(expected_sha256) {
        return Err(Error::Download(format!(
            "checksum mismatch for {url}: expected {expected_sha256}, got {actual}"
        )));
    }
    Ok(bytes)
}

fn http_get_limited(url: &str, max_bytes: usize) -> Result<Vec<u8>> {
    // rustls 0.23.48 deprecates ring's `default_provider` (it has no
    // post-quantum key exchange). We keep ring deliberately: aws-lc-rs needs
    // cmake/native build tooling that complicates Flatpak builds, while the
    // download is additionally pinned by SHA-256. Revisit when ring gains PQ
    // support or the toolchain decision changes (D6/D8).
    #[allow(deprecated)]
    let crypto_provider = rustls::crypto::ring::default_provider();
    let tls_config = ureq::tls::TlsConfig::builder()
        .root_certs(ureq::tls::RootCerts::WebPki)
        .unversioned_rustls_crypto_provider(Arc::new(crypto_provider))
        .build();
    let config = ureq::Agent::config_builder()
        .https_only(true)
        .max_redirects(MAX_REDIRECTS)
        .max_redirects_will_error(true)
        .timeout_global(Some(GLOBAL_TIMEOUT))
        .timeout_connect(Some(CONNECT_TIMEOUT))
        .timeout_per_read(Some(READ_TIMEOUT))
        .http_status_as_error(true)
        .tls_config(tls_config)
        .build();
    let agent: ureq::Agent = config.new_agent();

    let mut response = agent
        .get(url)
        .call()
        .map_err(|error| Error::Download(format!("download from {url} failed: {error}")))?;
    let status = response.status().as_u16();
    if status != 200 {
        return Err(Error::Download(format!(
            "download from {url} returned HTTP {status}"
        )));
    }
    if let Some(value) = response.headers().get("content-length")
        && let Some(length) = value
            .to_str()
            .ok()
            .and_then(|text| text.trim().parse::<u64>().ok())
        && length > max_bytes as u64
    {
        return Err(Error::Download(format!(
            "download from {url} reports {length} bytes, above the {max_bytes} byte limit"
        )));
    }
    response
        .body_mut()
        .with_config()
        .limit(max_bytes as u64)
        .read_to_vec()
        .map_err(|error| Error::Download(format!("failed to read download from {url}: {error}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_setup_bytes() -> Vec<u8> {
        b"fake ReShade setup payload".to_vec()
    }

    #[test]
    fn pinned_metadata_is_consistent() {
        assert_eq!(RESHADE_VERSION, "6.9.1");
        assert!(RESHADE_SETUP_URL.starts_with("https://"));
        assert!(RESHADE_SETUP_URL.contains(RESHADE_VERSION));
        assert_eq!(RESHADE_SETUP_SHA256.len(), 64);
        assert!(RESHADE_SETUP_SHA256.chars().all(|c| c.is_ascii_hexdigit()));
        assert!(RESHADE_LICENSE.contains("BSD-3-Clause"));
    }

    #[test]
    fn fetch_verified_accepts_matching_checksum() {
        let bytes = fake_setup_bytes();
        let expected = sha256_hex(&bytes);
        let mut requested = None;
        let got = fetch_verified(
            "https://example.invalid/setup.exe",
            &expected,
            MAX_SETUP_BYTES,
            |url| {
                requested = Some(url.to_string());
                Ok(bytes.clone())
            },
        )
        .unwrap();
        assert_eq!(got, bytes);
        assert_eq!(
            requested.as_deref(),
            Some("https://example.invalid/setup.exe")
        );
    }

    #[test]
    fn fetch_verified_rejects_checksum_mismatch() {
        let error = fetch_verified(
            "https://example.invalid/setup.exe",
            &"0".repeat(64),
            MAX_SETUP_BYTES,
            |_| Ok(fake_setup_bytes()),
        )
        .unwrap_err();
        assert!(matches!(error, Error::Download(_)), "got {error:?}");
        assert!(error.to_string().contains("checksum mismatch"));
    }

    #[test]
    fn fetch_verified_rejects_oversized_and_non_https() {
        let bytes = fake_setup_bytes();
        let expected = sha256_hex(&bytes);
        let error = fetch_verified(
            "https://example.invalid/setup.exe",
            &expected,
            bytes.len() - 1,
            |_| Ok(bytes.clone()),
        )
        .unwrap_err();
        assert!(error.to_string().contains("above the"));

        let mut called = false;
        let error = fetch_verified(
            "http://example.invalid/setup.exe",
            &expected,
            MAX_SETUP_BYTES,
            |_| {
                called = true;
                Ok(bytes.clone())
            },
        )
        .unwrap_err();
        assert!(!called, "non-HTTPS URL must not reach the transport");
        assert!(error.to_string().contains("non-HTTPS"));
    }

    #[test]
    fn fetch_pinned_uses_pinned_url_and_propagates_transport_error() {
        let mut requested = None;
        let error = fetch_pinned_setup_with(|url| {
            requested = Some(url.to_string());
            Err(Error::Download("offline".into()))
        })
        .unwrap_err();
        assert_eq!(requested.as_deref(), Some(RESHADE_SETUP_URL));
        assert!(matches!(error, Error::Download(_)));
    }
}
