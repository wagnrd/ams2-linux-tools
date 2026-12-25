//! ReShade installer domain logic.
//!
//! - [`download`]: pinned, checksum-verified download of the ReShade setup
//!   executable when the caller supplies no local payload (D8).
//! - [`payload`]: load and validate ReShade/HLSL-compiler DLL payloads (pure Rust,
//!   no Wine needed; setup executables are PE stubs with an appended ZIP).
//! - [`config`]: generated `ReShade.ini` seed and shader-directory names.
//! - [`install`]: transactional install/uninstall respecting P1–P6.
//! - [`status`]: read-only comparison of recorded state with the game directory.
//!
//! A local payload path never touches [`download`] (P5): frontends call
//! [`download::fetch_pinned_setup`] path only when the user omits `--payload`.

pub mod config;
pub mod download;
pub mod install;
pub mod payload;
pub mod status;

pub use config::{DEFAULT_INI, RESHADE_INI_NAME, SHADER_DIR, SHADER_ROOT_DIR, TEXTURE_DIR};
pub use download::{
    DownloadProgress, MAX_SETUP_BYTES, RESHADE_LICENSE, RESHADE_SETUP_SHA256, RESHADE_SETUP_URL,
    RESHADE_VERSION, fetch_pinned_setup, fetch_pinned_setup_with_progress,
};
pub use install::{
    ChangeKind, FileChange, HLSL_COMPILER_NAME, InstallOutcome, PROXY_DLL_NAME, UninstallOutcome,
    install, uninstall,
};
pub use payload::DllPayload;
pub use status::{
    ManagedFileHealth, ManagedFileStatus, ReShadeStatus, ShaderDirectoryHealth,
    ShaderDirectoryStatus, UnmanagedPath, UnmanagedPathKind, inspect as inspect_status,
};
