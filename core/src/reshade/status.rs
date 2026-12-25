//! Read-only inspection of the current ReShade state for a game directory.
//!
//! Status calculation is domain logic (not CLI/GUI formatting): it compares
//! the recorded state with what is actually on disk, and reports target paths
//! that are occupied by files we do not manage. It never mutates anything.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use crate::error::{Error, Result};
use crate::reshade::config::{RESHADE_INI_NAME, SHADER_DIR, SHADER_ROOT_DIR, TEXTURE_DIR};
use crate::reshade::install::{HLSL_COMPILER_NAME, PROXY_DLL_NAME, candidate_game_root_keys};
use crate::sha256::sha256_file;
use crate::state::{ManagedFile, ManagedRole, ReshadeInstallation, StateStore};

/// Health of a file recorded as managed in state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManagedFileHealth {
    /// Regular file whose SHA-256 still matches the recorded install hash.
    Intact,
    /// Regular file whose content differs from the recorded install hash.
    Modified,
    /// Recorded file is not present on disk.
    Missing,
    /// A symlink or non-regular path exists where the managed file belongs.
    NotRegularFile,
}

impl ManagedFileHealth {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            ManagedFileHealth::Intact => "intact",
            ManagedFileHealth::Modified => "modified",
            ManagedFileHealth::Missing => "missing",
            ManagedFileHealth::NotRegularFile => "not_regular_file",
        }
    }
}

/// One managed file and its current on-disk health.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManagedFileStatus {
    pub path: String,
    pub role: ManagedRole,
    pub recorded_sha256: String,
    pub health: ManagedFileHealth,
}

/// Health of a shader directory we may have created.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShaderDirectoryHealth {
    /// Real directory exists.
    Present,
    /// Path does not exist.
    Missing,
    /// A non-directory (including a symlink) occupies the path.
    NotDirectory,
}

impl ShaderDirectoryHealth {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            ShaderDirectoryHealth::Present => "present",
            ShaderDirectoryHealth::Missing => "missing",
            ShaderDirectoryHealth::NotDirectory => "not_directory",
        }
    }
}

/// Shader directory and whether state records us as its creator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShaderDirectoryStatus {
    pub path: String,
    /// True when the directory is recorded in state's `directories` list.
    pub managed: bool,
    pub health: ShaderDirectoryHealth,
}

/// Kind of path sitting at a target location we do not manage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnmanagedPathKind {
    RegularFile,
    Directory,
    Symlink,
    Other,
}

impl UnmanagedPathKind {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            UnmanagedPathKind::RegularFile => "regular_file",
            UnmanagedPathKind::Directory => "directory",
            UnmanagedPathKind::Symlink => "symlink",
            UnmanagedPathKind::Other => "other",
        }
    }
}

/// A ReShade target path that exists on disk but is not claimed by state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnmanagedPath {
    pub path: String,
    pub kind: UnmanagedPathKind,
}

/// Complete read-only status snapshot for ReShade in one game directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReShadeStatus {
    /// State record for this game, if ReShade is recorded as installed.
    pub record: Option<ReshadeInstallation>,
    /// Health of each file recorded in state (empty when not installed).
    pub managed_files: Vec<ManagedFileStatus>,
    /// State of the standard shader directories (`reshade-shaders`, Shaders,
    /// Textures), plus any extra directories recorded in state.
    pub shader_directories: Vec<ShaderDirectoryStatus>,
    /// Existing ReShade target files (`dxgi.dll`, `d3dcompiler_47.dll`,
    /// `ReShade.ini`) not claimed by state.
    pub unmanaged_paths: Vec<UnmanagedPath>,
}

impl ReShadeStatus {
    /// Whether state records a ReShade installation for the game.
    #[must_use]
    pub fn installed(&self) -> bool {
        self.record.is_some()
    }
}

