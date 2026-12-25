//! Headless CLI frontend for ams2-tools.
//!
//! Thin wrapper over `core::Session` and presentation helpers (D9): argument
//! parsing, formatting and exit codes only — all safety-critical behavior
//! lives in `core` (invariants P1–P6).

mod args;
mod render;

use std::process::ExitCode;

use ams2_tools_core::{Error, Session};

use args::Command;

fn main() -> ExitCode {
    let command = match args::parse(std::env::args_os().skip(1)) {
        Ok(command) => command,
        Err(error) => {
            eprintln!("error: {error}");
            return ExitCode::from(2);
        }
    };

    match execute(command) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error}");
            ExitCode::from(1)
        }
    }
}

fn execute(command: Command) -> Result<(), Error> {
    match command {
        Command::Help(topic) => print!("{}", args::help_text(topic)),
        Command::Version => println!("ams2-tools {}", env!("CARGO_PKG_VERSION")),
        Command::Locate => {
            let session = Session::discover()?;
            print!("{}", render::locate(session.game(), session.state_path()));
        }
        Command::ReshadeStatus => {
            let session = Session::discover()?;
            let status = session.status()?;
            print!(
                "{}",
                render::status(&session.game().game_root, session.state_path(), &status)
            );
        }
        Command::ReshadeInstall {
            payload,
            hlsl_compiler,
        } => {
            let mut session = Session::discover()?;
            let outcome = match payload {
                Some(payload) => session.install_reshade(&payload, hlsl_compiler.as_deref())?,
                None => {
                    eprint!("{}", render::download_notice());
                    session.install_reshade_downloaded(hlsl_compiler.as_deref())?
                }
            };
            print!("{}", render::install(&session.game().game_root, &outcome));
        }
        Command::ReshadeUninstall => {
            let mut session = Session::discover()?;
            let outcome = session.uninstall_reshade()?;
            print!("{}", render::uninstall(&session.game().game_root, &outcome));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::args::ParseError;

    #[test]
    fn usage_error_formats_as_display_text() {
        let error: ParseError = args::parse(Vec::<String>::new()).unwrap_err();
        assert!(error.to_string().contains("missing command"));
    }
}
