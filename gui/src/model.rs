//! Pure presentation model for the GUI (no GTK types; unit-tested headless).
//!
//! Everything here is derived from `core` types plus the placeholder preset
//! list requested for the mod-manager-style view. No filesystem, network or
//! state logic lives here (D9/D10): `core::Session` remains the only source of
//! domain truth.

use std::fmt::Write as _;
use std::path::Path;

use ams2_tools_core::Ams2Install;
use ams2_tools_core::reshade::{
    InstallOutcome, RESHADE_LICENSE, RESHADE_SETUP_SHA256, RESHADE_SETUP_URL, RESHADE_VERSION,
    ReShadeStatus, UninstallOutcome,
};

/// libadwaita status class applied when ReShade is absent (theme-aware red).
pub const STATUS_NOT_INSTALLED_CLASS: &str = "error";
/// libadwaita status class applied when ReShade is present (theme-aware green).
pub const STATUS_INSTALLED_CLASS: &str = "success";

/// Placeholder ReShade preset shown in the mod-manager-style list.
///
/// Preset add/remove/edit is not part of `core` yet, so these entries are
/// presentation-only examples; they never touch the game directory or state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ExamplePreset {
    pub name: &'static str,
    pub description: &'static str,
}

/// The three example presets shown until preset management lands in `core`.
pub const EXAMPLE_PRESETS: [ExamplePreset; 3] = [
    ExamplePreset {
        name: "Cinematic.ini",
        description: "Example preset placeholder — filmic contrast and grading.",
    },
    ExamplePreset {
        name: "Natural.ini",
        description: "Example preset placeholder — balanced colors and clarity.",
    },
    ExamplePreset {
        name: "Vibrant.ini",
        description: "Example preset placeholder — richer saturation and bloom.",
    },
];

/// Selection state for the placeholder preset radio list.
///
/// ReShade can only use one preset at a time, so exactly one entry is active
/// and selecting another deactivates the previous one.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PresetList {
    active: usize,
}

impl PresetList {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Activate `index`, deactivating every other preset.
    ///
    /// Returns `true` when the active preset changed; out-of-range indexes are
    /// ignored without changing the selection.
    pub fn select(&mut self, index: usize) -> bool {
        if index >= EXAMPLE_PRESETS.len() || index == self.active {
            return false;
        }
        self.active = index;
        true
    }

    #[must_use]
    pub fn active_index(&self) -> usize {
        self.active
    }

    #[must_use]
    pub fn is_active(&self, index: usize) -> bool {
        index == self.active
    }
}

/// Header state next to the ReShade section title.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReShadeHeader {
    /// Red warning when absent, green "Installed version …" when present.
    pub status_text: String,
    /// CSS class selected by `core`'s status.
    pub status_class: &'static str,
    /// The header Install button disappears once ReShade is installed.
    pub install_button_visible: bool,
}

/// Compute the ReShade section header from read-only `core` status.
#[must_use]
pub fn reshade_header(status: &ReShadeStatus) -> ReShadeHeader {
    if status.installed() {
        ReShadeHeader {
            status_text: format!("Installed version {RESHADE_VERSION}"),
            status_class: STATUS_INSTALLED_CLASS,
            install_button_visible: false,
        }
    } else {
        ReShadeHeader {
            status_text: "ReShade is not installed".to_string(),
            status_class: STATUS_NOT_INSTALLED_CLASS,
            install_button_visible: true,
        }
    }
}

/// P5 user-visible notice shown before the pinned auto-download starts.
#[must_use]
pub fn download_notice() -> String {
    format!(
        "Download ReShade {RESHADE_VERSION} from:\n  {RESHADE_SETUP_URL}\n\n\
         License: {RESHADE_LICENSE}\n\
         Expected setup SHA-256: {RESHADE_SETUP_SHA256}\n\n\
         The download is verified against this checksum before anything is \
         parsed or installed. If the download or verification fails, the game \
         directory and state remain untouched."
    )
}

/// Busy text while the pinned download is running.
#[must_use]
pub fn installing_status_text() -> String {
    format!("Installing ReShade {RESHADE_VERSION}…")
}

/// Busy text while uninstalling.
#[must_use]
pub fn uninstalling_status_text() -> String {
    "Uninstalling ReShade…".to_string()
}

/// Format the structured `InstallOutcome` for the GUI result dialog.
#[must_use]
pub fn install_summary(outcome: &InstallOutcome) -> String {
    let mut out = String::new();
    if outcome.mutated() {
        let _ = writeln!(out, "ReShade was installed or updated.");
    } else {
        let _ = writeln!(out, "No changes were needed (already up to date).");
    }
    if outcome.files.is_empty() {
        let _ = writeln!(out, "Files: none");
    } else {
        let _ = writeln!(out, "Files:");
        for change in &outcome.files {
            let _ = writeln!(out, "  - {} ({})", change.path, change.kind.as_str());
        }
    }
    if outcome.directories_created.is_empty() {
        let _ = writeln!(out, "Directories created: none");
    } else {
        let _ = writeln!(
            out,
            "Directories created: {}",
            outcome.directories_created.join(", ")
        );
    }
    out.trim_end().to_string()
}

