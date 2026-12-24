//! Domain logic for ams2-tools.
//!
//! Every safety-critical behavior (invariants P1–P5, see `docs/02-invariants.md`)
//! lives in this crate and is unit-tested here against fake prefix fixtures.
//! This crate must never gain a GUI dependency (`docs/01-project-structure.md`, D3).

/// Placeholder proving the workspace, toolchain, and test harness work end to end.
///
/// Replaced by real domain modules as Phase 2 lands (see `docs/00-vision.md`).
#[must_use]
pub fn workspace_ok() -> bool {
    true
}

#[cfg(test)]
mod tests {
    #[test]
    fn harness_works() {
        assert!(super::workspace_ok());
    }
}
