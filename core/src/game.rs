//! Automobilista 2 installation model and locator.
//!
//! All paths are resolved from the actual environment (invariant P3): Steam root
//! candidates → `libraryfolders.vdf` → `appmanifest_1066890.acf` → game dir →
//! executable (architecture detection) → optional Proton prefix.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::pe::{self, Arch};
use crate::steam;

/// Steam AppID of Automobilista 2 (verified 2026-12-24, `docs/03-domain-notes.md`).
pub const AMS2_APP_ID: &str = "1066890";
/// AVX2 game executable — preferred, launched by default.
pub const AMS2_AVX_EXE: &str = "AMS2AVX.exe";
/// Non-AVX fallback executable.
pub const AMS2_EXE: &str = "AMS2.exe";

/// A located Automobilista 2 installation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ams2Install {
    /// Steam root that owns `libraryfolders.vdf`.
    pub steam_root: PathBuf,
    /// Library root containing the game (the directory that holds `steamapps/`).
    pub library_root: PathBuf,
    /// The game directory itself (`.../steamapps/common/Automobilista 2`).
    pub game_root: PathBuf,
    /// Game executable used for architecture detection (`AMS2AVX.exe` or `AMS2.exe`).
    pub executable: PathBuf,
    /// Machine architecture of [`Self::executable`].
    pub arch: Arch,
    /// Proton prefix (`.../compatdata/1066890/pfx`) if it exists.
    pub prefix: Option<PathBuf>,
}

/// Locate AMS2 by searching the well-known Steam locations under `home`.
pub fn locate(home: &Path) -> Result<Ams2Install> {
    let steam_root = steam::find_steam_root(home).ok_or_else(|| {
        Error::GameNotFound(format!(
            "no Steam installation found under {}",
            home.display()
        ))
    })?;
    locate_in_steam_root(&steam_root)
}