/// Format the structured `UninstallOutcome` for the GUI result dialog.
#[must_use]
pub fn uninstall_summary(outcome: &UninstallOutcome) -> String {
    let mut out = String::new();
    if !outcome.was_installed {
        let _ = writeln!(out, "No ReShade installation was recorded for this game.");
    } else if outcome.mutated() {
        let _ = writeln!(out, "ReShade was uninstalled.");
    } else {
        let _ = writeln!(
            out,
            "No managed files or directories could be changed (nothing was removed)."
        );
    }
    if outcome.files.is_empty() {
        let _ = writeln!(out, "Files: none");
    } else {
        let _ = writeln!(out, "Files:");
        for change in &outcome.files {
            let _ = writeln!(out, "  - {} ({})", change.path, change.kind.as_str());
        }
    }
    if outcome.directories_removed.is_empty() {
        let _ = writeln!(out, "Directories removed: none");
    } else {
        let _ = writeln!(
            out,
            "Directories removed: {}",
            outcome.directories_removed.join(", ")
        );
    }
    if outcome.directories_kept.is_empty() {
        let _ = writeln!(out, "Directories kept: none");
    } else {
        let _ = writeln!(
            out,
            "Directories kept: {}",
            outcome.directories_kept.join(", ")
        );
    }
    out.trim_end().to_string()
}

/// Rows for the "Automobilista 2" detail group (mirrors CLI `locate`).
#[must_use]
pub fn game_info_rows(game: &Ams2Install, state_path: &Path) -> Vec<(String, String)> {
    vec![
        (
            "Game root".to_string(),
            game.game_root.display().to_string(),
        ),
        (
            "Executable".to_string(),
            game.executable.display().to_string(),
        ),
        ("Architecture".to_string(), game.arch.label().to_string()),
        (
            "Steam root".to_string(),
            game.steam_root.display().to_string(),
        ),
        (
            "Steam library".to_string(),
            game.library_root.display().to_string(),
        ),
        (
            "Proton prefix".to_string(),
            game.prefix.as_ref().map_or_else(
                || "none found".to_string(),
                |prefix| prefix.display().to_string(),
            ),
        ),
        ("State file".to_string(), state_path.display().to_string()),
    ]
}

