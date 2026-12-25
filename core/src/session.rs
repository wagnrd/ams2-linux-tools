//! Frontend-facing session facade over discovery, state and ReShade operations.
//!
//! Both `cli` and `gui` are thin wrappers over this API — neither
//! may duplicate path derivation, payload validation, conflict handling, or
//! state management (decision D9). `Session` keeps all domain logic in `core`
//! so the headless and graphical frontends expose identical behavior.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::game::{self, Ams2Install};
use crate::reshade::status::{self, ReShadeStatus};
use crate::reshade::{
    self, DllPayload, DownloadProgress, InstallOutcome, UninstallOutcome, download,
};
use crate::state::{self, HistoryEntry, StateStore};

/// Progress events reported by the pinned ReShade download-and-install flow.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallProgress {
    /// The setup executable is being downloaded.
    Downloading(DownloadProgress),
    /// The downloaded setup is being verified, extracted and installed.
    Installing,
}

/// A discovered AMS2 installation together with its opened persistent state.
///
/// `Session::discover()` derives both from the process environment (P3);
/// `Session::discover_in()` accepts explicit paths for deterministic tests.
pub struct Session {
    install: Ams2Install,
    state: StateStore,
}

impl Session {
    /// Discover AMS2 from `$HOME` and open state from `$XDG_STATE_HOME` (or its
    /// `$HOME/.local/state` fallback).
    pub fn discover() -> Result<Self> {
        let home = std::env::var_os("HOME")
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
            .ok_or_else(|| {
                Error::State("HOME is not set; cannot locate game or state directory".into())
            })?;
        let xdg_state_home = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from);
        Self::discover_in(&home, xdg_state_home.as_deref())
    }

    /// Discover AMS2 under `home` and open state at the XDG-derived location.
    ///
    /// Only an absolute `xdg_state_home` is honored, matching [`StateStore`]
    /// semantics; otherwise state lives under `home/.local/state`.
    pub fn discover_in(home: &Path, xdg_state_home: Option<&Path>) -> Result<Self> {
        let install = game::locate(home)?;
        let state_path = state::default_path_for(home, xdg_state_home);
        let state = StateStore::open(state_path)?;
        Ok(Session { install, state })
    }

    /// The located game installation.
    #[must_use]
    pub fn game(&self) -> &Ams2Install {
        &self.install
    }

    /// Path of the state file backing this session.
    #[must_use]
    pub fn state_path(&self) -> &Path {
        self.state.path()
    }

    /// Append-only operation history recorded in state.
    #[must_use]
    pub fn history(&self) -> &[HistoryEntry] {
        self.state.history()
    }

    /// Inspect ReShade status for the located game without changing anything.
    pub fn status(&self) -> Result<ReShadeStatus> {
        status::inspect(&self.install.game_root, &self.state)
    }

    /// Validate local payloads and install (or update) ReShade for the game.
    ///
    /// `payload_path` is a ReShade setup executable or standalone ReShade DLL;
    /// `hlsl_compiler_path` is an optional user-supplied `d3dcompiler_47.dll`.
    /// All validation, conflict handling, rollback and state persistence happen
    /// in `core`'s ReShade domain logic.
    pub fn install_reshade(
        &mut self,
        payload_path: &Path,
        hlsl_compiler_path: Option<&Path>,
    ) -> Result<InstallOutcome> {
        let payload = DllPayload::from_reshade_package(payload_path, self.install.arch)?;
        self.install_with_payload(&payload, hlsl_compiler_path)
    }

    /// Download the pinned ReShade setup (D8), verify it, and install/update ReShade.
    ///
    /// Only call this when the user did not supply a local payload: downloading
    /// is the user-visible opt-in alternative to `install_reshade`. Download or
    /// checksum failures return before any game-dir or state mutation.
    pub fn install_reshade_downloaded(
        &mut self,
        hlsl_compiler_path: Option<&Path>,
    ) -> Result<InstallOutcome> {
        self.install_reshade_downloaded_with_progress(hlsl_compiler_path, |_| {})
    }

    /// Like [`Session::install_reshade_downloaded`], reporting download and
    /// installation phase progress to `on_progress` on the calling thread.
    pub fn install_reshade_downloaded_with_progress<F>(
        &mut self,
        hlsl_compiler_path: Option<&Path>,
        mut on_progress: F,
    ) -> Result<InstallOutcome>
    where
        F: FnMut(InstallProgress),
    {
        let bytes = download::fetch_pinned_setup_with_progress(|progress| {
            on_progress(InstallProgress::Downloading(progress));
        })?;
        on_progress(InstallProgress::Installing);
        self.install_reshade_from_downloaded_bytes(bytes, hlsl_compiler_path)
    }

    fn install_reshade_from_downloaded_bytes(
        &mut self,
        bytes: Vec<u8>,
        hlsl_compiler_path: Option<&Path>,
    ) -> Result<InstallOutcome> {
        let payload = DllPayload::from_reshade_package_bytes(
            bytes,
            self.install.arch,
            download::RESHADE_SETUP_URL,
        )?;
        self.install_with_payload(&payload, hlsl_compiler_path)
    }

    fn install_with_payload(
        &mut self,
        payload: &DllPayload,
        hlsl_compiler_path: Option<&Path>,
    ) -> Result<InstallOutcome> {
        let hlsl_compiler = match hlsl_compiler_path {
            Some(path) => Some(DllPayload::from_dll_file(path, self.install.arch)?),
            None => None,
        };
        reshade::install(
            &self.install,
            payload,
            hlsl_compiler.as_ref(),
            &mut self.state,
        )
    }

    /// Remove files recorded as managed by `core`'s ReShade installer.
    ///
    /// User-modified files and non-empty/unmanaged directories are preserved
    /// and reported; a missing installation record is a successful no-op.
    pub fn uninstall_reshade(&mut self) -> Result<UninstallOutcome> {
        reshade::uninstall(&self.install.game_root, &mut self.state)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{AMS2_AVX_EXE, AMS2_EXE};
    use crate::pe::Arch;
    use crate::pe::test_support::{fake_dll, fake_pe};
    use crate::reshade::config::{RESHADE_INI_NAME, SHADER_ROOT_DIR};
    use crate::reshade::install::{ChangeKind, HLSL_COMPILER_NAME, PROXY_DLL_NAME};
    use crate::reshade::status::{ManagedFileHealth, ShaderDirectoryHealth, UnmanagedPathKind};
    use std::fs;

    struct Fixture {
        base: PathBuf,
        home: PathBuf,
        game_root: PathBuf,
        session: Session,
    }

    impl Fixture {
        fn new(name: &str) -> Self {
            let base = std::env::temp_dir().join(format!(
                "ams2-tools-session-{}-{}",
                std::process::id(),
                name
            ));
            let _ = fs::remove_dir_all(&base);
            fs::create_dir_all(&base).unwrap();

            let home = base.join("home");
            let steam_root = home.join(".local/share/Steam");
            let steamapps = steam_root.join("steamapps");
            let game_root = steamapps.join("common/Automobilista 2");
            fs::create_dir_all(&game_root).unwrap();

            crate::steam::test_support::write_library_folders(&steam_root, &[&steam_root]);
            fs::write(
                steamapps.join("appmanifest_1066890.acf"),
                "\"AppState\"\n{\n\t\"appid\"\t\"1066890\"\n\t\"installdir\"\t\"Automobilista 2\"\n}\n",
            )
            .unwrap();
            fs::write(game_root.join(AMS2_AVX_EXE), fake_pe(0x8664)).unwrap();
            fs::write(game_root.join(AMS2_EXE), fake_pe(0x8664)).unwrap();

            let xdg_state = base.join("xdg-state");
            let session = Session::discover_in(&home, Some(&xdg_state)).unwrap();
            Fixture {
                base,
                home,
                game_root,
                session,
            }
        }

        fn write_payload(&self, relative: &str, bytes: &[u8]) -> PathBuf {
            let path = self.base.join(relative);
            if let Some(parent) = path.parent() {
                fs::create_dir_all(parent).unwrap();
            }
            fs::write(&path, bytes).unwrap();
            path
        }

        fn game_file(&self, relative: &str) -> PathBuf {
            self.game_root.join(relative)
        }

        fn cleanup(&self) {
            let _ = fs::remove_dir_all(&self.base);
        }
    }

    #[test]
    fn session_discovers_game_state_and_reports_fresh_status() {
        let fx = Fixture::new("fresh-status");
        assert_eq!(fx.session.game().arch, Arch::X86_64);
        assert_eq!(
            fx.session.state_path(),
            fx.base.join("xdg-state/ams2-tools/state.json")
        );
        assert!(fx.session.history().is_empty());

        let status = fx.session.status().unwrap();
        assert!(!status.installed());
        assert!(status.record.is_none());
        assert!(status.managed_files.is_empty());
        assert!(status.unmanaged_paths.is_empty());
        assert_eq!(status.shader_directories.len(), 3);
        assert!(
            status
                .shader_directories
                .iter()
                .all(|dir| !dir.managed && dir.health == ShaderDirectoryHealth::Missing)
        );

        // Explicit relative XDG_STATE_HOME falls back under the given home.
        let fallback = Session::discover_in(&fx.home, Some(Path::new("relative/state"))).unwrap();
        assert_eq!(
            fallback.state_path(),
            fx.home.join(".local/state/ams2-tools/state.json")
        );
        fx.cleanup();
    }

    #[test]
    fn install_status_and_uninstall_roundtrip_reversibly() {
        let mut fx = Fixture::new("roundtrip");
        let payload_path = fx.write_payload("payloads/ReShade64.dll", &fake_dll(0x8664));

        let install = fx.session.install_reshade(&payload_path, None).unwrap();
        assert!(install.mutated());
        assert!(install.files.contains(&crate::reshade::FileChange {
            path: PROXY_DLL_NAME.into(),
            kind: ChangeKind::Created,
        }));
        assert_eq!(install.directories_created.len(), 3);
        assert_eq!(fx.session.history().len(), 1);
        assert!(fx.session.state_path().is_file());

        let status = fx.session.status().unwrap();
        assert!(status.installed());
        let record = status.record.as_ref().unwrap();
        assert_eq!(record.proxy_dll, PROXY_DLL_NAME);
        assert_eq!(record.files.len(), 2);
        assert_eq!(status.managed_files.len(), 2);
        assert!(
            status
                .managed_files
                .iter()
                .all(|file| file.health == ManagedFileHealth::Intact)
        );
        assert!(
            status
                .shader_directories
                .iter()
                .all(|dir| dir.managed && dir.health == ShaderDirectoryHealth::Present)
        );
        assert!(status.unmanaged_paths.is_empty());

        // Re-running install with the same payload is an idempotent no-op.
        let second = fx.session.install_reshade(&payload_path, None).unwrap();
        assert!(!second.mutated());
        assert!(second.files.is_empty());
        assert!(second.directories_created.is_empty());
        assert_eq!(fx.session.history().len(), 1);

        // Uninstall removes managed files/directories and clears the record.
        let uninstall = fx.session.uninstall_reshade().unwrap();
        assert!(uninstall.was_installed);
        assert!(uninstall.mutated());
        assert!(!fx.game_file(PROXY_DLL_NAME).exists());
        assert!(!fx.game_file(RESHADE_INI_NAME).exists());
        assert!(!fx.game_file(SHADER_ROOT_DIR).exists());
        assert_eq!(fx.session.history().len(), 2);
        let status = fx.session.status().unwrap();
        assert!(!status.installed());
        assert!(status.managed_files.is_empty());
        assert!(
            status
                .shader_directories
                .iter()
                .all(|dir| !dir.managed && dir.health == ShaderDirectoryHealth::Missing)
        );
        assert!(status.unmanaged_paths.is_empty());

        // Second uninstall is a successful no-op.
        let again = fx.session.uninstall_reshade().unwrap();
        assert!(!again.was_installed);
        assert!(!again.mutated());
        assert_eq!(fx.session.history().len(), 2);
        fx.cleanup();
    }

    #[test]
    fn status_distinguishes_modified_missing_and_not_regular_files() {
        let mut fx = Fixture::new("health");
        let payload_path = fx.write_payload("payloads/ReShade64.dll", &fake_dll(0x8664));
        let mut compiler_bytes = fake_dll(0x8664);
        compiler_bytes.extend_from_slice(b"compiler");
        let compiler_path = fx.write_payload("payloads/d3dcompiler_47.dll", &compiler_bytes);

        fx.session
            .install_reshade(&payload_path, Some(&compiler_path))
            .unwrap();

        // Modify the proxy DLL, remove the compiler DLL, and replace the INI with
        // a directory (not a regular file).
        let mut modified = fake_dll(0x8664);
        modified.push(0xAA);
        fs::write(fx.game_file(PROXY_DLL_NAME), &modified).unwrap();
        fs::remove_file(fx.game_file(HLSL_COMPILER_NAME)).unwrap();
        fs::remove_file(fx.game_file(RESHADE_INI_NAME)).unwrap();
        fs::create_dir(fx.game_file(RESHADE_INI_NAME)).unwrap();

        // Remove one managed shader directory and occupy it with a regular file.
        let textures = fx.game_file("reshade-shaders/Textures");
        fs::remove_dir(&textures).unwrap();
        fs::write(&textures, b"not a directory").unwrap();

        let status = fx.session.status().unwrap();
        let health_by_path = status
            .managed_files
            .iter()
            .map(|file| (file.path.as_str(), file.health))
            .collect::<Vec<_>>();
        assert!(health_by_path.contains(&(PROXY_DLL_NAME, ManagedFileHealth::Modified)));
        assert!(health_by_path.contains(&(HLSL_COMPILER_NAME, ManagedFileHealth::Missing)));
        assert!(health_by_path.contains(&(RESHADE_INI_NAME, ManagedFileHealth::NotRegularFile)));

        let textures_status = status
            .shader_directories
            .iter()
            .find(|dir| dir.path == "reshade-shaders/Textures")
            .unwrap();
        assert!(textures_status.managed);
        assert_eq!(textures_status.health, ShaderDirectoryHealth::NotDirectory);
        fx.cleanup();
    }

    #[test]
    fn status_reports_unmanaged_target_paths_and_conflicts() {
        let mut fx = Fixture::new("unmanaged");
        fs::write(fx.game_file(PROXY_DLL_NAME), b"user dxgi").unwrap();
        fs::write(fx.game_file(RESHADE_INI_NAME), b"user ini").unwrap();
        fs::create_dir_all(fx.game_file("reshade-shaders/Shaders")).unwrap();

        let status = fx.session.status().unwrap();
        assert!(!status.installed());
        assert!(status.managed_files.is_empty());
        assert!(status.shader_directories.iter().any(|dir| {
            dir.path == "reshade-shaders/Shaders"
                && !dir.managed
                && dir.health == ShaderDirectoryHealth::Present
        }));
        assert!(status.unmanaged_paths.iter().any(|path| {
            path.path == PROXY_DLL_NAME && path.kind == UnmanagedPathKind::RegularFile
        }));
        assert!(status.unmanaged_paths.iter().any(|path| {
            path.path == RESHADE_INI_NAME && path.kind == UnmanagedPathKind::RegularFile
        }));

        // Conflict is surfaced by core and leaves the pre-existing files intact.
        let payload_path = fx.write_payload("payloads/ReShade64.dll", &fake_dll(0x8664));
        let err = fx.session.install_reshade(&payload_path, None).unwrap_err();
        assert!(matches!(err, Error::Conflict { .. }), "got {err:?}");
        assert_eq!(
            fs::read(fx.game_file(PROXY_DLL_NAME)).unwrap(),
            b"user dxgi"
        );
        assert!(!fx.game_file(SHADER_ROOT_DIR).join("Textures").exists());
        assert_eq!(fx.session.history().len(), 0);
        fx.cleanup();
    }

    #[test]
    fn existing_ini_is_preserved_and_reported_unmanaged_after_install() {
        let mut fx = Fixture::new("existing-ini");
        fs::write(fx.game_file(RESHADE_INI_NAME), b"user config\r\n").unwrap();
        let payload_path = fx.write_payload("payloads/ReShade64.dll", &fake_dll(0x8664));

        let outcome = fx.session.install_reshade(&payload_path, None).unwrap();
        assert!(outcome.files.contains(&crate::reshade::FileChange {
            path: RESHADE_INI_NAME.into(),
            kind: ChangeKind::SkippedExisting,
        }));

        let status = fx.session.status().unwrap();
        assert!(status.installed());
        assert!(status.unmanaged_paths.iter().any(|path| {
            path.path == RESHADE_INI_NAME && path.kind == UnmanagedPathKind::RegularFile
        }));

        fx.session.uninstall_reshade().unwrap();
        assert_eq!(
            fs::read_to_string(fx.game_file(RESHADE_INI_NAME)).unwrap(),
            "user config\r\n"
        );
        fx.cleanup();
    }

    fn fake_setup_exe(dll: &[u8]) -> Vec<u8> {
        let zip = crate::archive::test_support::build_zip(&[("ReShade64.dll", dll)], true);
        let mut setup = Vec::new();
        setup.extend_from_slice(&fake_pe(0x014c));
        setup.extend_from_slice(&zip);
        setup
    }

    #[test]
    fn downloaded_payload_installs_records_url_source_and_uninstalls_cleanly() {
        let mut fx = Fixture::new("downloaded-roundtrip");
        let setup = fake_setup_exe(&fake_dll(0x8664));

        let outcome = fx
            .session
            .install_reshade_from_downloaded_bytes(setup, None)
            .unwrap();
        assert!(outcome.mutated());
        let status = fx.session.status().unwrap();
        assert!(status.installed());
        let record = status.record.as_ref().unwrap();
        assert_eq!(
            record.payload_source,
            format!("{}#ReShade64.dll", download::RESHADE_SETUP_URL)
        );

        // Same payload again is an idempotent no-op.
        let setup = fake_setup_exe(&fake_dll(0x8664));
        let second = fx
            .session
            .install_reshade_from_downloaded_bytes(setup, None)
            .unwrap();
        assert!(!second.mutated());
        assert_eq!(fx.session.history().len(), 1);

        let uninstall = fx.session.uninstall_reshade().unwrap();
        assert!(uninstall.mutated());
        assert!(!fx.game_file(PROXY_DLL_NAME).exists());
        assert!(!fx.session.status().unwrap().installed());
        fx.cleanup();
    }

    #[test]
    fn invalid_downloaded_payload_leaves_game_dir_and_state_untouched() {
        let mut fx = Fixture::new("downloaded-invalid");
        let error = fx
            .session
            .install_reshade_from_downloaded_bytes(b"not a setup executable".to_vec(), None)
            .unwrap_err();
        assert!(
            matches!(error, Error::Archive(_) | Error::Payload(_)),
            "got {error:?}"
        );
        assert!(!fx.game_file(PROXY_DLL_NAME).exists());
        assert!(!fx.game_file(RESHADE_INI_NAME).exists());
        assert!(!fx.game_file(SHADER_ROOT_DIR).exists());
        assert_eq!(fx.session.history().len(), 0);
        assert!(!fx.session.state_path().exists());
        fx.cleanup();
    }
}
