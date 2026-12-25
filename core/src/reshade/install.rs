//! ReShade install / uninstall into an AMS2 game directory.
//!
//! Safety model (invariants P1/P2/P4/P6):
//! - Everything is planned and conflict-checked **before** the first write.
//! - Existing files are never overwritten unless they are recorded in state and
//!   their hash still matches the recorded hash (i.e. they are unmodified files
//!   we installed ourselves).
//! - `ReShade.ini` is only created when absent; an existing (or user-modified)
//!   INI is left untouched and is not claimed by state.
//! - Uninstall removes only files recorded in state whose current hash still
//!   matches; user-modified files are kept and reported. Directories are only
//!   removed when empty and only if we recorded creating them.
//! - If applying or saving state fails, files written in this run are rolled
//!   back (deleted or restored from the in-memory original).
//! - Re-running install with the same payload is a no-op; re-running uninstall
//!   without a state record is a no-op.

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::game::Ams2Install;
use crate::reshade::config::{
    DEFAULT_INI, RESHADE_INI_NAME, SHADER_DIR, SHADER_ROOT_DIR, TEXTURE_DIR,
};
use crate::reshade::payload::DllPayload;
use crate::sha256::{sha256_file, sha256_hex};
use crate::state::{
    self, HistoryChange, HistoryEntry, ManagedFile, ManagedRole, ReshadeInstallation, StateStore,
};

/// Proxy DLL name used for Direct3D 11 games under Proton (see `03-domain-notes.md`).
pub const PROXY_DLL_NAME: &str = "dxgi.dll";
/// Optional native HLSL compiler DLL (user-supplied; see docs D7).
pub const HLSL_COMPILER_NAME: &str = "d3dcompiler_47.dll";

/// Kind of file-level change reported by install/uninstall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChangeKind {
    /// File was created by this operation.
    Created,
    /// A previously managed (unmodified) file was replaced/updated.
    Replaced,
    /// Managed file was removed by uninstall.
    Removed,
    /// File exists but was modified by the user; left in place.
    KeptModified,
    /// `ReShade.ini` already existed (not ours, or modified); left untouched.
    SkippedExisting,
}

impl ChangeKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            ChangeKind::Created => "created",
            ChangeKind::Replaced => "replaced",
            ChangeKind::Removed => "removed",
            ChangeKind::KeptModified => "kept_modified",
            ChangeKind::SkippedExisting => "skipped_existing",
        }
    }
}

/// One file-level outcome entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileChange {
    /// Path relative to the game root (`/`-separated).
    pub path: String,
    pub kind: ChangeKind,
}

/// Result of [`install`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallOutcome {
    pub files: Vec<FileChange>,
    pub directories_created: Vec<String>,
}

impl InstallOutcome {
    /// Whether this run actually changed the game directory.
    #[must_use]
    pub fn mutated(&self) -> bool {
        !self.directories_created.is_empty()
            || self.files.iter().any(|change| {
                matches!(
                    change.kind,
                    ChangeKind::Created | ChangeKind::Replaced | ChangeKind::Removed
                )
            })
    }
}

/// Result of [`uninstall`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UninstallOutcome {
    /// Whether an installation record existed for the game root.
    pub was_installed: bool,
    pub files: Vec<FileChange>,
    pub directories_removed: Vec<String>,
    pub directories_kept: Vec<String>,
}

impl UninstallOutcome {
    /// Whether this run actually changed the game directory.
    #[must_use]
    pub fn mutated(&self) -> bool {
        !self.directories_removed.is_empty()
            || self
                .files
                .iter()
                .any(|change| change.kind == ChangeKind::Removed)
    }
}

enum WriteAction {
    Create,
    Replace { original: Vec<u8> },
}

struct PlannedWrite {
    rel: &'static str,
    bytes: Vec<u8>,
    sha256: String,
    action: WriteAction,
    before_sha256: Option<String>,
}

#[derive(Default)]
struct Plan {
    writes: Vec<PlannedWrite>,
    managed_files: Vec<ManagedFile>,
    outcome_files: Vec<FileChange>,
}

struct RemovalResult {
    outcome_files: Vec<FileChange>,
    history_files: Vec<HistoryChange>,
    directories_removed: Vec<String>,
    directories_kept: Vec<String>,
}

