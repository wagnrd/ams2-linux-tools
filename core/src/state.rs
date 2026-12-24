//! Persistent operation state (`state.json`).
//!
//! Every mutation of a game directory is recorded here so it can be audited and
//! undone (invariants P1/P2). The file is deliberately human-readable JSON, lives
//! in the user's XDG state directory (P3), is written atomically, and refuses to
//! load if corrupt or written by a newer schema version — we never guess about
//! state.
//!
//! On disk the fresh-install state looks like this:
//!
//! ```json
//! {
//!   "version": 1,
//!   "installations": [
//!     {
//!       "game_root": "/home/user/.local/share/Steam/steamapps/common/Automobilista 2",
//!       "reshade": { ... }
//!     }
//!   ],
//!   "history": [ ... ]
//! }
//! ```
//!
//! `history` is an append-only audit log; each entry captures which relative
//! paths changed and their SHA-256 before/after, sufficient to reconstruct
//! what an operation did (P1).

use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::{Error, Result};
use crate::json::{self, Json};

/// Schema version written to and accepted from `state.json`.
pub const STATE_VERSION: i64 = 1;
/// File name of the persistent state file.
pub const STATE_FILE_NAME: &str = "state.json";

/// Role of a file managed by ams2-tools inside a game directory.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ManagedRole {
    /// ReShade proxy DLL (`dxgi.dll`).
    ProxyDll,
    /// Seed `ReShade.ini` created by us because none existed.
    Config,
    /// Optional native HLSL compiler (`d3dcompiler_47.dll`).
    HlslCompiler,
}

impl ManagedRole {
    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            ManagedRole::ProxyDll => "proxy_dll",
            ManagedRole::Config => "config",
            ManagedRole::HlslCompiler => "hlsl_compiler",
        }
    }

    fn from_str(text: &str) -> Result<Self> {
        match text {
            "proxy_dll" => Ok(ManagedRole::ProxyDll),
            "config" => Ok(ManagedRole::Config),
            "hlsl_compiler" => Ok(ManagedRole::HlslCompiler),
            other => Err(Error::State(format!("unknown managed-file role {other:?}"))),
        }
    }
}

/// A file installed into a game directory, recorded with its install-time hash.
///
/// Uninstall only removes the file if its current hash still equals [`Self::sha256`]
/// (P1: user modifications are never deleted).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ManagedFile {
    /// Path relative to the game root, `/`-separated.
    pub path: String,
    pub sha256: String,
    pub role: ManagedRole,
}

/// State for one ReShade installation inside one game directory.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReshadeInstallation {
    /// Name of the proxy DLL in the game root.
    pub proxy_dll: String,
    /// SHA-256 of the ReShade DLL that was installed.
    pub payload_sha256: String,
    /// Human-readable origin of the payload (file name, or `archive#entry`).
    pub payload_source: String,
    pub files: Vec<ManagedFile>,
    /// Directories (relative paths) that we created and may remove when empty.
    pub directories: Vec<String>,
}

/// Per-game record (extensible: future mod-manager state joins `reshade` here).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Installation {
    /// Canonical absolute path of the game root as a UTF-8 string.
    pub game_root: String,
    pub reshade: Option<ReshadeInstallation>,
}

/// One file change recorded in the audit log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryChange {
    pub path: String,
    /// `created`, `replaced`, `removed`, `kept_modified`, `skipped_existing`.
    pub kind: String,
    pub before_sha256: Option<String>,
    pub after_sha256: Option<String>,
}

impl HistoryChange {
    /// Build a record entry from concrete before/after values.
    #[must_use]
    pub fn new(
        path: impl Into<String>,
        kind: impl Into<String>,
        before_sha256: Option<String>,
        after_sha256: Option<String>,
    ) -> Self {
        HistoryChange {
            path: path.into(),
            kind: kind.into(),
            before_sha256,
            after_sha256,
        }
    }
}

/// One mutating operation in the audit log (P1: reconstructable log entry).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    pub timestamp_unix: i64,
    /// `install` or `uninstall`.
    pub action: String,
    pub game_root: String,
    pub files: Vec<HistoryChange>,
    pub directories_removed: Vec<String>,
    pub directories_kept: Vec<String>,
}

/// Persistent state document handle.
///
/// Keeping the loaded state in memory makes multi-step operations atomic in the
/// process: callers mutate the in-memory copy and call [`StateStore::save`],
/// which writes the whole document via an atomic rename.
#[derive(Debug, Clone)]
pub struct StateStore {
    path: PathBuf,
    installations: Vec<Installation>,
    history: Vec<HistoryEntry>,
}

