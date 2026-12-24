//! Minimal read-only ZIP reader, purpose-built for the ReShade setup executable.
//!
//! `ReShade_Setup_<version>.exe` is a self-extracting archive that is also a valid
//! ZIP file containing `ReShade32.dll`, `ReShade64.dll` and JSON metadata. We only
//! ever read a single named entry into memory — no path-based extraction, so
//! traversal attacks are structurally impossible (P1/P2).
//!
//! Supported: single-disk non-ZIP64 archives, methods 0 (stored) and 8 (deflate),
//! CRC-32 verification, bounded output size. Anything else is rejected loudly.

use crate::error::{Error, Result};

const EOCD_SIG: u32 = 0x0605_4b50;
const CENTRAL_SIG: u32 = 0x0201_4b50;
const LOCAL_SIG: u32 = 0x0403_4b50;
const EOCD_MIN_LEN: usize = 22;
const MAX_COMMENT_LEN: usize = 65_535;
const ZIP64_SENTINEL_16: u16 = 0xffff;
const ZIP64_SENTINEL_32: u32 = 0xffff_ffff;
const FLAG_ENCRYPTED: u16 = 0x0001;

/// One central-directory entry of a ZIP archive.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub flags: u16,
    pub method: u16,
    pub crc32: u32,
    pub compressed_size: u32,
    pub uncompressed_size: u32,
    pub local_header_offset: u32,
}

fn read_u16(data: &[u8], offset: usize) -> Result<u16> {
    let bytes = data
        .get(offset..offset + 2)
        .ok_or_else(|| Error::Archive("unexpected end of archive".into()))?;
    Ok(u16::from_le_bytes([bytes[0], bytes[1]]))
}

