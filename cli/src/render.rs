//! Presentation-only formatting of core results.
//!
//! No domain decisions live here: every string comes from values `core`
//! already calculated and validated (D9).

use std::fmt::Write as _;
use std::path::Path;

use ams2_tools_core::Ams2Install;
use ams2_tools_core::reshade::{
    InstallOutcome, RESHADE_LICENSE, RESHADE_SETUP_SHA256, RESHADE_SETUP_URL, RESHADE_VERSION,
    ReShadeStatus, UninstallOutcome,
};

fn push_list(out: &mut String, heading: &str, items: Vec<String>) {
    if items.is_empty() {
        let _ = writeln!(out, "{heading}: none");
        return;
    }
    let _ = writeln!(out, "{heading}:");
    for item in items {
        let _ = writeln!(out, "  {item}");
    }
}

/// Format the `locate` command output.
#[must_use]
pub fn locate(game: &Ams2Install, state_path: &Path) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "game_root: {}", game.game_root.display());
    let _ = writeln!(out, "executable: {}", game.executable.display());
    let _ = writeln!(out, "architecture: {}", game.arch.label());
    let _ = writeln!(out, "steam_root: {}", game.steam_root.display());
    let _ = writeln!(out, "library_root: {}", game.library_root.display());
    match &game.prefix {
        Some(prefix) => {
            let _ = writeln!(out, "prefix: {}", prefix.display());
        }
        None => {
            let _ = writeln!(out, "prefix: none");
        }
    }
    let _ = writeln!(out, "state_path: {}", state_path.display());
    out
}

/// Format the `reshade status` command output.
#[must_use]
pub fn status(game_root: &Path, state_path: &Path, status: &ReShadeStatus) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "game_root: {}", game_root.display());
    let _ = writeln!(out, "state_path: {}", state_path.display());
    let _ = writeln!(
        out,
        "installed: {}",
        if status.installed() { "yes" } else { "no" }
    );
    if let Some(record) = &status.record {
        let _ = writeln!(out, "payload_sha256: {}", record.payload_sha256);
        let _ = writeln!(out, "payload_source: {}", record.payload_source);
    }

    push_list(
        &mut out,
        "managed_files",
        status
            .managed_files
            .iter()
            .map(|file| {
                format!(
                    "{} {} {} recorded_sha256={}",
                    file.path,
                    file.role.as_str(),
                    file.health.as_str(),
                    file.recorded_sha256
                )
            })
            .collect(),
    );
    push_list(
        &mut out,
        "shader_directories",
        status
            .shader_directories
            .iter()
            .map(|directory| {
                format!(
                    "{} {} {}",
                    directory.path,
                    if directory.managed {
                        "managed"
                    } else {
                        "unmanaged"
                    },
                    directory.health.as_str()
                )
            })
            .collect(),
    );
    push_list(
        &mut out,
        "unmanaged_paths",
        status
            .unmanaged_paths
            .iter()
            .map(|path| format!("{} {}", path.path, path.kind.as_str()))
            .collect(),
    );
    out
}

/// Notice printed to stderr before an auto-download starts (P5: user-visible).
#[must_use]
pub fn download_notice() -> String {
    format!(
        "Downloading ReShade {RESHADE_VERSION} from {RESHADE_SETUP_URL}\n  license: {RESHADE_LICENSE}\n  verification: SHA-256 {RESHADE_SETUP_SHA256}\n"
    )
}

/// Format the `reshade install` command output.
#[must_use]
pub fn install(game_root: &Path, outcome: &InstallOutcome) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "game_root: {}", game_root.display());
    let _ = writeln!(
        out,
        "result: {}",
        if outcome.mutated() {
            "changed"
        } else {
            "no changes"
        }
    );
    push_list(
        &mut out,
        "files",
        outcome
            .files
            .iter()
            .map(|change| format!("{} {}", change.kind.as_str(), change.path))
            .collect(),
    );
    push_list(
        &mut out,
        "directories_created",
        outcome.directories_created.clone(),
    );
    out
}