impl StateStore {
    /// Open the state file at `path`, or start from empty state if it is absent.
    pub fn open(path: impl Into<PathBuf>) -> Result<Self> {
        let path = path.into();
        match fs::read_to_string(&path) {
            Ok(text) => {
                let (installations, history) = parse_document(&text, &path)?;
                Ok(StateStore {
                    path,
                    installations,
                    history,
                })
            }
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(StateStore {
                path,
                installations: Vec::new(),
                history: Vec::new(),
            }),
            Err(e) => Err(Error::io(&path, e)),
        }
    }

    /// Open the state file in the user's XDG state directory.
    ///
    /// Uses `$XDG_STATE_HOME/ams2-tools/state.json` when `XDG_STATE_HOME` is set
    /// to an absolute path, otherwise `$HOME/.local/state/ams2-tools/state.json`.
    pub fn open_default() -> Result<Self> {
        let home = std::env::var_os("HOME")
            .filter(|h| !h.is_empty())
            .map(PathBuf::from)
            .ok_or_else(|| Error::State("HOME is not set; cannot locate state directory".into()))?;
        let xdg_state_home = std::env::var_os("XDG_STATE_HOME").map(PathBuf::from);
        Self::open(default_path_for(&home, xdg_state_home.as_deref()))
    }

    /// Path of the file this store reads and writes.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// All recorded per-game installations.
    #[must_use]
    pub fn installations(&self) -> &[Installation] {
        &self.installations
    }

    /// All recorded audit-log entries, oldest first.
    #[must_use]
    pub fn history(&self) -> &[HistoryEntry] {
        &self.history
    }

    /// Look up the installation record whose `game_root` equals `game_root`.
    #[must_use]
    pub fn installation(&self, game_root: &str) -> Option<&Installation> {
        self.installations
            .iter()
            .find(|entry| entry.game_root == game_root)
    }

    /// Insert or replace the ReShade record for `game_root`.
    pub(crate) fn set_reshade(&mut self, game_root: &str, reshade: ReshadeInstallation) {
        if let Some(entry) = self
            .installations
            .iter_mut()
            .find(|entry| entry.game_root == game_root)
        {
            entry.reshade = Some(reshade);
        } else {
            self.installations.push(Installation {
                game_root: game_root.to_string(),
                reshade: Some(reshade),
            });
        }
    }

    /// Remove the ReShade record for `game_root` (dropping an empty game entry).
    pub(crate) fn clear_reshade(&mut self, game_root: &str) {
        if let Some(entry) = self
            .installations
            .iter_mut()
            .find(|entry| entry.game_root == game_root)
        {
            entry.reshade = None;
        }
        // `Installation` has no other payload yet; keep the list free of empty
        // shells so the file stays clean.
        self.installations.retain(|entry| entry.reshade.is_some());
    }

    /// Append an audit-log entry.
    pub(crate) fn push_history(&mut self, entry: HistoryEntry) {
        self.history.push(entry);
    }

    /// Persist the whole state document atomically (temp file + rename).
    pub fn save(&self) -> Result<()> {
        let document = Json::object(vec![
            ("version", Json::Int(STATE_VERSION)),
            (
                "installations",
                Json::Array(
                    self.installations
                        .iter()
                        .map(installation_to_json)
                        .collect(),
                ),
            ),
            (
                "history",
                Json::Array(self.history.iter().map(history_to_json).collect()),
            ),
        ]);
        write_atomic(&self.path, document.to_pretty().as_bytes())
    }
}

/// Default state-file path for a home directory and optional `XDG_STATE_HOME`.
#[must_use]
pub fn default_path_for(home: &Path, xdg_state_home: Option<&Path>) -> PathBuf {
    let base = match xdg_state_home {
        Some(dir) if dir.is_absolute() => dir.to_path_buf(),
        _ => home.join(".local/state"),
    };
    base.join("ams2-tools").join(STATE_FILE_NAME)
}

/// Current UNIX timestamp in seconds (audit-log timestamps).
pub(crate) fn now_unix() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// Whether `path` is a safe relative path: non-empty, `/`-separated, no `.`/`..`,
/// no backslashes, no NUL bytes.
#[must_use]
pub fn is_safe_relative_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && !path.contains('\\')
        && !path.contains('\0')
        && path
            .split('/')
            .all(|component| !component.is_empty() && component != "." && component != "..")
}

