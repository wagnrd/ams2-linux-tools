//! Generated `ReShade.ini` seed and shader directory layout.
//!
//! We only ever write `ReShade.ini` if none exists (P1). ReShade's runtime
//! resolves the shader search paths relative to the game directory and falls
//! back to `%TEMP%\ReShade` when `IntermediateCachePath` is unset — which is why
//! we deliberately omit that key instead of hardcoding a Windows user path (P3).
//! Keys and values mirror what ReShade writes and what LeShade seeds.

use crate::sha256::sha256_hex;

/// Name of the ReShade configuration file in the game root.
pub const RESHADE_INI_NAME: &str = "ReShade.ini";
/// Parent directory holding ReShade's shader and texture directories.
pub const SHADER_ROOT_DIR: &str = "reshade-shaders";
/// Directory holding ReShade effect files (`.fx`).
pub const SHADER_DIR: &str = "reshade-shaders/Shaders";
/// Directory holding effect textures.
pub const TEXTURE_DIR: &str = "reshade-shaders/Textures";

/// Minimal seed contents for a fresh `ReShade.ini` (CRLF line endings for the
/// Windows guest; ReShade's INI parser accepts both, and Windows tools expect
/// CRLF).
pub const DEFAULT_INI: &str = concat!(
    "[GENERAL]\r\n",
    "EffectSearchPaths=.\\reshade-shaders\\Shaders\\**\r\n",
    "TextureSearchPaths=.\\reshade-shaders\\Textures\\**\r\n",
    "PresetPath=.\\ReShadePreset.ini\r\n",
);

/// SHA-256 of [`DEFAULT_INI`] bytes.
#[must_use]
pub fn default_ini_sha256() -> String {
    sha256_hex(DEFAULT_INI.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_ini_points_at_shader_directories() {
        assert!(DEFAULT_INI.starts_with("[GENERAL]\r\n"));
        assert!(DEFAULT_INI.contains(r"EffectSearchPaths=.\reshade-shaders\Shaders\**"));
        assert!(DEFAULT_INI.contains(r"TextureSearchPaths=.\reshade-shaders\Textures\**"));
        assert!(DEFAULT_INI.contains(r"PresetPath=.\ReShadePreset.ini"));
        assert!(!DEFAULT_INI.contains("IntermediateCachePath"));
        assert!(DEFAULT_INI.ends_with("\r\n"));
        assert_eq!(default_ini_sha256().len(), 64);
    }
}
