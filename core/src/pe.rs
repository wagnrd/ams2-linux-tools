//! PE (Windows executable) architecture detection.
//!
//! ReShade ships separate 32-bit and 64-bit DLLs; which one to install is decided
//! from the game executable's machine type, not guessed from the game name.

use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::Path;

use crate::error::{Error, Result};

/// Machine architecture of a PE executable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arch {
    /// 32-bit x86 (`IMAGE_FILE_MACHINE_I386`).
    X86,
    /// 64-bit x86-64 (`IMAGE_FILE_MACHINE_AMD64`).
    X86_64,
    /// 64-bit ARM (`IMAGE_FILE_MACHINE_ARM64`).
    Arm64,
}

impl Arch {
    /// Whether this architecture uses 64-bit ReShade binaries.
    #[must_use]
    pub fn is_64_bit(self) -> bool {
        matches!(self, Arch::X86_64 | Arch::Arm64)
    }

    /// Short human-readable label used in error messages and state files.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Arch::X86 => "x86",
            Arch::X86_64 => "x86-64",
            Arch::Arm64 => "arm64",
        }
    }
}

/// Facts extracted from a PE header held in memory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeInfo {
    pub arch: Arch,
    pub is_dll: bool,
}

const DOS_HEADER_LEN: usize = 64;
const PE_SIGNATURE: &[u8; 4] = b"PE\0\0";
const IMAGE_FILE_DLL: u16 = 0x2000;

/// Inspect a PE image held in memory (used to validate ReShade payloads).
pub fn inspect_bytes(data: &[u8]) -> Result<PeInfo> {
    if data.len() < DOS_HEADER_LEN {
        return Err(Error::InvalidExecutable(
            "file too short to be a PE image".into(),
        ));
    }
    if &data[0..2] != b"MZ" {
        return Err(Error::InvalidExecutable(
            "does not start with an MZ header".into(),
        ));
    }
    let e_lfanew = u32::from_le_bytes([data[60], data[61], data[62], data[63]]) as usize;
    let header_end = e_lfanew
        .checked_add(24)
        .ok_or_else(|| Error::InvalidExecutable("PE header offset overflow".into()))?;
    if header_end > data.len() {
        return Err(Error::InvalidExecutable(
            "PE header lies outside the file".into(),
        ));
    }
    if &data[e_lfanew..e_lfanew + 4] != PE_SIGNATURE {
        return Err(Error::InvalidExecutable(format!(
            "no PE signature at offset {e_lfanew}"
        )));
    }
    let machine = u16::from_le_bytes([data[e_lfanew + 4], data[e_lfanew + 5]]);
    let arch = match machine {
        0x014c => Arch::X86,
        0x8664 => Arch::X86_64,
        0xaa64 => Arch::Arm64,
        other => {
            return Err(Error::InvalidExecutable(format!(
                "unsupported PE machine type 0x{other:04x}"
            )));
        }
    };
    // COFF header: 4-byte signature + 20 bytes, Characteristics is the last field.
    let characteristics = u16::from_le_bytes([data[e_lfanew + 22], data[e_lfanew + 23]]);
    Ok(PeInfo {
        arch,
        is_dll: characteristics & IMAGE_FILE_DLL != 0,
    })
}

/// Detect the machine architecture of an executable by reading its PE header.
pub fn detect_arch(path: &Path) -> Result<Arch> {
    let mut file = File::open(path).map_err(|e| Error::io(path, e))?;
    let file_len = file.metadata().map_err(|e| Error::io(path, e))?.len();
    if file_len < DOS_HEADER_LEN as u64 {
        return Err(Error::InvalidExecutable(format!(
            "{} is too short to be a PE file",
            path.display()
        )));
    }

    let mut dos = [0u8; DOS_HEADER_LEN];
    file.read_exact(&mut dos).map_err(|e| Error::io(path, e))?;
    if &dos[0..2] != b"MZ" {
        return Err(Error::InvalidExecutable(format!(
            "{} does not start with an MZ header",
            path.display()
        )));
    }

    let e_lfanew = u64::from(u32::from_le_bytes([dos[60], dos[61], dos[62], dos[63]]));
    if e_lfanew + 6 > file_len {
        return Err(Error::InvalidExecutable(format!(
            "{} has an out-of-range PE header offset",
            path.display()
        )));
    }

    file.seek(SeekFrom::Start(e_lfanew))
        .map_err(|e| Error::io(path, e))?;
    let mut header = [0u8; 6];
    file.read_exact(&mut header)
        .map_err(|e| Error::io(path, e))?;
    if &header[0..4] != PE_SIGNATURE {
        return Err(Error::InvalidExecutable(format!(
            "{} has no PE signature at offset {e_lfanew}",
            path.display()
        )));
    }

    let machine = u16::from_le_bytes([header[4], header[5]]);
    match machine {
        0x014c => Ok(Arch::X86),
        0x8664 => Ok(Arch::X86_64),
        0xaa64 => Ok(Arch::Arm64),
        other => Err(Error::InvalidExecutable(format!(
            "{} has unsupported PE machine type 0x{other:04x}",
            path.display()
        ))),
    }
}