/// Write `bytes` to `path` atomically: create a unique temp file beside the
/// target, flush it, then rename over the target. Parent directories are created
/// as needed.
pub(crate) fn write_atomic(path: &Path, bytes: &[u8]) -> Result<()> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent).map_err(|e| Error::io(parent, e))?;
    }
    let file_name = path
        .file_name()
        .ok_or_else(|| Error::State(format!("path {} has no file name", path.display())))?
        .to_string_lossy()
        .into_owned();
    let pid = std::process::id();

    let mut temp_path = None;
    for attempt in 0..100u32 {
        let candidate = path.with_file_name(format!(".{file_name}.tmp-{pid}-{attempt}"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&candidate)
        {
            Ok(mut file) => {
                let write_result = file.write_all(bytes).and_then(|()| file.sync_all());
                drop(file);
                if let Err(e) = write_result {
                    let _ = fs::remove_file(&candidate);
                    return Err(Error::io(&candidate, e));
                }
                temp_path = Some(candidate);
                break;
            }
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {}
            Err(e) => return Err(Error::io(&candidate, e)),
        }
    }
    let temp_path = temp_path.ok_or_else(|| {
        Error::State(format!(
            "could not allocate a temp file next to {}",
            path.display()
        ))
    })?;
    if let Err(e) = fs::rename(&temp_path, path) {
        let _ = fs::remove_file(&temp_path);
        return Err(Error::io(path, e));
    }
    Ok(())
}