/// Install or update ReShade for `install` from validated payloads.
///
/// `hlsl_compiler` is an optional user-supplied `d3dcompiler_47.dll`. When it
/// is `None`, a previously managed, unmodified compiler DLL is left in place
/// and stays managed; nothing is removed.
pub fn install(
    install: &Ams2Install,
    payload: &DllPayload,
    hlsl_compiler: Option<&DllPayload>,
    state: &mut StateStore,
) -> Result<InstallOutcome> {
    if payload.arch != install.arch {
        return Err(Error::Payload(format!(
            "ReShade payload is {}, but the game executable is {}",
            payload.arch.label(),
            install.arch.label()
        )));
    }
    if let Some(compiler) = hlsl_compiler
        && compiler.arch != install.arch
    {
        return Err(Error::Payload(format!(
            "{HLSL_COMPILER_NAME} payload is {}, but the game executable is {}",
            compiler.arch.label(),
            install.arch.label()
        )));
    }

    let game_root = canonical_game_root(&install.game_root)?;
    let game_root_key = game_root_key(&game_root)?;

    let previous = state
        .installation(&game_root_key)
        .and_then(|entry| entry.reshade.clone());
    let previous_files: &[ManagedFile] = previous
        .as_ref()
        .map_or(&[], |record| record.files.as_slice());

    let mut plan = Plan::default();

    // 1) ReShade proxy DLL.
    plan_binary(
        &game_root,
        PROXY_DLL_NAME,
        ManagedRole::ProxyDll,
        payload,
        previous_files,
        &mut plan,
    )?;

    // 2) Optional HLSL compiler DLL.
    if let Some(compiler) = hlsl_compiler {
        plan_binary(
            &game_root,
            HLSL_COMPILER_NAME,
            ManagedRole::HlslCompiler,
            compiler,
            previous_files,
            &mut plan,
        )?;
    } else if let Some(old) = find_old(previous_files, ManagedRole::HlslCompiler) {
        let target = game_root.join(HLSL_COMPILER_NAME);
        if inspect_existing_file(&target)? {
            let current_sha = sha256_file(&target)?;
            if current_sha == old.sha256 {
                plan.managed_files.push(old.clone());
            } else {
                plan.outcome_files.push(FileChange {
                    path: HLSL_COMPILER_NAME.to_string(),
                    kind: ChangeKind::KeptModified,
                });
            }
        }
        // If the DLL vanished, just drop it from state (nothing to repair with).
    }

    // 3) ReShade.ini seed (create-only; never clobber an existing file).
    plan_config(&game_root, previous_files, &mut plan)?;

    let Plan {
        writes,
        managed_files,
        outcome_files,
    } = plan;

    // 4) Shader directories.
    let previous_dirs = previous
        .as_ref()
        .map_or(&[][..], |record| record.directories.as_slice());
    let mut directories_created: Vec<String> = Vec::new();
    let mut managed_dirs: Vec<String> = Vec::new();
    for rel in [SHADER_ROOT_DIR, SHADER_DIR, TEXTURE_DIR] {
        let target = game_root.join(rel);
        let existed = inspect_existing_dir(&target)?;
        let was_managed = previous_dirs.iter().any(|dir| dir == rel);
        match existed {
            true => {
                if was_managed {
                    managed_dirs.push(rel.to_string());
                }
            }
            false => {
                directories_created.push(rel.to_string());
                managed_dirs.push(rel.to_string());
            }
        }
    }

    let new_record = ReshadeInstallation {
        proxy_dll: PROXY_DLL_NAME.to_string(),
        payload_sha256: payload.sha256.clone(),
        payload_source: payload.source.clone(),
        files: managed_files.clone(),
        directories: managed_dirs,
    };
    let record_changed = previous.as_ref() != Some(&new_record);
    let mutated = !writes.is_empty() || !directories_created.is_empty();

    // Apply phase with best-effort rollback on failure. Keep a snapshot of the
    // in-memory state so a failed save also leaves the caller's store unchanged.
    let state_backup = state.clone();
    let mut created_dirs: Vec<PathBuf> = Vec::new();
    let mut created_files: Vec<PathBuf> = Vec::new();
    let mut replaced_backups: Vec<(PathBuf, Vec<u8>)> = Vec::new();
    let apply_result: Result<()> = (|| {
        for rel in &directories_created {
            let target = game_root.join(rel);
            match fs::create_dir(&target) {
                Ok(()) => created_dirs.push(target),
                // Never claim or later delete a directory someone else created.
                Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                    return Err(Error::Conflict {
                        path: target,
                        reason: "directory appeared concurrently; refusing to claim it".into(),
                    });
                }
                Err(e) => return Err(Error::io(&target, e)),
            }
        }

        for write in &writes {
            let target = game_root.join(write.rel);
            match &write.action {
                WriteAction::Create => {
                    write_new_file(&target, &write.bytes)?;
                    created_files.push(target);
                }
                WriteAction::Replace { original } => {
                    state::write_atomic(&target, &write.bytes)?;
                    replaced_backups.push((target, original.clone()));
                }
            }
        }

        if record_changed || mutated {
            let history_files: Vec<HistoryChange> = writes
                .iter()
                .map(|write| {
                    let kind = match write.action {
                        WriteAction::Create => ChangeKind::Created.as_str(),
                        WriteAction::Replace { .. } => ChangeKind::Replaced.as_str(),
                    };
                    HistoryChange::new(
                        write.rel,
                        kind,
                        write.before_sha256.clone(),
                        Some(write.sha256.clone()),
                    )
                })
                .collect();
            state.set_reshade(&game_root_key, new_record);
            if !history_files.is_empty() || record_changed {
                state.push_history(HistoryEntry {
                    timestamp_unix: state::now_unix(),
                    action: "install".to_string(),
                    game_root: game_root_key.clone(),
                    files: history_files,
                    directories_removed: Vec::new(),
                    directories_kept: Vec::new(),
                });
            }
            state.save()?;
        }
        Ok(())
    })();

    if let Err(error) = apply_result {
        rollback_install(&created_files, &replaced_backups, &created_dirs);
        *state = state_backup;
        return Err(error);
    }

    Ok(InstallOutcome {
        files: outcome_files,
        directories_created,
    })
}