fn read_u32(data: &[u8], offset: usize) -> Result<u32> {
    let bytes = data
        .get(offset..offset + 4)
        .ok_or_else(|| Error::Archive("unexpected end of archive".into()))?;
    Ok(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
}

/// Upper bound for bytes appended after the EOCD record (e.g. an Authenticode
/// signature on a signed self-extracting setup exe).
const MAX_TRAILING_OVERLAY: usize = 1024 * 1024;

/// Locate the End Of Central Directory record and return its offset.
///
/// Normally the EOCD is followed only by an optional comment up to the end of
/// the file. Signed Windows self-extractors (like the ReShade setup exe) append
/// an Authenticode signature blob after the EOCD, so a record followed by a
/// trailing overlay is also accepted when it points at a plausible central
/// directory.
fn find_eocd(data: &[u8]) -> Result<usize> {
    if data.len() < EOCD_MIN_LEN {
        return Err(Error::Archive("file too small to be a ZIP archive".into()));
    }
    let window = EOCD_MIN_LEN + MAX_COMMENT_LEN + MAX_TRAILING_OVERLAY;
    let search_start = data.len().saturating_sub(window);
    for pos in (search_start..=data.len() - EOCD_MIN_LEN).rev() {
        if read_u32(data, pos)? != EOCD_SIG {
            continue;
        }
        let comment_len = usize::from(read_u16(data, pos + 20)?);
        let record_end = pos + EOCD_MIN_LEN + comment_len;
        if record_end == data.len() {
            return Ok(pos);
        }
        if record_end > data.len() {
            continue;
        }
        // Trailing signature/overlay: only trust the record if it points at a
        // central-directory signature (or declares an empty archive).
        let total_entries = read_u16(data, pos + 10)?;
        let cd_size = read_u32(data, pos + 12)?;
        if total_entries == 0 {
            return Ok(pos);
        }
        if let Some(cd_start) = pos.checked_sub(cd_size as usize)
            && read_u32(data, cd_start).ok() == Some(CENTRAL_SIG)
        {
            return Ok(pos);
        }
    }
    Err(Error::Archive(
        "end-of-central-directory record not found".into(),
    ))
}

/// Find a named entry in the central directory.
pub fn find_entry(data: &[u8], name: &str) -> Result<Option<Entry>> {
    let eocd = find_eocd(data)?;
    let disk = read_u16(data, eocd + 4)?;
    let cd_disk = read_u16(data, eocd + 6)?;
    let entries_on_disk = read_u16(data, eocd + 8)?;
    let total_entries = read_u16(data, eocd + 10)?;
    let cd_size = read_u32(data, eocd + 12)?;
    let cd_offset = read_u32(data, eocd + 16)?;

    if disk != 0 || cd_disk != 0 || entries_on_disk != total_entries {
        return Err(Error::Archive(
            "multi-disk archives are not supported".into(),
        ));
    }
    if total_entries == ZIP64_SENTINEL_16
        || cd_size == ZIP64_SENTINEL_32
        || cd_offset == ZIP64_SENTINEL_32
    {
        return Err(Error::Archive("ZIP64 archives are not supported".into()));
    }

    // Self-extracting archives (e.g. the ReShade setup exe) prepend a PE stub
    // to a ZIP file; central-directory and local-header offsets are relative to
    // the start of the ZIP payload, not the file. Re-anchor them by the gap
    // between the recorded central-directory offset and its actual position
    // (`cd_size` bytes before the EOCD record).
    let actual_cd_start = eocd
        .checked_sub(cd_size as usize)
        .ok_or_else(|| Error::Archive("central directory out of range".into()))?;
    let stored_cd_start = cd_offset as usize;
    if stored_cd_start > actual_cd_start {
        return Err(Error::Archive("central directory out of range".into()));
    }
    let concat = u32::try_from(actual_cd_start - stored_cd_start)
        .map_err(|_| Error::Archive("archive prefix too large".into()))?;

    let mut pos = actual_cd_start;
    for _ in 0..total_entries {
        if read_u32(data, pos)? != CENTRAL_SIG {
            return Err(Error::Archive(format!(
                "bad central directory signature at byte {pos}"
            )));
        }
        let flags = read_u16(data, pos + 8)?;
        let method = read_u16(data, pos + 10)?;
        let crc32 = read_u32(data, pos + 16)?;
        let compressed_size = read_u32(data, pos + 20)?;
        let uncompressed_size = read_u32(data, pos + 24)?;
        let name_len = usize::from(read_u16(data, pos + 28)?);
        let extra_len = usize::from(read_u16(data, pos + 30)?);
        let comment_len = usize::from(read_u16(data, pos + 32)?);
        let local_header_offset = read_u32(data, pos + 42)?
            .checked_add(concat)
            .ok_or_else(|| Error::Archive("local header offset overflow".into()))?;

        if compressed_size == ZIP64_SENTINEL_32 || uncompressed_size == ZIP64_SENTINEL_32 {
            return Err(Error::Archive("ZIP64 entries are not supported".into()));
        }

        let name_bytes = data
            .get(pos + 46..pos + 46 + name_len)
            .ok_or_else(|| Error::Archive("central directory entry out of range".into()))?;
        let entry_name = std::str::from_utf8(name_bytes)
            .map_err(|_| Error::Archive("entry name is not valid UTF-8".into()))?;

        if entry_name == name {
            return Ok(Some(Entry {
                name: entry_name.to_string(),
                flags,
                method,
                crc32,
                compressed_size,
                uncompressed_size,
                local_header_offset,
            }));
        }

        pos += 46 + name_len + extra_len + comment_len;
    }
    Ok(None)
}

/// Read and decompress one entry, refusing outputs larger than `max_size` bytes.
pub fn read_entry(data: &[u8], entry: &Entry, max_size: usize) -> Result<Vec<u8>> {
    if entry.flags & FLAG_ENCRYPTED != 0 {
        return Err(Error::Archive(format!(
            "entry '{}' is encrypted",
            entry.name
        )));
    }
    let uncompressed_size = entry.uncompressed_size as usize;
    if uncompressed_size > max_size {
        return Err(Error::Archive(format!(
            "entry '{}' declares {uncompressed_size} bytes, limit is {max_size}",
            entry.name
        )));
    }

    let local = entry.local_header_offset as usize;
    if read_u32(data, local)? != LOCAL_SIG {
        return Err(Error::Archive(format!(
            "bad local header signature for '{}'",
            entry.name
        )));
    }
    let name_len = usize::from(read_u16(data, local + 26)?);
    let extra_len = usize::from(read_u16(data, local + 28)?);
    let data_start = local
        .checked_add(30)
        .and_then(|p| p.checked_add(name_len))
        .and_then(|p| p.checked_add(extra_len))
        .ok_or_else(|| Error::Archive("local header out of range".into()))?;
    let data_end = data_start
        .checked_add(entry.compressed_size as usize)
        .ok_or_else(|| Error::Archive("entry data out of range".into()))?;
    let compressed = data
        .get(data_start..data_end)
        .ok_or_else(|| Error::Archive("entry data out of range".into()))?;

    let output = match entry.method {
        0 => compressed.to_vec(),
        8 => miniz_oxide::inflate::decompress_to_vec_with_limit(compressed, max_size)
            .map_err(|e| Error::Archive(format!("deflate error for '{}': {e:?}", entry.name)))?,
        other => {
            return Err(Error::Archive(format!(
                "unsupported compression method {other} for '{}'",
                entry.name
            )));
        }
    };

    if output.len() != uncompressed_size {
        return Err(Error::Archive(format!(
            "size mismatch for '{}': expected {uncompressed_size}, got {}",
            entry.name,
            output.len()
        )));
    }
    if crc32(&output) != entry.crc32 {
        return Err(Error::Archive(format!(
            "CRC-32 mismatch for '{}'",
            entry.name
        )));
    }
    Ok(output)
}

/// Standard CRC-32 (IEEE, reflected polynomial 0xEDB88320).
#[must_use]
pub fn crc32(data: &[u8]) -> u32 {
    let mut crc = 0xffff_ffffu32;
    for &byte in data {
        crc ^= u32::from(byte);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xedb8_8320 & mask);
        }
    }
    !crc
}

