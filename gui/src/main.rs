//! GTK4/libadwaita frontend for ams2-tools.
//!
//! Thin mod-manager-style shell over `core::Session` (D1/D3/D9/D10). All
//! ReShade install/uninstall/status logic stays in `core`; preset rows in the
//! list are presentation-only placeholders until preset management lands there.

mod app;
mod model;

use libadwaita::glib;

fn main() -> glib::ExitCode {
    app::run()
}