/// Rows for the "ReShade status" group (mirrors CLI `reshade status`).
#[must_use]
pub fn reshade_status_rows(status: &ReShadeStatus) -> Vec<(String, String)> {
    let mut rows = vec![(
        "Installed".to_string(),
        if status.installed() {
            "yes".to_string()
        } else {
            "no".to_string()
        },
    )];

    if let Some(record) = &status.record {
        rows.push(("Payload source".to_string(), record.payload_source.clone()));
        rows.push(("Payload SHA-256".to_string(), record.payload_sha256.clone()));
        rows.push(("Proxy DLL".to_string(), record.proxy_dll.clone()));
    }

    for file in &status.managed_files {
        rows.push((
            format!("Managed file: {}", file.path),
            format!(
                "{} · {} · recorded SHA-256 {}",
                file.role.as_str(),
                file.health.as_str(),
                file.recorded_sha256
            ),
        ));
    }

    for directory in &status.shader_directories {
        rows.push((
            format!("Shader directory: {}", directory.path),
            format!(
                "{} · {}",
                if directory.managed {
                    "managed"
                } else {
                    "unmanaged"
                },
                directory.health.as_str()
            ),
        ));
    }

    if status.unmanaged_paths.is_empty() {
        rows.push(("Unmanaged target paths".to_string(), "none".to_string()));
    } else {
        for path in &status.unmanaged_paths {
            rows.push((
                format!("Unmanaged path: {}", path.path),
                path.kind.as_str().to_string(),
            ));
        }
    }

    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use ams2_tools_core::ManagedRole;
    use ams2_tools_core::pe::Arch;
    use ams2_tools_core::reshade::{
        ChangeKind, FileChange, ManagedFileHealth, ManagedFileStatus, ShaderDirectoryHealth,
        ShaderDirectoryStatus, UnmanagedPath, UnmanagedPathKind,
    };
    use ams2_tools_core::state::ReshadeInstallation;
    use std::path::PathBuf;

    fn fake_status(installed: bool) -> ReShadeStatus {
        if installed {
            ReShadeStatus {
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
            }
        } else {
            ReShadeStatus {
                record: None,
                managed_files: vec![],
                shader_directories: vec![],
                unmanaged_paths: vec![],
            }
        }
    }

    #[test]
    fn header_shows_install_and_red_notice_when_absent() {
        let header = reshade_header(&fake_status(false));
        assert_eq!(header.status_text, "ReShade is not installed");
        assert_eq!(header.status_class, STATUS_NOT_INSTALLED_CLASS);
        assert!(header.install_button_visible);
    }

    #[test]
    fn header_hides_install_and_shows_green_version_when_installed() {
        let header = reshade_header(&fake_status(true));
        assert_eq!(header.status_text, "Installed version 6.9.1");
        assert_eq!(header.status_class, STATUS_INSTALLED_CLASS);
        assert!(!header.install_button_visible);
    }

    #[test]
    fn download_notice_lists_version_url_license_and_checksum() {
        let notice = download_notice();
        assert!(notice.contains(RESHADE_VERSION));
        assert!(notice.contains(RESHADE_SETUP_URL));
        assert!(notice.contains(RESHADE_LICENSE));
        assert!(notice.contains(RESHADE_SETUP_SHA256));
    }

    #[test]
    fn example_presets_are_three_distinct_placeholders_with_one_active() {
        assert_eq!(EXAMPLE_PRESETS.len(), 3);
        assert_ne!(EXAMPLE_PRESETS[0].name, EXAMPLE_PRESETS[1].name);
        assert_ne!(EXAMPLE_PRESETS[1].name, EXAMPLE_PRESETS[2].name);
        assert_ne!(EXAMPLE_PRESETS[0].name, EXAMPLE_PRESETS[2].name);

        let mut presets = PresetList::new();
        assert_eq!(presets.active_index(), 0);
        assert!(presets.is_active(0));
        assert!(!presets.is_active(1));
        assert!(!presets.is_active(2));

        assert!(presets.select(2));
        assert!(!presets.is_active(0));
        assert!(!presets.is_active(1));
        assert!(presets.is_active(2));
        assert_eq!(
            EXAMPLE_PRESETS[presets.active_index()].name,
            EXAMPLE_PRESETS[2].name
        );

        // Selecting the already-active preset is a no-op; out-of-range is ignored.
        assert!(!presets.select(2));
        assert!(!presets.select(99));
        assert_eq!(presets.active_index(), 2);

        assert!(presets.select(1));
        assert!(!presets.is_active(0));
        assert!(presets.is_active(1));
        assert!(!presets.is_active(2));
    }

    #[test]
    fn summaries_include_structured_outcomes() {
        let install = InstallOutcome {
            files: vec![
                FileChange {
                    path: "dxgi.dll".into(),
                    kind: ChangeKind::Created,
                },
                FileChange {
                    path: "ReShade.ini".into(),
                    kind: ChangeKind::SkippedExisting,
                },
            ],
            directories_created: vec!["reshade-shaders/Shaders".into()],
        };
        let text = install_summary(&install);
        assert!(text.contains("dxgi.dll (created)"));
        assert!(text.contains("ReShade.ini (skipped_existing)"));
        assert!(text.contains("reshade-shaders/Shaders"));

        let uninstall = UninstallOutcome {
            was_installed: true,
            files: vec![FileChange {
                path: "ReShade.ini".into(),
                kind: ChangeKind::KeptModified,
            }],
            directories_removed: vec!["reshade-shaders/Textures".into()],
            directories_kept: vec!["reshade-shaders/Shaders".into()],
        };
        let text = uninstall_summary(&uninstall);
        assert!(text.contains("ReShade.ini (kept_modified)"));
        assert!(text.contains("Directories removed: reshade-shaders/Textures"));
        assert!(text.contains("Directories kept: reshade-shaders/Shaders"));

        let noop = UninstallOutcome {
            was_installed: false,
            files: vec![],
            directories_removed: vec![],
            directories_kept: vec![],
        };
        assert!(uninstall_summary(&noop).contains("No ReShade installation"));
    }

    #[test]
    fn info_rows_cover_locate_and_status_data() {
        let game = Ams2Install {
            steam_root: PathBuf::from("/steam"),
            library_root: PathBuf::from("/steam/library"),
            game_root: PathBuf::from("/games/AMS2"),
            executable: PathBuf::from("/games/AMS2/AMS2AVX.exe"),
            arch: Arch::X86_64,
            prefix: Some(PathBuf::from("/prefix")),
        };
        let rows = game_info_rows(&game, Path::new("/state/state.json"));
        assert!(
            rows.iter()
                .any(|(k, v)| k == "Game root" && v == "/games/AMS2")
        );
        assert!(
            rows.iter()
                .any(|(k, v)| k == "Architecture" && v == "x86-64")
        );
        assert!(
            rows.iter()
                .any(|(k, v)| k == "Proton prefix" && v == "/prefix")
        );
        assert!(
            rows.iter()
                .any(|(k, v)| k == "State file" && v == "/state/state.json")
        );

        let rows = reshade_status_rows(&fake_status(true));
        assert!(rows.iter().any(|(k, v)| k == "Installed" && v == "yes"));
        assert!(
            rows.iter()
                .any(|(k, v)| k == "Managed file: dxgi.dll" && v.contains("intact"))
        );
        assert!(
            rows.iter()
                .any(|(k, v)| k == "Unmanaged path: ReShade.ini" && v == "regular_file")
        );

        let rows = reshade_status_rows(&fake_status(false));
        assert!(rows.iter().any(|(k, v)| k == "Installed" && v == "no"));
        assert!(
            rows.iter()
                .any(|(k, v)| k == "Unmanaged target paths" && v == "none")
        );
    }
}