/// Remove ReShade files recorded for `game_root`.
///
/// Files whose current content no longer matches the install-time hash (user
/// modifications) and directories that are not empty are left in place and
/// reported. If no state record exists, this is a no-op.
pub fn uninstall(game_root: &Path, state: &mut StateStore) -> Result<UninstallOutcome> {
    let candidate_keys = candidate_game_root_keys(game_root);

    let found_key = candidate_keys
        .iter()
        .find(|key| {
            state
                .installation(key)
                .and_then(|entry| entry.reshade.as_ref())
                .is_some()
        })
        .cloned();
    let Some(key) = found_key else {
        return Ok(UninstallOutcome {
            was_installed: false,
            files: Vec::new(),
            directories_removed: Vec::new(),
            directories_kept: Vec::new(),
        });
    };
    let record = state
        .installation(&key)
        .and_then(|entry| entry.reshade.clone())
        .ok_or_else(|| Error::State(format!("installation {key:?} vanished while reading")))?;
    let root = PathBuf::from(&key);

    let state_backup = state.clone();
    let mut removed_files: Vec<(PathBuf, Vec<u8>)> = Vec::new();
    let mut removed_dirs: Vec<PathBuf> = Vec::new();

    let remove_result: Result<RemovalResult> = (|| {
        let mut outcome_files: Vec<FileChange> = Vec::new();
        let mut history_files: Vec<HistoryChange> = Vec::new();

        for file in &record.files {
            if !state::is_safe_relative_path(&file.path) {
                return Err(Error::State(format!(
                    "refusing unsafe managed path {:?} for {key}",
                    file.path
                )));
            }
            let target = root.join(&file.path);
            let metadata = match fs::symlink_metadata(&target) {
                Ok(metadata) => metadata,
                Err(e) if e.kind() == ErrorKind::NotFound => continue,
                Err(e) => return Err(Error::io(&target, e)),
            };
            let file_type = metadata.file_type();
            if file_type.is_file() {
                let bytes = fs::read(&target).map_err(|e| Error::io(&target, e))?;
                let current_sha = sha256_hex(&bytes);
                if current_sha == file.sha256 {
                    fs::remove_file(&target).map_err(|e| Error::io(&target, e))?;
                    removed_files.push((target, bytes));
                    outcome_files.push(FileChange {
                        path: file.path.clone(),
                        kind: ChangeKind::Removed,
                    });
                    history_files.push(HistoryChange::new(
                        &file.path,
                        "removed",
                        Some(file.sha256.clone()),
                        None,
                    ));
                } else {
                    outcome_files.push(FileChange {
                        path: file.path.clone(),
                        kind: ChangeKind::KeptModified,
                    });
                    history_files.push(HistoryChange::new(
                        &file.path,
                        "kept_modified",
                        Some(file.sha256.clone()),
                        Some(current_sha),
                    ));
                }
            } else {
                // Symlink or directory where a managed file should be: never
                // follow or delete it (we only ever create regular files).
                outcome_files.push(FileChange {
                    path: file.path.clone(),
                    kind: ChangeKind::KeptModified,
                });
                history_files.push(HistoryChange::new(
                    &file.path,
                    "kept_modified",
                    Some(file.sha256.clone()),
                    None,
                ));
            }
        }

        // Remove recorded directories deepest-first, only if empty.
        let mut dirs: Vec<&String> = record.directories.iter().collect();
        dirs.sort_by_key(|dir| std::cmp::Reverse(dir.matches('/').count()));
        let mut directories_removed: Vec<String> = Vec::new();
        let mut directories_kept: Vec<String> = Vec::new();
        for rel in dirs {
            if !state::is_safe_relative_path(rel) {
                return Err(Error::State(format!(
                    "refusing unsafe managed directory {rel:?} for {key}"
                )));
            }
            let target = root.join(rel);
            let metadata = match fs::symlink_metadata(&target) {
                Ok(metadata) => metadata,
                Err(e) if e.kind() == ErrorKind::NotFound => continue,
                Err(e) => return Err(Error::io(&target, e)),
            };
            if !metadata.file_type().is_dir() {
                directories_kept.push(rel.clone());
                continue;
            }
            let mut entries = fs::read_dir(&target).map_err(|e| Error::io(&target, e))?;
            if entries.next().is_some() {
                directories_kept.push(rel.clone());
            } else {
                drop(entries);
                fs::remove_dir(&target).map_err(|e| Error::io(&target, e))?;
                removed_dirs.push(target);
                directories_removed.push(rel.clone());
            }
        }
        Ok(RemovalResult {
            outcome_files,
            history_files,
            directories_removed,
            directories_kept,
        })
    })();

    let RemovalResult {
        outcome_files,
        history_files,
        directories_removed,
        directories_kept,
    } = match remove_result {
        Ok(result) => result,
        Err(error) => {
            rollback_uninstall(&removed_files, &removed_dirs);
            *state = state_backup;
            return Err(error);
        }
    };

    state.clear_reshade(&key);
    state.push_history(HistoryEntry {
        timestamp_unix: state::now_unix(),
        action: "uninstall".to_string(),
        game_root: key,
        files: history_files,
        directories_removed: directories_removed.clone(),
        directories_kept: directories_kept.clone(),
    });
    if let Err(error) = state.save() {
        rollback_uninstall(&removed_files, &removed_dirs);
        *state = state_backup;
        return Err(error);
    }

    Ok(UninstallOutcome {
        was_installed: true,
        files: outcome_files,
        directories_removed,
        directories_kept,
    })
}

