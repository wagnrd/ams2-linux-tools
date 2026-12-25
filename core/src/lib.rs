//! Domain logic for ams2-tools.
//!
//! Every safety-critical behavior (invariants P1–P6, see `docs/02-invariants.md`)
//! lives in this crate and is unit-tested here against fake prefix fixtures.
//! This crate must never gain a GUI dependency (`docs/01-project-structure.md`, D3).

pub mod archive;
pub mod error;
pub mod game;
pub mod json;
pub mod pe;
pub mod reshade;
pub mod session;
pub mod sha256;
pub mod state;
pub mod steam;
pub mod vdf;

pub use error::{Error, Result};
pub use game::{AMS2_APP_ID, Ams2Install, locate};
pub use session::{InstallProgress, Session};
pub use state::{Installation, ManagedFile, ManagedRole, ReshadeInstallation, StateStore};
