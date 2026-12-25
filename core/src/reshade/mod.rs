//! ReShade installer domain logic.
//!
//! - [`payload`]: load and validate ReShade/HLSL-compiler DLL payloads (pure Rust,
//!   no Wine needed; setup executables are PE stubs with an appended ZIP).
//! - [`config`]: generated `ReShade.ini` seed and shader-directory names.
//! - [`install`]: transactional install/uninstall respecting P1–P6.
//! - [`status`]: read-only comparison of recorded state with the game directory.
//!
//! Payload acquisition (downloading ReShade) is deliberately outside this crate
//! (P5, decision D8): callers pass a path the user selected or downloaded.

pub mod config;
pub mod install;
pub mod payload;
pub mod status;

pub use config::{DEFAULT_INI, RESHADE_INI_NAME, SHADER_DIR, SHADER_ROOT_DIR, TEXTURE_DIR};
pub use install::{
    ChangeKind, FileChange, HLSL_COMPILER_NAME, InstallOutcome, PROXY_DLL_NAME, UninstallOutcome,
    install, uninstall,
};
pub use payload::DllPayload;
pub use status::{
    ManagedFileHealth, ManagedFileStatus, ReShadeStatus, ShaderDirectoryHealth,
    ShaderDirectoryStatus, UnmanagedPath, UnmanagedPathKind, inspect as inspect_status,
};
