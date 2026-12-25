//! Pure presentation model for the GUI (no GTK types; unit-tested headless).
//!
//! Everything here is derived from `core` types plus the placeholder preset
//! list requested for the mod-manager-style view. No filesystem, network or
//! state logic lives here (D9/D10): `core::Session` remains the only source of
//! domain truth.

use std::fmt::Write as _;
use std::path::Path;

use ams2_tools_core::Ams2Install;
use ams2_tools_core::InstallProgress;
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

/// Name of the pinned ReShade download/install activity row.
#[must_use]
pub fn download_task_name() -> String {
    format!("ReShade {RESHADE_VERSION}")
}

/// Name of the local-file ReShade install activity row.
#[must_use]
pub fn local_install_task_name() -> &'static str {
    "ReShade (local payload)"
}

/// Name of the ReShade uninstall activity row.
#[must_use]
pub fn uninstall_task_name() -> String {
    format!("ReShade {RESHADE_VERSION}")
}

/// Visual state of the shared activity indicator (header button and sidebar rows).
///
/// The header button uses `Progress`, `Loading` and `Idle`; sidebar rows also
/// use `Done`/`Failed` once an operation finishes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum IndicatorState {
    /// Measurable download progress in the `0.0..=1.0` range (blue pie fill).
    Progress(f64),
    /// Work without measurable progress (installing, uninstalling, unknown size).
    Loading,
    /// Everything is idle/finished: down arrow signalling the downloads section.
    Idle,
    /// A sidebar row's operation finished successfully.
    Done,
    /// A sidebar row's operation failed.
    Failed,
}

/// Lifecycle state of one entry in the downloads/installs activity sidebar.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActivityStatus {
    Downloading { downloaded: u64, total: Option<u64> },
    Installing,
    Uninstalling,
    Completed { message: String },
    Failed { message: String },
}

/// One operation tracked in the activity sidebar and header button overview.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityTask {
    pub id: u64,
    pub name: String,
    pub status: ActivityStatus,
}

impl ActivityTask {
    /// Whether this task is still downloading or installing/uninstalling.
    #[must_use]
    pub fn is_active(&self) -> bool {
        matches!(
            self.status,
            ActivityStatus::Downloading { .. }
                | ActivityStatus::Installing
                | ActivityStatus::Uninstalling
        )
    }

    /// Fraction of a known-size download completed.
    #[must_use]
    pub fn progress_fraction(&self) -> Option<f64> {
        match self.status {
            ActivityStatus::Downloading {
                downloaded,
                total: Some(total),
            } if total > 0 => Some((downloaded as f64 / total as f64).clamp(0.0, 1.0)),
            _ => None,
        }
    }

    /// Whether the progress bar should pulse (active task without a fraction).
    #[must_use]
    pub fn is_indeterminate(&self) -> bool {
        self.is_active() && self.progress_fraction().is_none()
    }

    /// Indicator state shown at the right of this task's sidebar card.
    #[must_use]
    pub fn indicator(&self) -> IndicatorState {
        match self.status {
            ActivityStatus::Downloading {
                downloaded,
                total: Some(total),
            } if total > 0 => {
                IndicatorState::Progress((downloaded as f64 / total as f64).clamp(0.0, 1.0))
            }
            ActivityStatus::Downloading { .. }
            | ActivityStatus::Installing
            | ActivityStatus::Uninstalling => IndicatorState::Loading,
            ActivityStatus::Completed { .. } => IndicatorState::Done,
            ActivityStatus::Failed { .. } => IndicatorState::Failed,
        }
    }

    /// Human-readable subtitle for the task card.
    #[must_use]
    pub fn status_text(&self) -> String {
        match &self.status {
            ActivityStatus::Downloading {
                downloaded,
                total: Some(total),
            } if *total > 0 => {
                let percent =
                    ((*downloaded as f64 / *total as f64).clamp(0.0, 1.0) * 100.0).round() as u32;
                format!(
                    "Downloading… {} / {} ({percent}%)",
                    format_bytes(*downloaded),
                    format_bytes(*total)
                )
            }
            ActivityStatus::Downloading { downloaded, .. } => {
                format!("Downloading… {}", format_bytes(*downloaded))
            }
            ActivityStatus::Installing => "Installing…".to_string(),
            ActivityStatus::Uninstalling => "Uninstalling…".to_string(),
            ActivityStatus::Completed { message } => message.clone(),
            ActivityStatus::Failed { message } => format!("Failed: {message}"),
        }
    }
}