#[cfg(test)]
pub(crate) mod test_support {
    /// Build a minimal single-entry ZIP archive in memory.
    ///
    /// `deflate = false` stores the data uncompressed (method 0), `true` compresses
    /// it with raw DEFLATE (method 8).
    pub(crate) fn build_zip(entries: &[(&str, &[u8])], deflate: bool) -> Vec<u8> {
        let mut out = Vec::new();
        let mut central = Vec::new();
        for (name, data) in entries {
            let crc = super::crc32(data);
            let (method, payload): (u16, Vec<u8>) = if deflate {
                (8, miniz_oxide::deflate::compress_to_vec(data, 6))
            } else {
                (0, data.to_vec())
            };
            let local_offset = out.len() as u32;
            out.extend_from_slice(&0x0403_4b50u32.to_le_bytes());
            out.extend_from_slice(&20u16.to_le_bytes()); // version needed
            out.extend_from_slice(&0u16.to_le_bytes()); // flags
            out.extend_from_slice(&method.to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes()); // time
            out.extend_from_slice(&0u16.to_le_bytes()); // date
            out.extend_from_slice(&crc.to_le_bytes());
            out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            out.extend_from_slice(&(data.len() as u32).to_le_bytes());
            out.extend_from_slice(&(name.len() as u16).to_le_bytes());
            out.extend_from_slice(&0u16.to_le_bytes()); // extra len
            out.extend_from_slice(name.as_bytes());
            out.extend_from_slice(&payload);

            central.extend_from_slice(&0x0201_4b50u32.to_le_bytes());
            central.extend_from_slice(&20u16.to_le_bytes()); // version made by
            central.extend_from_slice(&20u16.to_le_bytes()); // version needed
            central.extend_from_slice(&0u16.to_le_bytes()); // flags
            central.extend_from_slice(&method.to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes()); // time
            central.extend_from_slice(&0u16.to_le_bytes()); // date
            central.extend_from_slice(&crc.to_le_bytes());
            central.extend_from_slice(&(payload.len() as u32).to_le_bytes());
            central.extend_from_slice(&(data.len() as u32).to_le_bytes());
            central.extend_from_slice(&(name.len() as u16).to_le_bytes());
            central.extend_from_slice(&0u16.to_le_bytes()); // extra len
            central.extend_from_slice(&0u16.to_le_bytes()); // comment len
            central.extend_from_slice(&0u16.to_le_bytes()); // disk start
            central.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
            central.extend_from_slice(&0u32.to_le_bytes()); // external attrs
            central.extend_from_slice(&local_offset.to_le_bytes());
            central.extend_from_slice(name.as_bytes());
        }
        let cd_offset = out.len() as u32;
        let cd_size = central.len() as u32;
        let count = entries.len() as u16;
        out.extend_from_slice(&central);
        out.extend_from_slice(&0x0605_4b50u32.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // disk
        out.extend_from_slice(&0u16.to_le_bytes()); // cd disk
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&count.to_le_bytes());
        out.extend_from_slice(&cd_size.to_le_bytes());
        out.extend_from_slice(&cd_offset.to_le_bytes());
        out.extend_from_slice(&0u16.to_le_bytes()); // comment len
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn crc32_known_vector() {
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(crc32(b""), 0);
    }

    #[test]
    fn extracts_stored_and_deflated_entries() {
        let payload = b"ReShade payload data \x00\x01\x02 with repetition repetition repetition";
        for deflate in [false, true] {
            let zip = test_support::build_zip(
                &[("ReShade64.dll", payload), ("ReShade32.dll", b"small")],
                deflate,
            );
            let entry = find_entry(&zip, "ReShade64.dll").unwrap().unwrap();
            assert_eq!(read_entry(&zip, &entry, 1024 * 1024).unwrap(), payload);
            assert!(find_entry(&zip, "missing.dll").unwrap().is_none());
        }
    }

    #[test]
    fn rejects_oversized_entry() {
        let zip = test_support::build_zip(&[("big.bin", &[7u8; 1000])], true);
        let entry = find_entry(&zip, "big.bin").unwrap().unwrap();
        assert!(matches!(
            read_entry(&zip, &entry, 100).unwrap_err(),
            Error::Archive(_)
        ));
    }

    #[test]
    fn rejects_corrupted_crc() {
        let zip = test_support::build_zip(&[("data.bin", b"hello")], false);
        let entry = find_entry(&zip, "data.bin").unwrap().unwrap();
        let mut corrupted = zip.clone();
        let data_start = entry.local_header_offset as usize + 30 + entry.name.len();
        corrupted[data_start] ^= 0xff;
        assert!(read_entry(&corrupted, &entry, 1024).is_err());
    }

    #[test]
    fn rejects_non_zip_input() {
        assert!(find_entry(b"not a zip file at all, definitely not", "x").is_err());
        assert!(find_entry(&[], "x").is_err());
    }

    #[test]
    fn handles_zip_appended_to_sfx_stub() {
        let zip = test_support::build_zip(&[("ReShade64.dll", b"payload bytes")], true);
        let mut sfx = vec![0xaa; 155_648];
        sfx.extend_from_slice(&zip);
        let entry = find_entry(&sfx, "ReShade64.dll").unwrap().unwrap();
        assert_eq!(read_entry(&sfx, &entry, 1024).unwrap(), b"payload bytes");
        assert!(find_entry(&sfx, "missing").unwrap().is_none());
    }

    #[test]
    fn handles_signature_overlay_after_eocd() {
        let zip = test_support::build_zip(&[("ReShade64.dll", b"signed payload")], true);
        let mut signed = vec![0x55; 4096];
        signed.extend_from_slice(&zip);
        signed.extend_from_slice(&[0x30, 0x82, 0x1f, 0x08, 0xde, 0xad, 0xbe, 0xef]);
        let entry = find_entry(&signed, "ReShade64.dll").unwrap().unwrap();
        assert_eq!(
            read_entry(&signed, &entry, 1024).unwrap(),
            b"signed payload"
        );
    }
}