/// Format the `reshade uninstall` command output.
#[must_use]
pub fn uninstall(game_root: &Path, outcome: &UninstallOutcome) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "game_root: {}", game_root.display());
    let _ = writeln!(
        out,
        "was_installed: {}",
        if outcome.was_installed { "yes" } else { "no" }
    );
    let result = if !outcome.was_installed {
        "not installed"
    } else if outcome.mutated() {
        "changed"
    } else {
        "no changes"
    };
    let _ = writeln!(out, "result: {result}");
    push_list(
        &mut out,
        "files",
        outcome
            .files
            .iter()
            .map(|change| format!("{} {}", change.kind.as_str(), change.path))
            .collect(),
    );
    push_list(
        &mut out,
        "directories_removed",
        outcome.directories_removed.clone(),
    );
    push_list(
        &mut out,
        "directories_kept",
        outcome.directories_kept.clone(),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use ams2_tools_core::ManagedRole;
    use ams2_tools_core::pe::Arch;
    use ams2_tools_core::reshade::{
        ChangeKind, FileChange, ManagedFileHealth, ManagedFileStatus, ReShadeStatus,
        ShaderDirectoryHealth, ShaderDirectoryStatus, UnmanagedPath, UnmanagedPathKind,
    };
    use ams2_tools_core::state::ReshadeInstallation;
    use std::path::PathBuf;

    fn fake_game() -> Ams2Install {
        Ams2Install {
            steam_root: PathBuf::from("/steam"),
            library_root: PathBuf::from("/steam"),
            game_root: PathBuf::from("/steam/steamapps/common/Automobilista 2"),
            executable: PathBuf::from("/steam/steamapps/common/Automobilista 2/AMS2AVX.exe"),
            arch: Arch::X86_64,
            prefix: None,
        }
    }

    #[test]
    fn formats_locate_output() {
        let text = locate(
            &fake_game(),
            Path::new("/home/u/.local/state/ams2-tools/state.json"),
        );
        assert!(text.contains("game_root: /steam/steamapps/common/Automobilista 2\n"));
        assert!(text.contains("architecture: x86-64\n"));
        assert!(text.contains("prefix: none\n"));
        assert!(text.contains("state_path: /home/u/.local/state/ams2-tools/state.json\n"));
    }

    #[test]
    fn formats_status_with_record_and_unmanaged_paths() {
        let snapshot = ReShadeStatus {
            record: Some(ReshadeInstallation {
                proxy_dll: "dxgi.dll".into(),
                payload_sha256: "abc".into(),
                payload_source: "ReShade_Setup_6.9.1.exe#ReShade64.dll".into(),
                files: vec![],
                directories: vec![],
            }),
            managed_files: vec![ManagedFileStatus {
                path: "dxgi.dll".into(),
                role: ManagedRole::ProxyDll,
                recorded_sha256: "abc".into(),
                health: ManagedFileHealth::Intact,
            }],
            shader_directories: vec![ShaderDirectoryStatus {
                path: "reshade-shaders".into(),
                managed: true,
                health: ShaderDirectoryHealth::Present,
            }],
            unmanaged_paths: vec![UnmanagedPath {
                path: "ReShade.ini".into(),
                kind: UnmanagedPathKind::RegularFile,
            }],
        };
        let text = status(
            Path::new("/games/AMS2"),
            Path::new("/state/state.json"),
            &snapshot,
        );
        assert!(text.contains("installed: yes\n"));
        assert!(text.contains("payload_sha256: abc\n"));
        assert!(text.contains("payload_source: ReShade_Setup_6.9.1.exe#ReShade64.dll\n"));
        assert!(text.contains("  dxgi.dll proxy_dll intact recorded_sha256=abc\n"));
        assert!(text.contains("  reshade-shaders managed present\n"));
        assert!(text.contains("  ReShade.ini regular_file\n"));
    }

    #[test]
    fn formats_status_without_installation() {
        let snapshot = ReShadeStatus {
            record: None,
            managed_files: vec![],
            shader_directories: vec![],
            unmanaged_paths: vec![],
        };
        let text = status(
            Path::new("/games/AMS2"),
            Path::new("/state/state.json"),
            &snapshot,
        );
        assert!(text.contains("installed: no\n"));
        assert!(text.contains("managed_files: none\n"));
        assert!(text.contains("shader_directories: none\n"));
        assert!(text.contains("unmanaged_paths: none\n"));
    }

    #[test]
    fn formats_download_notice_with_source_license_and_checksum() {
        let text = download_notice();
        assert!(text.contains("Downloading ReShade 6.9.1 from https://reshade.me/"));
        assert!(text.contains("BSD-3-Clause-style"));
        assert!(text.contains(RESHADE_SETUP_SHA256));
    }

    #[test]
    fn formats_install_and_uninstall_outcomes() {
        let outcome = InstallOutcome {
            files: vec![FileChange {
                path: "dxgi.dll".into(),
                kind: ChangeKind::Created,
            }],
            directories_created: vec!["reshade-shaders/Shaders".into()],
        };
        let text = install(Path::new("/games/AMS2"), &outcome);
        assert!(text.contains("result: changed\n"));
        assert!(text.contains("  created dxgi.dll\n"));
        assert!(text.contains("  reshade-shaders/Shaders\n"));

        let noop = InstallOutcome {
            files: vec![],
            directories_created: vec![],
        };
        let text = install(Path::new("/games/AMS2"), &noop);
        assert!(text.contains("result: no changes\n"));
        assert!(text.contains("files: none\n"));
        assert!(text.contains("directories_created: none\n"));

        let uninstall_outcome = UninstallOutcome {
            was_installed: true,
            files: vec![FileChange {
                path: "ReShade.ini".into(),
                kind: ChangeKind::KeptModified,
            }],
            directories_removed: vec![],
            directories_kept: vec!["reshade-shaders/Shaders".into()],
        };
        let text = uninstall(Path::new("/games/AMS2"), &uninstall_outcome);
        assert!(text.contains("was_installed: yes\n"));
        assert!(text.contains("  kept_modified ReShade.ini\n"));
        assert!(text.contains("directories_removed: none\n"));
        assert!(text.contains("  reshade-shaders/Shaders\n"));

        let second = UninstallOutcome {
            was_installed: false,
            files: vec![],
            directories_removed: vec![],
            directories_kept: vec![],
        };
        let text = uninstall(Path::new("/games/AMS2"), &second);
        assert!(text.contains("was_installed: no\n"));
        assert!(text.contains("result: not installed\n"));
    }
}