/// Format a byte count using binary units for download progress text.
#[must_use]
pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;
    let value = bytes as f64;
    if value >= GIB {
        format!("{:.1} GiB", value / GIB)
    } else if value >= MIB {
        format!("{:.1} MiB", value / MIB)
    } else if value >= KIB {
        format!("{:.1} KiB", value / KIB)
    } else {
        format!("{bytes} B")
    }
}

/// In-memory list of current and recent downloads/installs.
///
/// UI state only: operations still execute through `core::Session`; this model
/// just aggregates progress for the header button and renders sidebar cards.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ActivityList {
    next_id: u64,
    tasks: Vec<ActivityTask>,
}

impl ActivityList {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn tasks(&self) -> &[ActivityTask] {
        &self.tasks
    }

    #[must_use]
    pub fn task(&self, id: u64) -> Option<&ActivityTask> {
        self.tasks.iter().find(|task| task.id == id)
    }

    /// Add a new task and return its stable id.
    pub fn start(&mut self, name: impl Into<String>, status: ActivityStatus) -> u64 {
        self.next_id += 1;
        let id = self.next_id;
        self.tasks.push(ActivityTask {
            id,
            name: name.into(),
            status,
        });
        id
    }

    /// Mark task `id` as finished successfully.
    pub fn complete(&mut self, id: u64, message: impl Into<String>) -> bool {
        let Some(task) = self.tasks.iter_mut().find(|task| task.id == id) else {
            return false;
        };
        task.status = ActivityStatus::Completed {
            message: message.into(),
        };
        true
    }

    /// Mark task `id` as failed.
    pub fn fail(&mut self, id: u64, message: impl Into<String>) -> bool {
        let Some(task) = self.tasks.iter_mut().find(|task| task.id == id) else {
            return false;
        };
        task.status = ActivityStatus::Failed {
            message: message.into(),
        };
        true
    }

    /// Apply a progress event reported by `core::Session`.
    ///
    /// Late events for already finished/failed tasks are ignored, so a
    /// completion recorded on the main loop cannot be overwritten by queued
    /// worker progress.
    pub fn apply_progress(&mut self, id: u64, progress: InstallProgress) -> bool {
        let Some(task) = self.tasks.iter_mut().find(|task| task.id == id) else {
            return false;
        };
        if !task.is_active() {
            return false;
        }
        match progress {
            InstallProgress::Downloading(progress) => {
                task.status = ActivityStatus::Downloading {
                    downloaded: progress.downloaded,
                    total: progress.total,
                };
            }
            InstallProgress::Installing => task.status = ActivityStatus::Installing,
        }
        true
    }

    /// Overall indicator for the header download button / sidebar overview.
    ///
    /// - idle when nothing is active (down arrow);
    /// - blue pie with aggregate progress while any download has a known size;
    /// - loading spinner while only installs/actions (or unsized downloads) run.
    #[must_use]
    pub fn overall_indicator(&self) -> IndicatorState {
        let active: Vec<&ActivityTask> =
            self.tasks.iter().filter(|task| task.is_active()).collect();
        if active.is_empty() {
            return IndicatorState::Idle;
        }

        let mut downloaded = 0u64;
        let mut total = 0u64;
        let mut saw_sized_download = false;
        for task in active {
            if let ActivityStatus::Downloading {
                downloaded: task_downloaded,
                total: Some(task_total),
            } = task.status
                && task_total > 0
            {
                saw_sized_download = true;
                downloaded = downloaded.saturating_add(task_downloaded);
                total = total.saturating_add(task_total);
            }
        }

        if saw_sized_download && total > 0 {
            IndicatorState::Progress((downloaded as f64 / total as f64).clamp(0.0, 1.0))
        } else {
            IndicatorState::Loading
        }
    }
}

