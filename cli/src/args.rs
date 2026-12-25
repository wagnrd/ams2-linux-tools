//! Hand-written CLI argument parser (no third-party dependency; D6/D9).
//!
//! Parsing is presentation only: it turns command-line arguments into a
//! [`Command`] and never touches the filesystem, game directories, or state.

use std::ffi::{OsStr, OsString};
use std::fmt;
use std::path::PathBuf;

/// Help page to render for `--help`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelpTopic {
    General,
    Locate,
    Reshade,
    ReshadeStatus,
    ReshadeInstall,
    ReshadeUninstall,
}

/// Parsed command ready to execute.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Command {
    Help(HelpTopic),
    Version,
    Locate,
    ReshadeStatus,
    ReshadeInstall {
        payload: Option<PathBuf>,
        hlsl_compiler: Option<PathBuf>,
    },
    ReshadeUninstall,
}

/// Usage error (exit code 2 in `main`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    message: String,
}

impl ParseError {
    fn new(message: impl Into<String>) -> Self {
        ParseError {
            message: message.into(),
        }
    }
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for ParseError {}

/// Parse arguments after the program name.
pub fn parse<I, S>(args: I) -> Result<Command, ParseError>
where
    I: IntoIterator<Item = S>,
    S: Into<OsString>,
{
    let mut args: Vec<OsString> = args.into_iter().map(Into::into).collect();
    if args.is_empty() {
        return Err(ParseError::new(
            "missing command (run `ams2-tools --help` for usage)",
        ));
    }
    let first = args.remove(0);
    match first.to_str() {
        Some("-h" | "--help") => {
            if args.is_empty() {
                Ok(Command::Help(HelpTopic::General))
            } else {
                Err(unexpected_argument(&args[0]))
            }
        }
        Some("-V" | "--version") => {
            if args.is_empty() {
                Ok(Command::Version)
            } else {
                Err(unexpected_argument(&args[0]))
            }
        }
        Some("locate") => parse_no_arg_or_help(args, Command::Locate, HelpTopic::Locate),
        Some("reshade") => parse_reshade(args),
        Some(other) => Err(ParseError::new(format!("unknown command `{other}`"))),
        None => Err(ParseError::new("command is not valid UTF-8")),
    }
}

fn parse_no_arg_or_help(
    args: Vec<OsString>,
    command: Command,
    topic: HelpTopic,
) -> Result<Command, ParseError> {
    match args.as_slice() {
        [] => Ok(command),
        [arg] if is_help_flag(arg) => Ok(Command::Help(topic)),
        [arg, ..] => Err(unexpected_argument(arg)),
    }
}

fn parse_reshade(mut args: Vec<OsString>) -> Result<Command, ParseError> {
    if args.is_empty() {
        return Err(ParseError::new(
            "missing reshade subcommand (expected `status`, `install`, or `uninstall`)",
        ));
    }
    let subcommand = args.remove(0);
    match subcommand.to_str() {
        Some("-h" | "--help") => {
            if args.is_empty() {
                Ok(Command::Help(HelpTopic::Reshade))
            } else {
                Err(unexpected_argument(&args[0]))
            }
        }
        Some("status") => {
            parse_no_arg_or_help(args, Command::ReshadeStatus, HelpTopic::ReshadeStatus)
        }
        Some("install") => parse_install(args),
        Some("uninstall") => {
            parse_no_arg_or_help(args, Command::ReshadeUninstall, HelpTopic::ReshadeUninstall)
        }
        Some(other) => Err(ParseError::new(format!(
            "unknown reshade subcommand `{other}`"
        ))),
        None => Err(ParseError::new("reshade subcommand is not valid UTF-8")),
    }
}

fn parse_install(args: Vec<OsString>) -> Result<Command, ParseError> {
    let mut payload: Option<PathBuf> = None;
    let mut hlsl_compiler: Option<PathBuf> = None;
    let mut iter = args.into_iter();

    while let Some(arg) = iter.next() {
        let Some(text) = arg.to_str() else {
            return Err(ParseError::new(
                "unexpected non-UTF-8 argument (paths belong after `--payload` or `--hlsl-compiler`)",
            ));
        };
        match text {
            "-h" | "--help" => return Ok(Command::Help(HelpTopic::ReshadeInstall)),
            "--payload" => {
                if payload.is_some() {
                    return Err(ParseError::new(
                        "option `--payload` was specified more than once",
                    ));
                }
                let value = iter
                    .next()
                    .ok_or_else(|| ParseError::new("option `--payload` requires a path"))?;
                payload = Some(PathBuf::from(value));
            }
            "--hlsl-compiler" => {
                if hlsl_compiler.is_some() {
                    return Err(ParseError::new(
                        "option `--hlsl-compiler` was specified more than once",
                    ));
                }
                let value = iter
                    .next()
                    .ok_or_else(|| ParseError::new("option `--hlsl-compiler` requires a path"))?;
                hlsl_compiler = Some(PathBuf::from(value));
            }
            _ if let Some(value) = text.strip_prefix("--payload=") => {
                if payload.is_some() {
                    return Err(ParseError::new(
                        "option `--payload` was specified more than once",
                    ));
                }
                if value.is_empty() {
                    return Err(ParseError::new("option `--payload=` requires a path"));
                }
                payload = Some(PathBuf::from(value));
            }
            _ if let Some(value) = text.strip_prefix("--hlsl-compiler=") => {
                if hlsl_compiler.is_some() {
                    return Err(ParseError::new(
                        "option `--hlsl-compiler` was specified more than once",
                    ));
                }
                if value.is_empty() {
                    return Err(ParseError::new("option `--hlsl-compiler=` requires a path"));
                }
                hlsl_compiler = Some(PathBuf::from(value));
            }
            _ if text.starts_with('-') => {
                return Err(ParseError::new(format!("unknown option `{text}`")));
            }
            _ => return Err(ParseError::new(format!("unexpected argument `{text}`"))),
        }
    }

    Ok(Command::ReshadeInstall {
        payload,
        hlsl_compiler,
    })
}

fn is_help_flag(arg: &OsStr) -> bool {
    matches!(arg.to_str(), Some("-h" | "--help"))
}

fn unexpected_argument(arg: &OsStr) -> ParseError {
    ParseError::new(format!("unexpected argument `{}`", arg.to_string_lossy()))
}

const HELP_GENERAL: &str = r#"ams2-tools — safe ReShade installer for Automobilista 2 on Linux

USAGE:
    ams2-tools <COMMAND>

COMMANDS:
    locate                                           Show located AMS2 installation and state path
    reshade status                                   Show ReShade status and managed-file health
    reshade install [--payload <PATH>] [--hlsl-compiler <PATH>]
                                                     Install or update ReShade (downloads pinned release if no payload)
    reshade uninstall                                Remove ReShade files managed by ams2-tools
    --help, -h                                       Show this help
    --version, -V                                    Show version

Run `ams2-tools <COMMAND> --help` for command-specific details.
"#;

const HELP_LOCATE: &str = r#"USAGE:
    ams2-tools locate

Locates Automobilista 2 through Steam libraries and prints the game root,
executable and architecture, Steam library roots, Proton prefix (if present),
and the state-file path.
"#;

const HELP_RESHADE: &str = r#"USAGE:
    ams2-tools reshade <SUBCOMMAND>

SUBCOMMANDS:
    status      Show installation status, managed-file health and target-occupancy details
    install     Install or update ReShade from a local payload or the pinned download
    uninstall   Remove ReShade files and empty directories managed by ams2-tools
"#;

const HELP_RESHADE_STATUS: &str = r#"USAGE:
    ams2-tools reshade status

Read-only view: prints the recorded installation, payload hash/source, health
of each managed file (intact/modified/missing/not_regular_file), shader
directory state, and unmanaged paths occupying target locations.
"#;

const HELP_RESHADE_INSTALL: &str = r#"USAGE:
    ams2-tools reshade install [--payload <PATH>] [--hlsl-compiler <PATH>]

OPTIONS:
    --payload <PATH>        ReShade setup executable or standalone ReShade DLL;
                            if omitted, ReShade 6.9.1 is downloaded from
                            https://reshade.me/downloads/ReShade_Setup_6.9.1.exe
                            and verified by SHA-256 (no download when supplied)
    --hlsl-compiler <PATH>  Optional user-supplied d3dcompiler_47.dll (never downloaded)
    --help, -h              Show this help

Without --payload, the pinned ReShade setup (BSD-3-Clause-style license) is
downloaded into memory and used only if its SHA-256 matches. Supplying
--payload skips all network access. Existing unmanaged files at target paths
are reported as conflicts and never overwritten. Re-running with the same
payload is an idempotent no-op.
"#;

const HELP_RESHADE_UNINSTALL: &str = r#"USAGE:
    ams2-tools reshade uninstall

Removes only intact files and empty directories recorded as managed by
ams2-tools; modified files and user directories are preserved and reported.
Re-running when no installation is recorded is a successful no-op.
"#;

/// Human-readable help text for a topic.
#[must_use]
pub fn help_text(topic: HelpTopic) -> &'static str {
    match topic {
        HelpTopic::General => HELP_GENERAL,
        HelpTopic::Locate => HELP_LOCATE,
        HelpTopic::Reshade => HELP_RESHADE,
        HelpTopic::ReshadeStatus => HELP_RESHADE_STATUS,
        HelpTopic::ReshadeInstall => HELP_RESHADE_INSTALL,
        HelpTopic::ReshadeUninstall => HELP_RESHADE_UNINSTALL,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_str(args: &[&str]) -> Result<Command, ParseError> {
        parse(args.iter().copied())
    }

    #[test]
    fn parses_help_and_version() {
        assert_eq!(
            parse_str(&["--help"]),
            Ok(Command::Help(HelpTopic::General))
        );
        assert_eq!(parse_str(&["-h"]), Ok(Command::Help(HelpTopic::General)));
        assert_eq!(parse_str(&["--version"]), Ok(Command::Version));
        assert_eq!(parse_str(&["-V"]), Ok(Command::Version));
    }

    #[test]
    fn parses_locate_and_reshade_commands() {
        assert_eq!(parse_str(&["locate"]), Ok(Command::Locate));
        assert_eq!(
            parse_str(&["reshade", "status"]),
            Ok(Command::ReshadeStatus)
        );
        assert_eq!(
            parse_str(&["reshade", "uninstall"]),
            Ok(Command::ReshadeUninstall)
        );
    }

    #[test]
    fn parses_install_payloads_and_optional_compiler() {
        assert_eq!(
            parse_str(&["reshade", "install", "--payload", "ReShade_Setup.exe"]),
            Ok(Command::ReshadeInstall {
                payload: Some(PathBuf::from("ReShade_Setup.exe")),
                hlsl_compiler: None,
            })
        );
        assert_eq!(
            parse_str(&[
                "reshade",
                "install",
                "--hlsl-compiler",
                "d3dcompiler_47.dll",
                "--payload=R64.dll",
            ]),
            Ok(Command::ReshadeInstall {
                payload: Some(PathBuf::from("R64.dll")),
                hlsl_compiler: Some(PathBuf::from("d3dcompiler_47.dll")),
            })
        );
        assert_eq!(
            parse_str(&["reshade", "install"]),
            Ok(Command::ReshadeInstall {
                payload: None,
                hlsl_compiler: None,
            })
        );
        assert_eq!(
            parse_str(&[
                "reshade",
                "install",
                "--hlsl-compiler",
                "d3dcompiler_47.dll"
            ]),
            Ok(Command::ReshadeInstall {
                payload: None,
                hlsl_compiler: Some(PathBuf::from("d3dcompiler_47.dll")),
            })
        );
        assert_eq!(
            parse_str(&["reshade", "install", "--payload="]),
            Err(ParseError::new("option `--payload=` requires a path"))
        );
    }

    #[test]
    fn parses_command_specific_help() {
        assert_eq!(
            parse_str(&["locate", "--help"]),
            Ok(Command::Help(HelpTopic::Locate))
        );
        assert_eq!(
            parse_str(&["reshade", "--help"]),
            Ok(Command::Help(HelpTopic::Reshade))
        );
        assert_eq!(
            parse_str(&["reshade", "status", "-h"]),
            Ok(Command::Help(HelpTopic::ReshadeStatus))
        );
        assert_eq!(
            parse_str(&["reshade", "install", "--help"]),
            Ok(Command::Help(HelpTopic::ReshadeInstall))
        );
        assert_eq!(
            parse_str(&["reshade", "uninstall", "--help"]),
            Ok(Command::Help(HelpTopic::ReshadeUninstall))
        );
    }

    #[test]
    fn reports_usage_errors() {
        for (args, needle) in [
            (vec![], "missing command"),
            (vec!["bogus"], "unknown command"),
            (vec!["locate", "extra"], "unexpected argument"),
            (vec!["reshade"], "missing reshade subcommand"),
            (vec!["reshade", "bogus"], "unknown reshade subcommand"),
            (vec!["reshade", "status", "extra"], "unexpected argument"),
            (vec!["reshade", "install", "--payload"], "requires a path"),
            (
                vec!["reshade", "install", "--payload", "a", "--payload", "b"],
                "more than once",
            ),
            (vec!["reshade", "install", "--bogus"], "unknown option"),
            (
                vec!["reshade", "install", "--payload", "a", "extra"],
                "unexpected argument",
            ),
        ] {
            let error = parse_str(&args).unwrap_err();
            assert!(
                error.to_string().contains(needle),
                "args {args:?}: expected {needle:?} in {error:?}"
            );
        }
    }

    #[test]
    fn help_text_covers_every_topic() {
        for topic in [
            HelpTopic::General,
            HelpTopic::Locate,
            HelpTopic::Reshade,
            HelpTopic::ReshadeStatus,
            HelpTopic::ReshadeInstall,
            HelpTopic::ReshadeUninstall,
        ] {
            assert!(help_text(topic).contains("USAGE:"));
        }
        assert!(help_text(HelpTopic::General).contains("reshade install"));
    }
}
