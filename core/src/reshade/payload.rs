//! Loading and validating ReShade / HLSL-compiler DLL payloads.
//!
//! `ReShade_Setup_<version>.exe` is a self-extracting archive: a PE stub with a
//! ZIP appended. The ZIP holds `ReShade32.dll`, `ReShade64.dll` and Vulkan-layer
//! JSON files. Extraction is pure Rust, so no Wine is required.
//!
//! Two payload shapes are accepted for ReShade:
//! - a ReShade setup executable (`ReShade_Setup_*.exe`),
//! - a standalone DLL (`ReShade64.dll`, e.g. already extracted or shipped apart).
//!
//! The DLL is always validated against the architecture of the game executable
//! (P3: derived, never assumed) before it can be installed.

use std::fs;
use std::path::Path;

use crate::archive;
use crate::error::{Error, Result};
use crate::pe::{self, Arch};
use crate::sha256::sha256_hex;

/// Upper bound for reading a package/DLL into memory (the real setup exe is
/// ~4.2 MiB and `ReShade64.dll` ~5.4 MiB; this is a bomb guard, not a policy).
const MAX_PACKAGE_BYTES: u64 = 64 * 1024 * 1024;
/// Upper bound for a single DLL extracted from a setup archive.
const MAX_DLL_BYTES: usize = 32 * 1024 * 1024;

/// A validated, in-memory PE DLL payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DllPayload {
    pub bytes: Vec<u8>,
    pub arch: Arch,
    /// Lowercase hex SHA-256 of `bytes` (recorded in state and audit log).
    pub sha256: String,
    /// Human-readable origin: file path, or `archive path#entry`.
    pub source: String,
}

impl DllPayload {
    /// Validate an in-memory DLL for `expected_arch`.
    pub fn from_bytes(
        bytes: Vec<u8>,
        expected_arch: Arch,
        source: impl Into<String>,
    ) -> Result<Self> {
        let source = source.into();
        let info =
            pe::inspect_bytes(&bytes).map_err(|e| Error::Payload(format!("{source}: {e}")))?;
        if !info.is_dll {
            return Err(Error::Payload(format!("{source} is not a DLL")));
        }
        if info.arch != expected_arch {
            return Err(Error::Payload(format!(
                "{source} is {}, but the game expects {}",
                info.arch.label(),
                expected_arch.label()
            )));
        }
        let sha256 = sha256_hex(&bytes);
        Ok(DllPayload {
            bytes,
            arch: info.arch,
            sha256,
            source,
        })
    }

    /// Load a standalone DLL file (e.g. `ReShade64.dll` or `d3dcompiler_47.dll`).
    pub fn from_dll_file(path: &Path, expected_arch: Arch) -> Result<Self> {
        let bytes = read_limited(path, MAX_PACKAGE_BYTES)?;
        Self::from_bytes(bytes, expected_arch, path.display().to_string())
    }

    /// Load ReShade from a setup executable or a standalone ReShade DLL.
    ///
    /// The correct architecture variant is picked from `expected_arch`:
    /// `ReShade64.dll` for x86-64 (AMS2's case), `ReShade32.dll` for x86.
    pub fn from_reshade_package(path: &Path, expected_arch: Arch) -> Result<Self> {
        let bytes = read_limited(path, MAX_PACKAGE_BYTES)?;
        Self::from_reshade_package_bytes(bytes, expected_arch, path.display().to_string())
    }

    /// Load ReShade from setup-executable (or standalone DLL) bytes.
    ///
    /// `source` is the human-readable origin recorded in state; for a setup
    /// executable the extracted entry name is appended as `#ReShade64.dll`.
    pub fn from_reshade_package_bytes(
        bytes: Vec<u8>,
        expected_arch: Arch,
        source: impl Into<String>,
    ) -> Result<Self> {
        let source = source.into();
        if bytes.len() as u64 > MAX_PACKAGE_BYTES {
            return Err(Error::Payload(format!(
                "{source} is {} bytes, above the {MAX_PACKAGE_BYTES} byte limit",
                bytes.len()
            )));
        }
        let entry_name = match expected_arch {
            Arch::X86_64 => "ReShade64.dll",
            Arch::X86 => "ReShade32.dll",
            Arch::Arm64 => {
                return Err(Error::Payload(
                    "ReShade ships no ARM64 DLL; only x86 and x86-64 games are supported".into(),
                ));
            }
        };

        if bytes.starts_with(b"MZ") {
            let info =
                pe::inspect_bytes(&bytes).map_err(|e| Error::Payload(format!("{source}: {e}")))?;
            if info.is_dll {
                // Standalone ReShade DLL.
                return Self::from_bytes(bytes, expected_arch, source);
            }
            // A PE executable: expect the setup exe's appended ZIP payload.
        }

        let entry = archive::find_entry(&bytes, entry_name)?.ok_or_else(|| {
            Error::Payload(format!(
                "{source} does not contain {entry_name}; is it a ReShade setup executable or DLL?"
            ))
        })?;
        let dll = archive::read_entry(&bytes, &entry, MAX_DLL_BYTES)?;
        Self::from_bytes(dll, expected_arch, format!("{source}#{entry_name}"))
    }
}