/// Short summary shown in the sidebar overview card above the activity rows.
#[must_use]
pub fn activity_overview_text(activity: &ActivityList) -> String {
    let total = activity.tasks().len();
    let active = activity
        .tasks()
        .iter()
        .filter(|task| task.is_active())
        .count();
    if total == 0 {
        "No downloads or installs yet".to_string()
    } else if active == 0 {
        "All downloads and installs finished".to_string()
    } else if active == 1 {
        "1 download or install in progress".to_string()
    } else {
        format!("{active} downloads or installs in progress")
    }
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
    fn activity_list_reports_overall_progress_loading_and_idle_states() {
        use ams2_tools_core::reshade::DownloadProgress;

        let mut activity = ActivityList::new();
        assert_eq!(activity.overall_indicator(), IndicatorState::Idle);
        assert_eq!(
            activity_overview_text(&activity),
            "No downloads or installs yet"
        );

        let download_id = activity.start(
            download_task_name(),
            ActivityStatus::Downloading {
                downloaded: 0,
                total: None,
            },
        );
        assert_eq!(activity.overall_indicator(), IndicatorState::Loading);
        assert_eq!(
            activity_overview_text(&activity),
            "1 download or install in progress"
        );
        assert_eq!(
            activity.task(download_id).unwrap().indicator(),
            IndicatorState::Loading
        );

        assert!(activity.apply_progress(
            download_id,
            InstallProgress::Downloading(DownloadProgress {
                downloaded: 25,
                total: Some(100),
            }),
        ));
        assert_eq!(activity.overall_indicator(), IndicatorState::Progress(0.25));
        let task = activity.task(download_id).unwrap();
        assert_eq!(task.indicator(), IndicatorState::Progress(0.25));
        assert_eq!(task.progress_fraction(), Some(0.25));
        assert!(!task.is_indeterminate());
        assert!(task.status_text().contains("25 B / 100 B (25%)"));

        // Aggregate across multiple downloads by total bytes.
        let second_id = activity.start(
            "Second download",
            ActivityStatus::Downloading {
                downloaded: 100,
                total: Some(300),
            },
        );
        let expected = (25.0 + 100.0) / (100.0 + 300.0);
        assert_eq!(
            activity.overall_indicator(),
            IndicatorState::Progress(expected)
        );
        assert_eq!(
            activity_overview_text(&activity),
            "2 downloads or installs in progress"
        );

        // Switching a task to installing shows a spinner for that row.
        assert!(activity.apply_progress(download_id, InstallProgress::Installing));
        assert_eq!(
            activity.task(download_id).unwrap().indicator(),
            IndicatorState::Loading
        );
        assert_eq!(
            activity.task(download_id).unwrap().status_text(),
            "Installing…"
        );
        assert!(activity.task(download_id).unwrap().is_indeterminate());
        // Remaining active download still drives the overall pie.
        assert_eq!(
            activity.overall_indicator(),
            IndicatorState::Progress(100.0 / 300.0)
        );

        // Only installs/actions left -> overall loading spinner.
        assert!(activity.complete(second_id, "Installed"));
        assert_eq!(activity.overall_indicator(), IndicatorState::Loading);

        assert!(activity.complete(download_id, "Installed"));
        assert_eq!(activity.overall_indicator(), IndicatorState::Idle);
        assert_eq!(
            activity_overview_text(&activity),
            "All downloads and installs finished"
        );
        assert_eq!(
            activity.task(download_id).unwrap().indicator(),
            IndicatorState::Done
        );
        // Late progress from the worker must not overwrite completion.
        assert!(!activity.apply_progress(
            download_id,
            InstallProgress::Downloading(DownloadProgress {
                downloaded: 1,
                total: Some(100),
            }),
        ));
        assert_eq!(
            activity.task(download_id).unwrap().indicator(),
            IndicatorState::Done
        );

        let uninstall_id = activity.start(uninstall_task_name(), ActivityStatus::Uninstalling);
        assert_eq!(activity.overall_indicator(), IndicatorState::Loading);
        assert!(activity.fail(uninstall_id, "disk full"));
        assert_eq!(activity.overall_indicator(), IndicatorState::Idle);
        let failed = activity.task(uninstall_id).unwrap();
        assert_eq!(failed.indicator(), IndicatorState::Failed);
        assert_eq!(failed.status_text(), "Failed: disk full");
    }

    #[test]
    fn activity_task_names_and_byte_formatting_are_stable() {
        assert_eq!(download_task_name(), "ReShade 6.9.1");
        assert_eq!(local_install_task_name(), "ReShade (local payload)");
        assert_eq!(uninstall_task_name(), "ReShade 6.9.1");
        assert_eq!(format_bytes(0), "0 B");
        assert_eq!(format_bytes(1023), "1023 B");
        assert_eq!(format_bytes(1024), "1.0 KiB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MiB");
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
