//! Placeholder frontend — the real GTK4/libadwaita shell lands once the build host
//! provides GTK4 + libadwaita dev libraries (docs/04-open-decisions.md D1/D3/D4,
//! docs/03-domain-notes.md "Dev environment"). Until then this stub keeps the
//! workspace green everywhere (including sandboxes without a C toolchain).

fn main() {
    eprintln!(
        "ams2-tools-gui: placeholder build.\n\
         The GTK4/libadwaita frontend requires gtk4 + libadwaita dev libraries\n\
         on the build host (Fedora: sudo dnf install gtk4-devel libadwaita-devel)."
    );
}