/// Inspect `game_root` against `state` without modifying anything.
pub fn inspect(game_root: &Path, state: &StateStore) -> Result<ReShadeStatus> {
    let record = find_record(game_root, state);
    let record_dirs: &[String] = record
        .as_ref()
        .map_or(&[], |installation| installation.directories.as_slice());
    let record_files: &[ManagedFile] = record
        .as_ref()
        .map_or(&[], |installation| installation.files.as_slice());

    let mut managed_files = Vec::with_capacity(record_files.len());
    for file in record_files {
        let health = inspect_managed_file(&game_root.join(&file.path), &file.sha256)?;
        managed_files.push(ManagedFileStatus {
            path: file.path.clone(),
            role: file.role,
            recorded_sha256: file.sha256.clone(),
            health,
        });
    }

    let mut shader_directories = Vec::new();
    let mut seen_dirs: Vec<&str> = Vec::new();
    for rel in [SHADER_ROOT_DIR, SHADER_DIR, TEXTURE_DIR] {
        let managed = record_dirs.iter().any(|dir| dir == rel);
        let health = inspect_shader_directory(&game_root.join(rel))?;
        shader_directories.push(ShaderDirectoryStatus {
            path: rel.to_string(),
            managed,
            health,
        });
        seen_dirs.push(rel);
    }
    for rel in record_dirs {
        if seen_dirs.iter().any(|seen| *seen == rel) {
            continue;
        }
        let health = inspect_shader_directory(&game_root.join(rel))?;
        shader_directories.push(ShaderDirectoryStatus {
            path: rel.clone(),
            managed: true,
            health,
        });
    }

    let mut unmanaged_paths = Vec::new();
    for rel in [PROXY_DLL_NAME, HLSL_COMPILER_NAME, RESHADE_INI_NAME] {
        let managed = record_files.iter().any(|file| file.path == rel);
        if managed {
            continue;
        }
        if let Some(kind) = existing_path_kind(&game_root.join(rel))? {
            unmanaged_paths.push(UnmanagedPath {
                path: rel.to_string(),
                kind,
            });
        }
    }

    Ok(ReShadeStatus {
        record,
        managed_files,
        shader_directories,
        unmanaged_paths,
    })
}

fn find_record(game_root: &Path, state: &StateStore) -> Option<ReshadeInstallation> {
    candidate_game_root_keys(game_root)
        .into_iter()
        .find_map(|key| {
            state
                .installation(&key)
                .and_then(|entry| entry.reshade.clone())
        })
}

fn inspect_managed_file(target: &Path, expected_sha256: &str) -> Result<ManagedFileHealth> {
    match fs::symlink_metadata(target) {
        Ok(metadata) if metadata.file_type().is_file() => {
            let current_sha256 = sha256_file(target)?;
            if current_sha256 == expected_sha256 {
                Ok(ManagedFileHealth::Intact)
            } else {
                Ok(ManagedFileHealth::Modified)
            }
        }
        Ok(_) => Ok(ManagedFileHealth::NotRegularFile),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(ManagedFileHealth::Missing),
        Err(error) => Err(Error::io(target, error)),
    }
}

fn inspect_shader_directory(target: &Path) -> Result<ShaderDirectoryHealth> {
    match fs::symlink_metadata(target) {
        Ok(metadata) if metadata.file_type().is_dir() => Ok(ShaderDirectoryHealth::Present),
        Ok(_) => Ok(ShaderDirectoryHealth::NotDirectory),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(ShaderDirectoryHealth::Missing),
        Err(error) => Err(Error::io(target, error)),
    }
}

fn existing_path_kind(target: &Path) -> Result<Option<UnmanagedPathKind>> {
    match fs::symlink_metadata(target) {
        Ok(metadata) => {
            let file_type = metadata.file_type();
            let kind = if file_type.is_symlink() {
                UnmanagedPathKind::Symlink
            } else if file_type.is_file() {
                UnmanagedPathKind::RegularFile
            } else if file_type.is_dir() {
                UnmanagedPathKind::Directory
            } else {
                UnmanagedPathKind::Other
            };
            Ok(Some(kind))
        }
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(Error::io(target, error)),
    }
}
