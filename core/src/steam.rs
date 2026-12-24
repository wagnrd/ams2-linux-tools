//! Steam library discovery (Linux layouts: native, Flatpak, legacy symlinks).
//!
//! Mirrors the portable half of AMS2CM's `Steam.cs` (parse `libraryfolders.vdf`,
//! find the app's library); the Windows registry lookup has no Linux equivalent.
//! Paths are always derived from the environment at runtime (invariant P3).

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::vdf::{self, VdfValue};

/// Ordered list of well-known Steam root locations under a user's home directory.
///
/// Native Steam first, then Flatpak Steam, then legacy `~/.steam` symlinks.
#[must_use]
pub fn candidate_steam_roots(home: &Path) -> Vec<PathBuf> {
    vec![
        home.join(".local/share/Steam"),
        home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"),
        home.join(".steam/steam"),
        home.join(".steam/root"),
    ]
}

/// First candidate Steam root that has a `steamapps/libraryfolders.vdf`.
#[must_use]
pub fn find_steam_root(home: &Path) -> Option<PathBuf> {
    candidate_steam_roots(home)
        .into_iter()
        .find(|root| root.join("steamapps/libraryfolders.vdf").is_file())
}

/// Parsed subset of `appmanifest_<appid>.acf`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppManifest {
    pub app_id: String,
    pub installdir: String,
}

/// Read `steamapps/appmanifest_<appid>.acf`.
pub fn read_app_manifest(manifest_path: &Path) -> Result<AppManifest> {
    let text = std::fs::read_to_string(manifest_path).map_err(|e| Error::io(manifest_path, e))?;
    let VdfValue::Obj(root) = vdf::parse(&text)? else {
        return Err(Error::Vdf("app manifest root is not an object".into()));
    };
    let app = vdf::get_obj(&root, "AppState")
        .ok_or_else(|| Error::Vdf("app manifest has no AppState object".into()))?;
    let app_id = vdf::get_str(app, "appid")
        .ok_or_else(|| Error::Vdf("app manifest has no appid".into()))?
        .to_string();
    let installdir = vdf::get_str(app, "installdir")
        .ok_or_else(|| Error::Vdf("app manifest has no installdir".into()))?
        .to_string();
    Ok(AppManifest { app_id, installdir })
}

/// Read the library paths listed in `<steam_root>/steamapps/libraryfolders.vdf`.
///
/// Handles both the modern format (`"0" { "path" "/..." ... }`) and the legacy
/// flat format (`"1" "/mnt/library"`), skipping non-library metadata entries.
pub fn read_library_folders(steam_root: &Path) -> Result<Vec<PathBuf>> {
    let path = steam_root.join("steamapps/libraryfolders.vdf");
    let text = std::fs::read_to_string(&path).map_err(|e| Error::io(&path, e))?;
    let VdfValue::Obj(root) = vdf::parse(&text)? else {
        return Err(Error::Vdf(
            "libraryfolders.vdf root is not an object".into(),
        ));
    };
    let folders = vdf::get_obj(&root, "libraryfolders")
        .ok_or_else(|| Error::Vdf("libraryfolders.vdf has no libraryfolders object".into()))?;

    let mut out: Vec<PathBuf> = Vec::new();
    for (key, value) in folders {
        if !key.chars().all(|c| c.is_ascii_digit()) {
            continue; // metadata such as TimeNextStatsReport / ContentStatsID
        }
        let Some(path_str) = (match value {
            VdfValue::Str(s) => Some(s.as_str()),
            VdfValue::Obj(obj) => match vdf::get(obj, "path") {
                Some(VdfValue::Str(s)) => Some(s.as_str()),
                _ => None,
            },
        }) else {
            continue;
        };
        if path_str.is_empty() {
            continue;
        }
        let path = PathBuf::from(path_str);
        if !out.contains(&path) {
            out.push(path);
        }
    }
    Ok(out)
}

/// Find the library that contains the app manifest for `app_id`.
#[must_use]
pub fn find_app_library(libraries: &[PathBuf], app_id: &str) -> Option<PathBuf> {
    libraries
        .iter()
        .find(|library| {
            library
                .join("steamapps")
                .join(format!("appmanifest_{app_id}.acf"))
                .is_file()
        })
        .cloned()
}