/// Locate AMS2 within a given Steam root (using its `libraryfolders.vdf`).
pub fn locate_in_steam_root(steam_root: &Path) -> Result<Ams2Install> {
    if !steam_root.is_dir() {
        return Err(Error::GameNotFound(format!(
            "Steam root {} does not exist",
            steam_root.display()
        )));
    }

    let mut libraries: Vec<PathBuf> = vec![steam_root.to_path_buf()];
    if steam_root.join("steamapps/libraryfolders.vdf").is_file() {
        for library in steam::read_library_folders(steam_root)? {
            if !libraries.contains(&library) {
                libraries.push(library);
            }
        }
    }

    let library_root = steam::find_app_library(&libraries, AMS2_APP_ID).ok_or_else(|| {
        Error::GameNotFound(format!(
            "app {AMS2_APP_ID} not found in any Steam library of {}",
            steam_root.display()
        ))
    })?;

    let manifest_path = library_root
        .join("steamapps")
        .join(format!("appmanifest_{AMS2_APP_ID}.acf"));
    let manifest = steam::read_app_manifest(&manifest_path)?;
    if !steam::is_safe_installdir(&manifest.installdir) {
        return Err(Error::Vdf(format!(
            "refusing suspicious installdir {:?} in {}",
            manifest.installdir,
            manifest_path.display()
        )));
    }

    let game_root = library_root
        .join("steamapps")
        .join("common")
        .join(&manifest.installdir);
    if !game_root.is_dir() {
        return Err(Error::GameNotFound(format!(
            "game directory {} does not exist",
            game_root.display()
        )));
    }

    let avx = game_root.join(AMS2_AVX_EXE);
    let plain = game_root.join(AMS2_EXE);
    let executable = if avx.is_file() {
        avx
    } else if plain.is_file() {
        plain
    } else {
        return Err(Error::ExecutableNotFound(game_root));
    };
    let arch = pe::detect_arch(&executable)?;

    let prefix_dir = library_root
        .join("steamapps")
        .join("compatdata")
        .join(AMS2_APP_ID)
        .join("pfx");
    let prefix = if prefix_dir.is_dir() {
        Some(prefix_dir)
    } else {
        None
    };

    Ok(Ams2Install {
        steam_root: steam_root.to_path_buf(),
        library_root,
        game_root,
        executable,
        arch,
        prefix,
    })
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;
    use crate::pe::test_support::fake_pe;

    /// Create a fake Steam root containing a fake AMS2 install.
    ///
    /// - `machine`: PE machine type of the fake executable(s)
    /// - `with_avx`: whether `AMS2AVX.exe` exists (otherwise only `AMS2.exe`)
    /// - `with_prefix`: whether `compatdata/1066890/pfx` exists
    pub(crate) fn fake_steam_root(
        base: &Path,
        machine: u16,
        with_avx: bool,
        with_prefix: bool,
    ) -> PathBuf {
        let steam_root = base.join("steam-root");
        let steamapps = steam_root.join("steamapps");
        let game_root = steamapps.join("common/Automobilista 2");
        std::fs::create_dir_all(&game_root).unwrap();

        let mut vdf = String::from("\"libraryfolders\"\n{\n");
        vdf.push_str(&format!(
            "\t\"0\"\n\t{{\n\t\t\"path\"\t\"{}\"\n\t\t\"apps\"\n\t\t{{\n\t\t\t\"1066890\"\t\"123\"\n\t\t}}\n\t}}\n",
            steam_root.display()
        ));
        vdf.push_str("}\n");
        std::fs::write(steamapps.join("libraryfolders.vdf"), vdf).unwrap();

        std::fs::write(
            steamapps.join("appmanifest_1066890.acf"),
            "\"AppState\"\n{\n\t\"appid\"\t\"1066890\"\n\t\"installdir\"\t\"Automobilista 2\"\n}\n",
        )
        .unwrap();

        if with_avx {
            std::fs::write(game_root.join(AMS2_AVX_EXE), fake_pe(machine)).unwrap();
        }
        std::fs::write(game_root.join(AMS2_EXE), fake_pe(machine)).unwrap();

        if with_prefix {
            std::fs::create_dir_all(steamapps.join("compatdata/1066890/pfx/drive_c")).unwrap();
        }
        steam_root
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("ams2-tools-game-{}-{}", std::process::id(), name));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn locates_full_install_with_avx_executable_and_prefix() {
        let base = temp_dir("full");
        let root = test_support::fake_steam_root(&base, 0x8664, true, true);
        let install = locate_in_steam_root(&root).unwrap();
        assert_eq!(install.arch, Arch::X86_64);
        assert_eq!(install.executable, install.game_root.join(AMS2_AVX_EXE));
        assert_eq!(
            install.game_root,
            root.join("steamapps/common/Automobilista 2")
        );
        assert_eq!(install.library_root, root);
        assert_eq!(install.steam_root, root);
        assert_eq!(
            install.prefix,
            Some(root.join("steamapps/compatdata/1066890/pfx"))
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn falls_back_to_plain_executable_and_no_prefix() {
        let base = temp_dir("fallback");
        let root = test_support::fake_steam_root(&base, 0x014c, false, false);
        let install = locate_in_steam_root(&root).unwrap();
        assert_eq!(install.arch, Arch::X86);
        assert_eq!(install.executable, install.game_root.join(AMS2_EXE));
        assert_eq!(install.prefix, None);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn follows_libraryfolders_to_secondary_library() {
        let base = temp_dir("secondary");
        let steam_root = base.join("steam-root");
        let library = base.join("second-library");
        let game_root = library.join("steamapps/common/Automobilista 2");
        std::fs::create_dir_all(&game_root).unwrap();
        std::fs::create_dir_all(steam_root.join("steamapps")).unwrap();
        crate::steam::test_support::write_library_folders(&steam_root, &[&steam_root, &library]);
        std::fs::write(
            library.join("steamapps/appmanifest_1066890.acf"),
            "\"AppState\" { \"appid\" \"1066890\" \"installdir\" \"Automobilista 2\" }",
        )
        .unwrap();
        std::fs::write(
            game_root.join(AMS2_AVX_EXE),
            crate::pe::test_support::fake_pe(0x8664),
        )
        .unwrap();

        let install = locate_in_steam_root(&steam_root).unwrap();
        assert_eq!(install.library_root, library);
        assert_eq!(install.game_root, game_root);
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn missing_install_is_game_not_found() {
        let base = temp_dir("missing");
        let steam_root = base.join("steam-root");
        std::fs::create_dir_all(steam_root.join("steamapps")).unwrap();
        std::fs::write(
            steam_root.join("steamapps/libraryfolders.vdf"),
            "\"libraryfolders\" { \"0\" { \"path\" \"/nonexistent\" } }",
        )
        .unwrap();
        let err = locate_in_steam_root(&steam_root).unwrap_err();
        assert!(matches!(err, Error::GameNotFound(_)), "got {err:?}");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn rejects_hostile_installdir() {
        let base = temp_dir("hostile");
        let steam_root = base.join("steam-root");
        std::fs::create_dir_all(steam_root.join("steamapps/common")).unwrap();
        std::fs::write(
            steam_root.join("steamapps/appmanifest_1066890.acf"),
            "\"AppState\" { \"appid\" \"1066890\" \"installdir\" \"../evil\" }",
        )
        .unwrap();
        let err = locate_in_steam_root(&steam_root).unwrap_err();
        assert!(matches!(err, Error::Vdf(_)), "got {err:?}");
        let _ = std::fs::remove_dir_all(&base);
    }
}