fn plan_binary(
    game_root: &Path,
    rel: &'static str,
    role: ManagedRole,
    payload: &DllPayload,
    previous_files: &[ManagedFile],
    plan: &mut Plan,
) -> Result<()> {
    let target = game_root.join(rel);
    let old = find_old(previous_files, role);
    if !inspect_existing_file(&target)? {
        plan.writes.push(PlannedWrite {
            rel,
            bytes: payload.bytes.clone(),
            sha256: payload.sha256.clone(),
            action: WriteAction::Create,
            before_sha256: None,
        });
        plan.managed_files.push(ManagedFile {
            path: rel.to_string(),
            sha256: payload.sha256.clone(),
            role,
        });
        plan.outcome_files.push(FileChange {
            path: rel.to_string(),
            kind: ChangeKind::Created,
        });
        return Ok(());
    }

    let current_sha = sha256_file(&target)?;
    match old {
        Some(old) if old.sha256 == current_sha => {
            if current_sha == payload.sha256 {
                plan.managed_files.push(ManagedFile {
                    path: rel.to_string(),
                    sha256: old.sha256.clone(),
                    role,
                });
            } else {
                let original = fs::read(&target).map_err(|e| Error::io(&target, e))?;
                plan.writes.push(PlannedWrite {
                    rel,
                    bytes: payload.bytes.clone(),
                    sha256: payload.sha256.clone(),
                    action: WriteAction::Replace { original },
                    before_sha256: Some(current_sha),
                });
                plan.managed_files.push(ManagedFile {
                    path: rel.to_string(),
                    sha256: payload.sha256.clone(),
                    role,
                });
                plan.outcome_files.push(FileChange {
                    path: rel.to_string(),
                    kind: ChangeKind::Replaced,
                });
            }
            Ok(())
        }
        Some(_) => Err(Error::Conflict {
            path: target,
            reason: format!(
                "{rel} was modified since ams2-tools installed it; remove or restore it before reinstalling"
            ),
        }),
        None => Err(Error::Conflict {
            path: target,
            reason: format!(
                "{rel} already exists and is not managed by ams2-tools; move it away before installing"
            ),
        }),
    }
}

fn plan_config(game_root: &Path, previous_files: &[ManagedFile], plan: &mut Plan) -> Result<()> {
    let desired_sha = sha256_hex(DEFAULT_INI.as_bytes());
    let target = game_root.join(RESHADE_INI_NAME);
    let old = find_old(previous_files, ManagedRole::Config);

    if !inspect_existing_file(&target)? {
        plan.writes.push(PlannedWrite {
            rel: RESHADE_INI_NAME,
            bytes: DEFAULT_INI.as_bytes().to_vec(),
            sha256: desired_sha.clone(),
            action: WriteAction::Create,
            before_sha256: None,
        });
        plan.managed_files.push(ManagedFile {
            path: RESHADE_INI_NAME.to_string(),
            sha256: desired_sha,
            role: ManagedRole::Config,
        });
        plan.outcome_files.push(FileChange {
            path: RESHADE_INI_NAME.to_string(),
            kind: ChangeKind::Created,
        });
        return Ok(());
    }

    let current_sha = sha256_file(&target)?;
    match old {
        Some(old) if old.sha256 == current_sha => {
            if current_sha == desired_sha {
                plan.managed_files.push(ManagedFile {
                    path: RESHADE_INI_NAME.to_string(),
                    sha256: old.sha256.clone(),
                    role: ManagedRole::Config,
                });
            } else {
                let original = fs::read(&target).map_err(|e| Error::io(&target, e))?;
                plan.writes.push(PlannedWrite {
                    rel: RESHADE_INI_NAME,
                    bytes: DEFAULT_INI.as_bytes().to_vec(),
                    sha256: desired_sha.clone(),
                    action: WriteAction::Replace { original },
                    before_sha256: Some(current_sha),
                });
                plan.managed_files.push(ManagedFile {
                    path: RESHADE_INI_NAME.to_string(),
                    sha256: desired_sha,
                    role: ManagedRole::Config,
                });
                plan.outcome_files.push(FileChange {
                    path: RESHADE_INI_NAME.to_string(),
                    kind: ChangeKind::Replaced,
                });
            }
        }
        Some(_) | None => {
            // Existing user config (or modified ours): never touch; don't claim.
            plan.outcome_files.push(FileChange {
                path: RESHADE_INI_NAME.to_string(),
                kind: ChangeKind::SkippedExisting,
            });
        }
    }
    Ok(())
}

fn find_old(files: &[ManagedFile], role: ManagedRole) -> Option<&ManagedFile> {
    files.iter().find(|file| file.role == role)
}

/// `Ok(true)` if `path` is an existing regular file (not a symlink); `Ok(false)`
/// if missing; `Err(Conflict)` if it is a symlink or non-regular.
fn inspect_existing_file(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            let file_type = metadata.file_type();
            if file_type.is_symlink() {
                return Err(Error::Conflict {
                    path: path.to_path_buf(),
                    reason: "path is a symlink; refusing to follow it".into(),
                });
            }
            if !file_type.is_file() {
                return Err(Error::Conflict {
                    path: path.to_path_buf(),
                    reason: "path exists and is not a regular file".into(),
                });
            }
            Ok(true)
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(Error::io(path, e)),
    }
}

/// `Ok(true)` if `path` is an existing real directory; `Ok(false)` if missing;
/// `Err(Conflict)` if it is a symlink or non-directory.
fn inspect_existing_dir(path: &Path) -> Result<bool> {
    match fs::symlink_metadata(path) {
        Ok(metadata) => {
            let file_type = metadata.file_type();
            if file_type.is_symlink() {
                return Err(Error::Conflict {
                    path: path.to_path_buf(),
                    reason: "path is a symlink; refusing to follow it".into(),
                });
            }
            if !file_type.is_dir() {
                return Err(Error::Conflict {
                    path: path.to_path_buf(),
                    reason: "path exists and is not a directory".into(),
                });
            }
            Ok(true)
        }
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(false),
        Err(e) => Err(Error::io(path, e)),
    }
}