fn read_limited(path: &Path, max_bytes: u64) -> Result<Vec<u8>> {
    let metadata = fs::metadata(path).map_err(|e| Error::io(path, e))?;
    if metadata.len() > max_bytes {
        return Err(Error::Payload(format!(
            "{} is {} bytes, above the {} byte limit",
            path.display(),
            metadata.len(),
            max_bytes
        )));
    }
    fs::read(path).map_err(|e| Error::io(path, e))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::archive::test_support::build_zip;
    use crate::pe::test_support::{fake_dll, fake_pe};
    use std::fs;

    fn temp_dir(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "ams2-tools-payload-{}-{}",
            std::process::id(),
            name
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn extracts_matching_arch_from_setup_archive() {
        let dir = temp_dir("setup");
        let dll64 = fake_dll(0x8664);
        let dll32 = fake_dll(0x014c);
        let zip = build_zip(
            &[
                ("ReShade32.dll", &dll32[..]),
                ("ReShade64.dll", &dll64[..]),
                ("ReShade64.json", b"{}"),
            ],
            true,
        );
        // Simulate the setup exe: PE stub + appended ZIP.
        let mut setup = Vec::new();
        setup.extend_from_slice(&fake_pe(0x014c));
        setup.extend_from_slice(&zip);
        let path = dir.join("ReShade_Setup_6.9.1.exe");
        fs::write(&path, &setup).unwrap();

        let payload = DllPayload::from_reshade_package(&path, Arch::X86_64).unwrap();
        assert_eq!(payload.bytes, dll64);
        assert_eq!(payload.arch, Arch::X86_64);
        assert_eq!(payload.sha256, sha256_hex(&dll64));
        assert!(payload.source.ends_with("#ReShade64.dll"));

        let payload32 = DllPayload::from_reshade_package(&path, Arch::X86).unwrap();
        assert_eq!(payload32.bytes, dll32);
        assert_eq!(payload32.arch, Arch::X86);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn extracts_from_bytes_with_source_label() {
        let dll64 = fake_dll(0x8664);
        let zip = build_zip(&[("ReShade64.dll", &dll64[..])], true);
        let mut setup = Vec::new();
        setup.extend_from_slice(&fake_pe(0x014c));
        setup.extend_from_slice(&zip);

        let payload = DllPayload::from_reshade_package_bytes(
            setup,
            Arch::X86_64,
            "https://example.invalid/ReShade_Setup_6.9.1.exe",
        )
        .unwrap();
        assert_eq!(payload.bytes, dll64);
        assert_eq!(
            payload.source,
            "https://example.invalid/ReShade_Setup_6.9.1.exe#ReShade64.dll"
        );
    }

    #[test]
    fn accepts_standalone_dll_and_rejects_wrong_arch() {
        let dir = temp_dir("dll");
        let dll64 = fake_dll(0x8664);
        let path = dir.join("ReShade64.dll");
        fs::write(&path, &dll64).unwrap();

        let payload = DllPayload::from_reshade_package(&path, Arch::X86_64).unwrap();
        assert_eq!(payload.bytes, dll64);
        assert!(!payload.source.contains('#'));

        let err = DllPayload::from_reshade_package(&path, Arch::X86).unwrap_err();
        assert!(matches!(err, Error::Payload(_)), "got {err:?}");

        let err = DllPayload::from_dll_file(&path, Arch::X86).unwrap_err();
        assert!(matches!(err, Error::Payload(_)), "got {err:?}");

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_arm64_and_non_dll_payloads() {
        let dir = temp_dir("bad");
        let exe_path = dir.join("AMS2AVX.exe");
        fs::write(&exe_path, fake_pe(0x8664)).unwrap();

        // An executable is not a valid standalone DLL payload.
        let err = DllPayload::from_dll_file(&exe_path, Arch::X86_64).unwrap_err();
        assert!(matches!(err, Error::Payload(_)), "got {err:?}");

        // A plain EXE without appended ZIP is not a valid setup package either.
        let err = DllPayload::from_reshade_package(&exe_path, Arch::X86_64).unwrap_err();
        assert!(
            matches!(err, Error::Payload(_) | Error::Archive(_)),
            "got {err:?}"
        );

        let err = DllPayload::from_reshade_package(&exe_path, Arch::Arm64).unwrap_err();
        assert!(matches!(err, Error::Payload(_)), "got {err:?}");

        // Archive without the expected entry, and archive holding a wrong-arch DLL.
        let zip_no_entry = build_zip(&[("other.txt", b"x")], true);
        let no_entry_path = dir.join("noentry.exe");
        fs::write(&no_entry_path, &zip_no_entry).unwrap();
        assert!(matches!(
            DllPayload::from_reshade_package(&no_entry_path, Arch::X86_64).unwrap_err(),
            Error::Payload(_)
        ));

        let dll32 = fake_dll(0x014c);
        let zip_wrong_arch = build_zip(&[("ReShade64.dll", &dll32[..])], true);
        let wrong_arch_path = dir.join("wrongarch.exe");
        fs::write(&wrong_arch_path, &zip_wrong_arch).unwrap();
        assert!(matches!(
            DllPayload::from_reshade_package(&wrong_arch_path, Arch::X86_64).unwrap_err(),
            Error::Payload(_)
        ));

        let _ = fs::remove_dir_all(&dir);
    }
}