/// Whether `installdir` from an app manifest is a single safe path component.
///
/// Guards against a hostile or corrupt manifest escaping the `common/` directory.
#[must_use]
pub(crate) fn is_safe_installdir(installdir: &str) -> bool {
    !installdir.is_empty()
        && installdir != "."
        && installdir != ".."
        && !installdir.contains('/')
        && !installdir.contains('\\')
        && !installdir.contains('\0')
}

#[cfg(test)]
pub(crate) mod test_support {
    use std::path::Path;

    /// Write a minimal libraryfolders.vdf describing the given library roots.
    pub(crate) fn write_library_folders(steam_root: &Path, libraries: &[&Path]) {
        let steamapps = steam_root.join("steamapps");
        std::fs::create_dir_all(&steamapps).unwrap();
        let mut text = String::from("\"libraryfolders\"\n{\n");
        for (index, library) in libraries.iter().enumerate() {
            text.push_str(&format!(
                "\t\"{index}\"\n\t{{\n\t\t\"path\"\t\"{}\"\n\t}}\n",
                library.display()
            ));
        }
        text.push_str("}\n");
        std::fs::write(steamapps.join("libraryfolders.vdf"), text).unwrap();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("ams2-tools-steam-{}-{}", std::process::id(), name));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn candidate_order_prefers_native_steam() {
        let home = Path::new("/home/user");
        let candidates = candidate_steam_roots(home);
        assert_eq!(
            candidates[0],
            PathBuf::from("/home/user/.local/share/Steam")
        );
        assert!(
            candidates
                .iter()
                .any(|p| p.ends_with(".var/app/com.valvesoftware.Steam/.local/share/Steam"))
        );
    }

    #[test]
    fn reads_modern_and_legacy_library_folders() {
        let root = temp_dir("lf");
        let steamapps = root.join("steamapps");
        std::fs::create_dir_all(&steamapps).unwrap();
        std::fs::write(
            steamapps.join("libraryfolders.vdf"),
            r#""libraryfolders"
{
    "0" { "path" "/steam" "label" "" "apps" { "1066890" "1" } }
    "1" { "path" "/games/SteamLibrary" }
    "2" "/old/format/library"
    "TimeNextStatsReport" "123"
    "ContentStatsID" "-1"
}
"#,
        )
        .unwrap();
        assert_eq!(
            read_library_folders(&root).unwrap(),
            vec![
                PathBuf::from("/steam"),
                PathBuf::from("/games/SteamLibrary"),
                PathBuf::from("/old/format/library")
            ]
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn finds_library_by_manifest() {
        let base = temp_dir("lib");
        let lib_a = base.join("a");
        let lib_b = base.join("b");
        std::fs::create_dir_all(lib_a.join("steamapps")).unwrap();
        std::fs::create_dir_all(lib_b.join("steamapps")).unwrap();
        std::fs::write(
            lib_b.join("steamapps/appmanifest_1066890.acf"),
            r#""AppState" { "appid" "1066890" "installdir" "Automobilista 2" }"#,
        )
        .unwrap();
        let found = find_app_library(&[lib_a.clone(), lib_b.clone()], "1066890");
        assert_eq!(found, Some(lib_b));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn parses_manifest_and_checks_installdir_safety() {
        let root = temp_dir("manifest");
        let path = root.join("appmanifest_1066890.acf");
        std::fs::write(
            &path,
            r#""AppState" { "appid" "1066890" "installdir" "Automobilista 2" "StateFlags" "4" }"#,
        )
        .unwrap();
        let manifest = read_app_manifest(&path).unwrap();
        assert_eq!(manifest.app_id, "1066890");
        assert_eq!(manifest.installdir, "Automobilista 2");
        assert!(is_safe_installdir(&manifest.installdir));
        assert!(!is_safe_installdir("../escape"));
        assert!(!is_safe_installdir("a/b"));
        assert!(!is_safe_installdir(""));
        let _ = std::fs::remove_dir_all(&root);
    }
}