fn write_new_file(path: &Path, bytes: &[u8]) -> Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|e| {
            if e.kind() == ErrorKind::AlreadyExists {
                Error::Conflict {
                    path: path.to_path_buf(),
                    reason: "file appeared concurrently; refusing to overwrite".into(),
                }
            } else {
                Error::io(path, e)
            }
        })?;
    let result = file.write_all(bytes).and_then(|()| file.sync_all());
    drop(file);
    if let Err(e) = result {
        let _ = fs::remove_file(path);
        return Err(Error::io(path, e));
    }
    Ok(())
}

fn rollback_install(
    created_files: &[PathBuf],
    replaced_backups: &[(PathBuf, Vec<u8>)],
    created_dirs: &[PathBuf],
) {
    for (path, original) in replaced_backups {
        let _ = state::write_atomic(path, original);
    }
    for path in created_files {
        let _ = fs::remove_file(path);
    }
    for dir in created_dirs.iter().rev() {
        let _ = fs::remove_dir(dir);
    }
}

fn rollback_uninstall(removed_files: &[(PathBuf, Vec<u8>)], removed_dirs: &[PathBuf]) {
    for dir in removed_dirs.iter().rev() {
        let _ = fs::create_dir(dir);
    }
    for (path, bytes) in removed_files {
        let _ = fs::write(path, bytes);
    }
}

fn canonical_game_root(path: &Path) -> Result<PathBuf> {
    fs::canonicalize(path).map_err(|e| Error::io(path, e))
}

/// Candidate state keys for `game_root`: canonical path first, then the path as given.
///
/// Shared by uninstall and status inspection so both find the same installation
/// record even when the caller passes a symlinked or non-canonical game root.
pub(crate) fn candidate_game_root_keys(game_root: &Path) -> Vec<String> {
    let mut keys = Vec::new();
    if let Ok(canonical) = fs::canonicalize(game_root)
        && let Some(text) = canonical.to_str()
    {
        keys.push(text.to_string());
    }
    if let Some(text) = game_root.to_str()
        && !keys.iter().any(|key| key == text)
    {
        keys.push(text.to_string());
    }
    keys
}