fn installation_to_json(installation: &Installation) -> Json {
    let reshade = match &installation.reshade {
        None => Json::Null,
        Some(r) => Json::object(vec![
            ("proxy_dll", Json::Str(r.proxy_dll.clone())),
            ("payload_sha256", Json::Str(r.payload_sha256.clone())),
            ("payload_source", Json::Str(r.payload_source.clone())),
            (
                "files",
                Json::Array(
                    r.files
                        .iter()
                        .map(|f| {
                            Json::object(vec![
                                ("path", Json::Str(f.path.clone())),
                                ("sha256", Json::Str(f.sha256.clone())),
                                ("role", Json::Str(f.role.as_str().to_string())),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "directories",
                Json::Array(r.directories.iter().map(|d| Json::Str(d.clone())).collect()),
            ),
        ]),
    };
    Json::object(vec![
        ("game_root", Json::Str(installation.game_root.clone())),
        ("reshade", reshade),
    ])
}

fn history_to_json(entry: &HistoryEntry) -> Json {
    let opt_str = |value: &Option<String>| match value {
        Some(s) => Json::Str(s.clone()),
        None => Json::Null,
    };
    Json::object(vec![
        ("timestamp_unix", Json::Int(entry.timestamp_unix)),
        ("action", Json::Str(entry.action.clone())),
        ("game_root", Json::Str(entry.game_root.clone())),
        (
            "files",
            Json::Array(
                entry
                    .files
                    .iter()
                    .map(|change| {
                        Json::object(vec![
                            ("path", Json::Str(change.path.clone())),
                            ("kind", Json::Str(change.kind.clone())),
                            ("before_sha256", opt_str(&change.before_sha256)),
                            ("after_sha256", opt_str(&change.after_sha256)),
                        ])
                    })
                    .collect(),
            ),
        ),
        (
            "directories_removed",
            Json::Array(
                entry
                    .directories_removed
                    .iter()
                    .map(|d| Json::Str(d.clone()))
                    .collect(),
            ),
        ),
        (
            "directories_kept",
            Json::Array(
                entry
                    .directories_kept
                    .iter()
                    .map(|d| Json::Str(d.clone()))
                    .collect(),
            ),
        ),
    ])
}

fn parse_document(text: &str, path: &Path) -> Result<(Vec<Installation>, Vec<HistoryEntry>)> {
    let value = json::parse(text)
        .map_err(|e| Error::State(format!("cannot parse {}: {e}", path.display())))?;
    let version = value
        .get("version")
        .and_then(Json::as_i64)
        .ok_or_else(|| Error::State(format!("{}: missing version", path.display())))?;
    if version != STATE_VERSION {
        return Err(Error::State(format!(
            "{}: unsupported state version {version} (expected {STATE_VERSION})",
            path.display()
        )));
    }
    let installations = value
        .get("installations")
        .and_then(Json::as_array)
        .ok_or_else(|| Error::State(format!("{}: missing installations array", path.display())))?
        .iter()
        .map(parse_installation)
        .collect::<Result<Vec<_>>>()?;
    let history = value
        .get("history")
        .and_then(Json::as_array)
        .ok_or_else(|| Error::State(format!("{}: missing history array", path.display())))?
        .iter()
        .map(parse_history)
        .collect::<Result<Vec<_>>>()?;
    Ok((installations, history))
}

fn req_str<'a>(value: &'a Json, key: &str, context: &str) -> Result<&'a str> {
    value
        .get(key)
        .and_then(Json::as_str)
        .ok_or_else(|| Error::State(format!("{context}: missing string field {key:?}")))
}

fn req_array<'a>(value: &'a Json, key: &str, context: &str) -> Result<&'a [Json]> {
    value
        .get(key)
        .and_then(Json::as_array)
        .ok_or_else(|| Error::State(format!("{context}: missing array field {key:?}")))
}

fn parse_installation(value: &Json) -> Result<Installation> {
    let game_root = req_str(value, "game_root", "installation")?;
    if game_root.is_empty() {
        return Err(Error::State("installation: empty game_root".into()));
    }
    let reshade = match value.get("reshade") {
        Some(Json::Null) | None => None,
        Some(obj) => Some(parse_reshade(obj, game_root)?),
    };
    Ok(Installation {
        game_root: game_root.to_string(),
        reshade,
    })
}

fn parse_reshade(value: &Json, game_root: &str) -> Result<ReshadeInstallation> {
    let context = format!("installation {game_root:?} reshade");
    let proxy_dll = req_str(value, "proxy_dll", &context)?;
    if !is_safe_relative_path(proxy_dll) || proxy_dll.contains('/') {
        return Err(Error::State(format!(
            "{context}: unsafe proxy_dll {proxy_dll:?}"
        )));
    }
    let payload_sha256 = req_str(value, "payload_sha256", &context)?.to_string();
    let payload_source = req_str(value, "payload_source", &context)?.to_string();
    let files = req_array(value, "files", &context)?
        .iter()
        .map(|item| {
            let path = req_str(item, "path", &context)?;
            if !is_safe_relative_path(path) {
                return Err(Error::State(format!(
                    "{context}: unsafe relative path {path:?}"
                )));
            }
            let sha256 = req_str(item, "sha256", &context)?.to_string();
            let role = ManagedRole::from_str(req_str(item, "role", &context)?)?;
            Ok(ManagedFile {
                path: path.to_string(),
                sha256,
                role,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let directories = req_array(value, "directories", &context)?
        .iter()
        .map(|item| {
            let dir = item.as_str().ok_or_else(|| {
                Error::State(format!("{context}: directory entry is not a string"))
            })?;
            if !is_safe_relative_path(dir) {
                return Err(Error::State(format!(
                    "{context}: unsafe relative directory {dir:?}"
                )));
            }
            Ok(dir.to_string())
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(ReshadeInstallation {
        proxy_dll: proxy_dll.to_string(),
        payload_sha256,
        payload_source,
        files,
        directories,
    })
}

fn parse_history(value: &Json) -> Result<HistoryEntry> {
    let timestamp_unix = value
        .get("timestamp_unix")
        .and_then(Json::as_i64)
        .ok_or_else(|| Error::State("history entry: missing timestamp_unix".into()))?;
    let context = "history entry";
    let action = req_str(value, "action", context)?.to_string();
    let game_root = req_str(value, "game_root", context)?.to_string();
    let files = req_array(value, "files", context)?
        .iter()
        .map(|item| {
            let path = req_str(item, "path", context)?;
            if !is_safe_relative_path(path) {
                return Err(Error::State(format!(
                    "{context}: unsafe relative path {path:?}"
                )));
            }
            let kind = req_str(item, "kind", context)?.to_string();
            let opt_hash = |key: &str| -> Result<Option<String>> {
                match item.get(key) {
                    None | Some(Json::Null) => Ok(None),
                    Some(Json::Str(s)) => Ok(Some(s.clone())),
                    Some(_) => Err(Error::State(format!(
                        "{context}: {key} must be a string or null"
                    ))),
                }
            };
            Ok(HistoryChange {
                path: path.to_string(),
                kind,
                before_sha256: opt_hash("before_sha256")?,
                after_sha256: opt_hash("after_sha256")?,
            })
        })
        .collect::<Result<Vec<_>>>()?;
    let string_array = |key: &str| -> Result<Vec<String>> {
        req_array(value, key, context)?
            .iter()
            .map(|item| {
                let text = item.as_str().ok_or_else(|| {
                    Error::State(format!("{context}: {key} entry is not a string"))
                })?;
                if !is_safe_relative_path(text) {
                    return Err(Error::State(format!(
                        "{context}: unsafe relative directory {text:?}"
                    )));
                }
                Ok(text.to_string())
            })
            .collect()
    };
    Ok(HistoryEntry {
        timestamp_unix,
        action,
        game_root,
        files,
        directories_removed: string_array("directories_removed")?,
        directories_kept: string_array("directories_kept")?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("ams2-tools-state-{}-{}", std::process::id(), name));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn default_path_respects_xdg_state_home_only_when_absolute() {
        let home = Path::new("/home/user");
        assert_eq!(
            default_path_for(home, Some(Path::new("/var/state"))),
            PathBuf::from("/var/state/ams2-tools/state.json")
        );
        assert_eq!(
            default_path_for(home, Some(Path::new("relative/state"))),
            PathBuf::from("/home/user/.local/state/ams2-tools/state.json")
        );
        assert_eq!(
            default_path_for(home, None),
            PathBuf::from("/home/user/.local/state/ams2-tools/state.json")
        );
    }

    #[test]
    fn roundtrips_installations_and_history() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("nested/state.json");

        let mut store = StateStore::open(&path).unwrap();
        assert!(store.installations().is_empty());
        assert!(store.history().is_empty());

        store.set_reshade(
            "/games/AMS2",
            ReshadeInstallation {
                proxy_dll: "dxgi.dll".into(),
                payload_sha256: "abc".into(),
                payload_source: "ReShade_Setup_6.9.1.exe#ReShade64.dll".into(),
                files: vec![ManagedFile {
                    path: "dxgi.dll".into(),
                    sha256: "abc".into(),
                    role: ManagedRole::ProxyDll,
                }],
                directories: vec!["reshade-shaders/Shaders".into()],
            },
        );
        store.push_history(HistoryEntry {
            timestamp_unix: 42,
            action: "install".into(),
            game_root: "/games/AMS2".into(),
            files: vec![HistoryChange::new(
                "dxgi.dll",
                "created",
                None,
                Some("abc".into()),
            )],
            directories_removed: vec![],
            directories_kept: vec!["textures".into()],
        });
        store.save().unwrap();

        let reopened = StateStore::open(&path).unwrap();
        assert_eq!(reopened.installations().len(), 1);
        assert_eq!(
            reopened.installation("/games/AMS2").unwrap().reshade,
            Some(ReshadeInstallation {
                proxy_dll: "dxgi.dll".into(),
                payload_sha256: "abc".into(),
                payload_source: "ReShade_Setup_6.9.1.exe#ReShade64.dll".into(),
                files: vec![ManagedFile {
                    path: "dxgi.dll".into(),
                    sha256: "abc".into(),
                    role: ManagedRole::ProxyDll,
                }],
                directories: vec!["reshade-shaders/Shaders".into()],
            })
        );
        assert_eq!(reopened.history(), store.history());

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_corrupt_or_unsupported_state() {
        let dir = temp_dir("corrupt");
        let path = dir.join("state.json");

        for bad in [
            "{not json",
            "[]",
            r#"{"version": 2, "installations": [], "history": []}"#,
            r#"{"version": 1, "installations": "nope", "history": []}"#,
            r#"{"version": 1, "installations": [], "history": []} trailing"#,
        ] {
            fs::write(&path, bad).unwrap();
            let err = StateStore::open(&path).unwrap_err();
            assert!(matches!(err, Error::State(_)), "for {bad:?}: {err:?}");
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_unsafe_paths_in_state() {
        let dir = temp_dir("unsafe");
        let path = dir.join("state.json");
        fs::write(
            &path,
            r#"{
  "version": 1,
  "installations": [
    {
      "game_root": "/games/AMS2",
      "reshade": {
        "proxy_dll": "dxgi.dll",
        "payload_sha256": "x",
        "payload_source": "x",
        "files": [{"path": "../escape.dll", "sha256": "x", "role": "proxy_dll"}],
        "directories": []
      }
    }
  ],
  "history": []
}"#,
        )
        .unwrap();
        assert!(matches!(
            StateStore::open(&path).unwrap_err(),
            Error::State(_)
        ));
        assert!(is_safe_relative_path("dxgi.dll"));
        assert!(is_safe_relative_path("reshade-shaders/Shaders"));
        for unsafe_path in ["", "/abs", "../up", "a/../b", "a\\b", "a//b", "a/"] {
            assert!(!is_safe_relative_path(unsafe_path), "{unsafe_path:?}");
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn clear_reshade_drops_empty_installation() {
        let mut store = StateStore::open("/nonexistent/state.json").unwrap();
        store.set_reshade(
            "/games/AMS2",
            ReshadeInstallation {
                proxy_dll: "dxgi.dll".into(),
                payload_sha256: "a".into(),
                payload_source: "s".into(),
                files: vec![],
                directories: vec![],
            },
        );
        store.clear_reshade("/games/AMS2");
        assert!(store.installs_empty_for_test());
    }

    impl StateStore {
        fn installs_empty_for_test(&self) -> bool {
            self.installations().is_empty()
        }
    }
}