#[cfg(test)]
pub(crate) mod test_support {
    /// Build a minimal fake PE image with the given machine type.
    pub(crate) fn fake_pe(machine: u16) -> Vec<u8> {
        let mut bytes = vec![0u8; 0x40 + 0x40];
        bytes[0..2].copy_from_slice(b"MZ");
        bytes[60..64].copy_from_slice(&0x40u32.to_le_bytes());
        bytes[0x40..0x44].copy_from_slice(b"PE\0\0");
        bytes[0x44..0x46].copy_from_slice(&machine.to_le_bytes());
        bytes
    }

    /// Build a minimal fake PE image with the DLL characteristic set.
    pub(crate) fn fake_dll(machine: u16) -> Vec<u8> {
        let mut bytes = fake_pe(machine);
        bytes[0x40 + 22..0x40 + 24].copy_from_slice(&0x2000u16.to_le_bytes());
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn temp_file(name: &str, bytes: &[u8]) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("ams2-tools-pe-{}-{}", std::process::id(), name));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        fs::write(&path, bytes).unwrap();
        path
    }

    #[test]
    fn detects_machine_types() {
        for (machine, expected) in [
            (0x8664u16, Arch::X86_64),
            (0x014c, Arch::X86),
            (0xaa64, Arch::Arm64),
        ] {
            let path = temp_file("fake.exe", &test_support::fake_pe(machine));
            assert_eq!(detect_arch(&path).unwrap(), expected);
            let _ = fs::remove_dir_all(path.parent().unwrap());
        }
    }

    #[test]
    fn rejects_non_pe_files() {
        let short = temp_file("short.exe", b"MZ");
        assert!(matches!(
            detect_arch(&short).unwrap_err(),
            Error::InvalidExecutable(_)
        ));
        let _ = fs::remove_dir_all(short.parent().unwrap());

        let no_sig = temp_file("nosig.exe", &[0u8; 128]);
        assert!(detect_arch(&no_sig).is_err());
        let _ = fs::remove_dir_all(no_sig.parent().unwrap());

        let mut bad = test_support::fake_pe(0x8664);
        bad[0x40] = b'X';
        let bad_sig = temp_file("badsig.exe", &bad);
        assert!(detect_arch(&bad_sig).is_err());
        let _ = fs::remove_dir_all(bad_sig.parent().unwrap());

        let unknown = temp_file("unknown.exe", &test_support::fake_pe(0x1234));
        assert!(detect_arch(&unknown).is_err());
        let _ = fs::remove_dir_all(unknown.parent().unwrap());
    }

    #[test]
    fn rejects_out_of_range_header_offset() {
        let mut bytes = test_support::fake_pe(0x8664);
        bytes[60..64].copy_from_slice(&0xffff_fff0u32.to_le_bytes());
        let path = temp_file("far.exe", &bytes);
        assert!(matches!(
            detect_arch(&path).unwrap_err(),
            Error::InvalidExecutable(_)
        ));
        let _ = fs::remove_dir_all(path.parent().unwrap());
    }

    #[test]
    fn inspects_in_memory_images_and_dll_flag() {
        let exe = test_support::fake_pe(0x8664);
        let info = inspect_bytes(&exe).unwrap();
        assert_eq!(info.arch, Arch::X86_64);
        assert!(!info.is_dll);

        let dll = test_support::fake_dll(0x014c);
        let info = inspect_bytes(&dll).unwrap();
        assert_eq!(info.arch, Arch::X86);
        assert!(info.is_dll);

        assert!(inspect_bytes(b"MZ").is_err());
        assert!(inspect_bytes(&test_support::fake_pe(0x1234)).is_err());
    }
}