fn game_root_key(game_root: &Path) -> Result<String> {
    game_root.to_str().map(str::to_string).ok_or_else(|| {
        Error::State(format!(
            "game root {} is not valid UTF-8",
            game_root.display()
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game;
    use crate::game::test_support::fake_steam_root;
    use crate::pe::Arch;
    use crate::pe::test_support::fake_dll;

    struct Fixture {
        base: PathBuf,
        install: Ams2Install,
        state_path: PathBuf,
    }

    impl Fixture {
        fn new(name: &str) -> Self {
            let base = std::env::temp_dir().join(format!(
                "ams2-tools-reshade-{}-{}",
                std::process::id(),
                name
            ));
            let _ = fs::remove_dir_all(&base);
            fs::create_dir_all(&base).unwrap();
            let steam_root = fake_steam_root(&base, 0x8664, true, true);
            let install = game::locate_in_steam_root(&steam_root).unwrap();
            let state_path = base.join("state/state.json");
            Fixture {
                base,
                install,
                state_path,
            }
        }

        fn open_state(&self) -> StateStore {
            StateStore::open(&self.state_path).unwrap()
        }

        fn game_file(&self, rel: &str) -> PathBuf {
            self.install.game_root.join(rel)
        }

        fn cleanup(&self) {
            let _ = fs::remove_dir_all(&self.base);
        }
    }

    fn payload(bytes: Vec<u8>) -> DllPayload {
        DllPayload::from_bytes(bytes, Arch::X86_64, "test-payload").unwrap()
    }

    fn fake_payload() -> DllPayload {
        payload(fake_dll(0x8664))
    }

    fn other_payload() -> DllPayload {
        let mut bytes = fake_dll(0x8664);
        bytes.push(0x42);
        payload(bytes)
    }

    #[test]
    fn fresh_install_is_idempotent_and_uninstalls_cleanly() {
        let fx = Fixture::new("fresh");
        let payload = fake_payload();
        let mut state = fx.open_state();

        let outcome = install(&fx.install, &payload, None, &mut state).unwrap();
        assert!(outcome.mutated());
        assert!(outcome.files.contains(&FileChange {
            path: "dxgi.dll".into(),
            kind: ChangeKind::Created,
        }));
        assert!(outcome.files.contains(&FileChange {
            path: "ReShade.ini".into(),
            kind: ChangeKind::Created,
        }));
        assert_eq!(
            outcome.directories_created,
            vec![
                "reshade-shaders".to_string(),
                "reshade-shaders/Shaders".to_string(),
                "reshade-shaders/Textures".to_string()
            ]
        );

        assert_eq!(fs::read(fx.game_file("dxgi.dll")).unwrap(), payload.bytes);
        assert_eq!(
            fs::read_to_string(fx.game_file("ReShade.ini")).unwrap(),
            DEFAULT_INI
        );
        assert!(fx.game_file("reshade-shaders/Shaders").is_dir());
        assert!(fx.game_file("reshade-shaders/Textures").is_dir());
        assert!(fx.state_path.is_file());

        let record = state
            .installation(fx.install.game_root.to_str().unwrap())
            .unwrap()
            .reshade
            .clone()
            .unwrap();
        assert_eq!(record.proxy_dll, "dxgi.dll");
        assert_eq!(record.payload_sha256, payload.sha256);
        assert_eq!(record.files.len(), 2);
        assert_eq!(state.history().len(), 1);
        assert_eq!(state.history()[0].action, "install");
        assert_eq!(state.history()[0].files.len(), 2);

        // Idempotent re-run from fresh state store.
        let mut state2 = fx.open_state();
        let outcome2 = install(&fx.install, &payload, None, &mut state2).unwrap();
        assert!(!outcome2.mutated());
        assert!(outcome2.files.is_empty());
        assert!(outcome2.directories_created.is_empty());
        assert_eq!(state2.history().len(), 1);
        assert_eq!(fs::read(fx.game_file("dxgi.dll")).unwrap(), payload.bytes);

        // Uninstall from a fresh state store (separate invocation).
        let mut state3 = fx.open_state();
        let un = uninstall(&fx.install.game_root, &mut state3).unwrap();
        assert!(un.was_installed);
        assert!(un.mutated());
        assert_eq!(
            un.files
                .iter()
                .map(|c| (c.path.as_str(), c.kind))
                .collect::<Vec<_>>(),
            vec![
                ("dxgi.dll", ChangeKind::Removed),
                ("ReShade.ini", ChangeKind::Removed)
            ]
        );
        assert_eq!(un.directories_removed.len(), 3);
        assert!(un.directories_kept.is_empty());
        assert!(!fx.game_file("dxgi.dll").exists());
        assert!(!fx.game_file("ReShade.ini").exists());
        assert!(!fx.game_file("reshade-shaders").exists());
        assert!(state3.installations().is_empty());
        assert_eq!(state3.history().len(), 2);
        assert_eq!(state3.history()[1].action, "uninstall");

        // Second uninstall is a no-op.
        let un2 = uninstall(&fx.install.game_root, &mut state3).unwrap();
        assert!(!un2.was_installed);
        assert!(!un2.mutated());
        assert_eq!(state3.history().len(), 2);

        fx.cleanup();
    }

    #[test]
    fn existing_unmanaged_proxy_blocks_install_without_side_effects() {
        let fx = Fixture::new("conflict-proxy");
        fs::write(fx.game_file("dxgi.dll"), b"user's own dll").unwrap();
        let payload = fake_payload();
        let mut state = fx.open_state();

        let err = install(&fx.install, &payload, None, &mut state).unwrap_err();
        assert!(matches!(err, Error::Conflict { .. }), "got {err:?}");
        assert_eq!(
            fs::read(fx.game_file("dxgi.dll")).unwrap(),
            b"user's own dll"
        );
        assert!(!fx.game_file("ReShade.ini").exists());
        assert!(!fx.game_file("reshade-shaders").exists());
        assert!(!fx.state_path.exists());
        assert!(state.installations().is_empty());
        assert!(state.history().is_empty());

        fx.cleanup();
    }

    #[test]
    fn existing_ini_is_left_untouched_and_not_managed() {
        let fx = Fixture::new("existing-ini");
        fs::write(fx.game_file("ReShade.ini"), "user's config\r\n").unwrap();
        let payload = fake_payload();
        let mut state = fx.open_state();

        let outcome = install(&fx.install, &payload, None, &mut state).unwrap();
        assert!(outcome.files.contains(&FileChange {
            path: "ReShade.ini".into(),
            kind: ChangeKind::SkippedExisting,
        }));
        assert_eq!(
            fs::read_to_string(fx.game_file("ReShade.ini")).unwrap(),
            "user's config\r\n"
        );
        let record = state
            .installation(fx.install.game_root.to_str().unwrap())
            .unwrap()
            .reshade
            .clone()
            .unwrap();
        assert_eq!(record.files.len(), 1);
        assert_eq!(record.files[0].path, "dxgi.dll");

        let un = uninstall(&fx.install.game_root, &mut state).unwrap();
        assert!(un.was_installed);
        assert!(!fx.game_file("dxgi.dll").exists());
        assert_eq!(
            fs::read_to_string(fx.game_file("ReShade.ini")).unwrap(),
            "user's config\r\n"
        );
        assert!(!fx.game_file("reshade-shaders").exists());
        fx.cleanup();
    }

    #[test]
    fn modified_managed_ini_is_kept_on_uninstall() {
        let fx = Fixture::new("modified-ini");
        let payload = fake_payload();
        let mut state = fx.open_state();
        install(&fx.install, &payload, None, &mut state).unwrap();

        fs::write(fx.game_file("ReShade.ini"), "user edited\r\n").unwrap();
        let un = uninstall(&fx.install.game_root, &mut state).unwrap();
        assert!(un.files.contains(&FileChange {
            path: "ReShade.ini".into(),
            kind: ChangeKind::KeptModified,
        }));
        assert_eq!(
            fs::read_to_string(fx.game_file("ReShade.ini")).unwrap(),
            "user edited\r\n"
        );
        assert!(!fx.game_file("dxgi.dll").exists());
        fx.cleanup();
    }

    #[test]
    fn modified_proxy_blocks_reinstall_and_survives_uninstall() {
        let fx = Fixture::new("modified-proxy");
        let payload = fake_payload();
        let mut state = fx.open_state();
        install(&fx.install, &payload, None, &mut state).unwrap();

        let mut modified = payload.bytes.clone();
        modified.push(0x99);
        fs::write(fx.game_file("dxgi.dll"), &modified).unwrap();

        let err = install(&fx.install, &payload, None, &mut state).unwrap_err();
        assert!(matches!(err, Error::Conflict { .. }), "got {err:?}");
        assert_eq!(fs::read(fx.game_file("dxgi.dll")).unwrap(), modified);

        let un = uninstall(&fx.install.game_root, &mut state).unwrap();
        assert!(un.files.contains(&FileChange {
            path: "dxgi.dll".into(),
            kind: ChangeKind::KeptModified,
        }));
        assert_eq!(fs::read(fx.game_file("dxgi.dll")).unwrap(), modified);
        fx.cleanup();
    }

    #[test]
    fn upgrade_replaces_managed_proxy_dll() {
        let fx = Fixture::new("upgrade");
        let payload_a = fake_payload();
        let payload_b = other_payload();
        let mut state = fx.open_state();

        install(&fx.install, &payload_a, None, &mut state).unwrap();
        let outcome = install(&fx.install, &payload_b, None, &mut state).unwrap();
        assert!(outcome.mutated());
        assert!(outcome.files.contains(&FileChange {
            path: "dxgi.dll".into(),
            kind: ChangeKind::Replaced,
        }));
        assert_eq!(fs::read(fx.game_file("dxgi.dll")).unwrap(), payload_b.bytes);

        let record = state
            .installation(fx.install.game_root.to_str().unwrap())
            .unwrap()
            .reshade
            .clone()
            .unwrap();
        assert_eq!(record.payload_sha256, payload_b.sha256);
        assert_eq!(
            record
                .files
                .iter()
                .find(|f| f.path == "dxgi.dll")
                .unwrap()
                .sha256,
            payload_b.sha256
        );
        // Snapshot/history: second install logs before/after hashes.
        assert_eq!(state.history().len(), 2);
        let upgrade_entry = &state.history()[1];
        let proxy_change = upgrade_entry
            .files
            .iter()
            .find(|c| c.path == "dxgi.dll")
            .unwrap();
        assert_eq!(
            proxy_change.before_sha256.as_deref(),
            Some(payload_a.sha256.as_str())
        );
        assert_eq!(
            proxy_change.after_sha256.as_deref(),
            Some(payload_b.sha256.as_str())
        );
        fx.cleanup();
    }

    #[test]
    fn optional_hlsl_compiler_is_managed_and_carried_over() {
        let fx = Fixture::new("hlsl");
        let payload = fake_payload();
        let mut compiler_bytes = fake_dll(0x8664);
        compiler_bytes.extend_from_slice(b"compiler-v1");
        let compiler =
            DllPayload::from_bytes(compiler_bytes, Arch::X86_64, HLSL_COMPILER_NAME).unwrap();

        let mut state = fx.open_state();
        let outcome = install(&fx.install, &payload, Some(&compiler), &mut state).unwrap();
        assert!(outcome.files.contains(&FileChange {
            path: HLSL_COMPILER_NAME.into(),
            kind: ChangeKind::Created,
        }));
        assert_eq!(
            fs::read(fx.game_file(HLSL_COMPILER_NAME)).unwrap(),
            compiler.bytes
        );

        // Reinstall without a compiler payload: existing managed copy is kept.
        let outcome2 = install(&fx.install, &payload, None, &mut state).unwrap();
        assert!(!outcome2.mutated());
        assert!(fx.game_file(HLSL_COMPILER_NAME).is_file());
        let record = state
            .installation(fx.install.game_root.to_str().unwrap())
            .unwrap()
            .reshade
            .clone()
            .unwrap();
        assert!(
            record
                .files
                .iter()
                .any(|f| f.role == ManagedRole::HlslCompiler)
        );

        let un = uninstall(&fx.install.game_root, &mut state).unwrap();
        assert!(!fx.game_file(HLSL_COMPILER_NAME).exists());
        assert!(
            un.files
                .iter()
                .any(|c| c.path == HLSL_COMPILER_NAME && c.kind == ChangeKind::Removed)
        );
        fx.cleanup();
    }

    #[test]
    fn preexisting_shader_directory_is_not_removed() {
        let fx = Fixture::new("user-shaders");
        fs::create_dir_all(fx.game_file("reshade-shaders/Shaders")).unwrap();
        fs::write(
            fx.game_file("reshade-shaders/Shaders/mine.fx"),
            b"// shader",
        )
        .unwrap();
        let payload = fake_payload();
        let mut state = fx.open_state();

        let outcome = install(&fx.install, &payload, None, &mut state).unwrap();
        assert_eq!(
            outcome.directories_created,
            vec!["reshade-shaders/Textures".to_string()]
        );

        let un = uninstall(&fx.install.game_root, &mut state).unwrap();
        assert_eq!(
            un.directories_removed,
            vec!["reshade-shaders/Textures".to_string()]
        );
        assert!(un.directories_kept.is_empty());
        assert!(fx.game_file("reshade-shaders/Shaders/mine.fx").is_file());
        assert!(fx.game_file("reshade-shaders").is_dir());
        assert!(!fx.game_file("reshade-shaders/Textures").exists());
        fx.cleanup();
    }

    #[test]
    fn non_empty_managed_directories_are_kept() {
        let fx = Fixture::new("kept-dirs");
        let payload = fake_payload();
        let mut state = fx.open_state();
        install(&fx.install, &payload, None, &mut state).unwrap();

        fs::write(fx.game_file("reshade-shaders/Shaders/extra.fx"), b"//").unwrap();
        let un = uninstall(&fx.install.game_root, &mut state).unwrap();
        assert_eq!(
            un.directories_removed,
            vec!["reshade-shaders/Textures".to_string()]
        );
        assert_eq!(
            un.directories_kept,
            vec![
                "reshade-shaders/Shaders".to_string(),
                "reshade-shaders".to_string()
            ]
        );
        assert!(fx.game_file("reshade-shaders/Shaders/extra.fx").is_file());
        fx.cleanup();
    }

    #[test]
    fn payload_arch_mismatch_is_rejected() {
        let fx = Fixture::new("arch");
        let wrong = DllPayload::from_bytes(fake_dll(0x014c), Arch::X86, "wrong").unwrap();
        let mut state = fx.open_state();
        let err = install(&fx.install, &wrong, None, &mut state).unwrap_err();
        assert!(matches!(err, Error::Payload(_)), "got {err:?}");
        assert!(!fx.game_file("dxgi.dll").exists());
        assert!(!fx.state_path.exists());

        let compiler_wrong = DllPayload::from_bytes(fake_dll(0x014c), Arch::X86, "wrong").unwrap();
        let good = fake_payload();
        let err = install(&fx.install, &good, Some(&compiler_wrong), &mut state).unwrap_err();
        assert!(matches!(err, Error::Payload(_)), "got {err:?}");
        assert!(!fx.game_file("dxgi.dll").exists());
        fx.cleanup();
    }

    #[cfg(unix)]
    #[test]
    fn symlink_targets_are_rejected() {
        let fx = Fixture::new("symlink");
        let outside = fx.base.join("outside.dll");
        fs::write(&outside, b"outside").unwrap();
        std::os::unix::fs::symlink(&outside, fx.game_file("dxgi.dll")).unwrap();

        let payload = fake_payload();
        let mut state = fx.open_state();
        let err = install(&fx.install, &payload, None, &mut state).unwrap_err();
        assert!(matches!(err, Error::Conflict { .. }), "got {err:?}");
        assert_eq!(fs::read(&outside).unwrap(), b"outside");
        assert!(!fx.game_file("ReShade.ini").exists());

        fs::remove_file(fx.game_file("dxgi.dll")).unwrap();
        fs::create_dir_all(fx.base.join("elsewhere")).unwrap();
        std::os::unix::fs::symlink(fx.base.join("elsewhere"), fx.game_file("reshade-shaders"))
            .unwrap();
        let err = install(&fx.install, &payload, None, &mut state).unwrap_err();
        assert!(matches!(err, Error::Conflict { .. }), "got {err:?}");
        assert!(!fx.game_file("dxgi.dll").exists());
        assert!(!fx.game_file("ReShade.ini").exists());
        fx.cleanup();
    }

    #[cfg(unix)]
    #[test]
    fn state_save_failure_rolls_back_writes() {
        use std::os::unix::fs::PermissionsExt;

        let fx = Fixture::new("rollback");
        let state_dir = fx.base.join("readonly-state");
        fs::create_dir_all(&state_dir).unwrap();
        fs::set_permissions(&state_dir, fs::Permissions::from_mode(0o555)).unwrap();
        // Root ignores write permission bits; skip if the probe succeeded.
        let probe = state_dir.join("probe");
        if fs::write(&probe, b"x").is_ok() {
            let _ = fs::remove_file(&probe);
            let _ = fs::set_permissions(&state_dir, fs::Permissions::from_mode(0o755));
            fx.cleanup();
            return;
        }
        let state_path = state_dir.join("state.json");
        let mut state = StateStore::open(&state_path).unwrap();
        let payload = fake_payload();

        let err = install(&fx.install, &payload, None, &mut state).unwrap_err();
        assert!(matches!(err, Error::Io { .. }), "got {err:?}");
        assert!(!fx.game_file("dxgi.dll").exists());
        assert!(!fx.game_file("ReShade.ini").exists());
        assert!(!fx.game_file("reshade-shaders").exists());

        fs::set_permissions(&state_dir, fs::Permissions::from_mode(0o755)).unwrap();
        fx.cleanup();
    }

    #[cfg(unix)]
    #[test]
    fn uninstall_state_save_failure_restores_files_and_state() {
        use std::os::unix::fs::PermissionsExt;

        let fx = Fixture::new("uninstall-rollback");
        let state_dir = fx.base.join("state-ro");
        fs::create_dir_all(&state_dir).unwrap();
        let state_path = state_dir.join("state.json");
        let payload = fake_payload();
        let mut state = StateStore::open(&state_path).unwrap();
        install(&fx.install, &payload, None, &mut state).unwrap();
        let history_before = state.history().len();

        fs::set_permissions(&state_dir, fs::Permissions::from_mode(0o555)).unwrap();
        let probe = state_dir.join("probe");
        if fs::write(&probe, b"x").is_ok() {
            let _ = fs::remove_file(&probe);
            let _ = fs::set_permissions(&state_dir, fs::Permissions::from_mode(0o755));
            fx.cleanup();
            return;
        }

        let err = uninstall(&fx.install.game_root, &mut state).unwrap_err();
        assert!(matches!(err, Error::Io { .. }), "got {err:?}");
        assert_eq!(fs::read(fx.game_file("dxgi.dll")).unwrap(), payload.bytes);
        assert_eq!(
            fs::read_to_string(fx.game_file("ReShade.ini")).unwrap(),
            DEFAULT_INI
        );
        assert!(fx.game_file("reshade-shaders/Shaders").is_dir());
        assert!(fx.game_file("reshade-shaders/Textures").is_dir());
        assert_eq!(
            state
                .installation(fx.install.game_root.to_str().unwrap())
                .and_then(|entry| entry.reshade.as_ref())
                .map(|record| record.payload_sha256.as_str()),
            Some(payload.sha256.as_str())
        );
        assert_eq!(state.history().len(), history_before);

        fs::set_permissions(&state_dir, fs::Permissions::from_mode(0o755)).unwrap();
        // A retry now succeeds and removes everything cleanly.
        let un = uninstall(&fx.install.game_root, &mut state).unwrap();
        assert!(un.mutated());
        assert!(!fx.game_file("dxgi.dll").exists());
        assert!(!fx.game_file("reshade-shaders").exists());
        fx.cleanup();
    }
}
