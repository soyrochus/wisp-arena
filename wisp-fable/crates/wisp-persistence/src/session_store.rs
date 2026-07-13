//! Per-session persistence (tech spec §18.2–§18.3).
//!
//! `session.json` uses atomic replace; `messages.jsonl` and
//! `activity.jsonl` are append-only with flush-on-record. A partial
//! trailing record is ignored and reported (`WISP-QA-PERS-002`); damage to
//! one session never blocks others (`WISP-QA-PERS-001`).

use std::io::Write as _;
use std::path::PathBuf;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use wisp_domain::{
    ActivityEntry, Message, SessionId, SessionMeta, WispError, WispErrorKind, WorkspaceId,
};

use crate::atomic_write::{check_schema_version, read_json, write_json_atomic};
use crate::paths::DataDirs;
use crate::SCHEMA_VERSION;

/// Versioned wrapper for `session.json`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SessionFile {
    schema_version: u32,
    #[serde(flatten)]
    meta: SessionMeta,
}

/// Versioned JSONL record.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct JsonlRecord<T> {
    v: u32,
    #[serde(flatten)]
    body: T,
}

/// A session loaded from disk, with non-fatal problems reported.
#[derive(Debug, Clone)]
pub struct LoadedSession {
    pub meta: SessionMeta,
    pub messages: Vec<Message>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct SessionStore {
    dirs: DataDirs,
}

impl SessionStore {
    #[must_use]
    pub fn new(dirs: DataDirs) -> Self {
        Self { dirs }
    }

    fn session_file(&self, workspace: WorkspaceId, session: SessionId) -> PathBuf {
        self.dirs.session_dir(workspace, session).join("session.json")
    }

    fn messages_file(&self, workspace: WorkspaceId, session: SessionId) -> PathBuf {
        self.dirs.session_dir(workspace, session).join("messages.jsonl")
    }

    fn activity_file(&self, workspace: WorkspaceId, session: SessionId) -> PathBuf {
        self.dirs.session_dir(workspace, session).join("activity.jsonl")
    }

    /// Persist session metadata (atomic replace).
    pub fn save_meta(&self, workspace: WorkspaceId, meta: &SessionMeta) -> Result<(), WispError> {
        let file = SessionFile {
            schema_version: SCHEMA_VERSION,
            meta: meta.clone(),
        };
        write_json_atomic(&self.session_file(workspace, meta.id), &file)
    }

    /// List sessions of a workspace, isolating damaged ones
    /// (`WISP-QA-PERS-001`): a damaged session is reported in the second
    /// list, never hiding the healthy ones.
    pub fn list_sessions(
        &self,
        workspace: WorkspaceId,
    ) -> Result<(Vec<SessionMeta>, Vec<String>), WispError> {
        let dir = self.dirs.workspace_sessions_dir(workspace);
        let mut sessions = Vec::new();
        let mut damaged = Vec::new();
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok((sessions, damaged))
            }
            Err(_) => {
                return Err(WispError::new(
                    WispErrorKind::Persistence,
                    "The session storage folder could not be read",
                ))
            }
        };
        for entry in entries.flatten() {
            let session_json = entry.path().join("session.json");
            if !session_json.exists() {
                continue;
            }
            match read_json::<SessionFile>(&session_json) {
                Ok(Some(file)) => match check_schema_version(file.schema_version, "A session") {
                    Ok(()) => sessions.push(file.meta),
                    Err(e) => damaged.push(format!(
                        "Session in {}: {}",
                        entry.file_name().to_string_lossy(),
                        e.summary
                    )),
                },
                Ok(None) => {}
                Err(_) => damaged.push(format!(
                    "The session stored in '{}' is damaged and was skipped; its files were \
                     left in place.",
                    entry.file_name().to_string_lossy()
                )),
            }
        }
        // Recent activity first (`WISP-FR-SES-006`).
        sessions.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        Ok((sessions, damaged))
    }

    /// Load one session: metadata plus message history with torn-record
    /// recovery.
    pub fn load_session(
        &self,
        workspace: WorkspaceId,
        session: SessionId,
    ) -> Result<LoadedSession, WispError> {
        let file = read_json::<SessionFile>(&self.session_file(workspace, session))?
            .ok_or_else(|| {
                WispError::new(WispErrorKind::Persistence, "The session no longer exists")
            })?;
        check_schema_version(file.schema_version, "This session")?;
        let (messages, warnings) =
            read_jsonl::<Message>(&self.messages_file(workspace, session), "message history")?;
        Ok(LoadedSession {
            meta: file.meta,
            messages,
            warnings,
        })
    }

    /// Append one message with flush-on-record.
    pub fn append_message(
        &self,
        workspace: WorkspaceId,
        message: &Message,
    ) -> Result<(), WispError> {
        append_jsonl(
            &self.messages_file(workspace, message.session_id),
            message,
        )
    }

    /// Append one activity entry with flush-on-record. Security-relevant
    /// entries rely on this durability (`WISP-TS-OBS-003`).
    pub fn append_activity(
        &self,
        workspace: WorkspaceId,
        session: SessionId,
        entry: &ActivityEntry,
    ) -> Result<(), WispError> {
        append_jsonl(&self.activity_file(workspace, session), entry)
    }

    /// Load persisted activity for a session.
    pub fn load_activity(
        &self,
        workspace: WorkspaceId,
        session: SessionId,
    ) -> Result<(Vec<ActivityEntry>, Vec<String>), WispError> {
        read_jsonl::<ActivityEntry>(&self.activity_file(workspace, session), "activity history")
    }

    /// Delete a session's stored records (after user confirmation).
    pub fn delete_session(
        &self,
        workspace: WorkspaceId,
        session: SessionId,
    ) -> Result<(), WispError> {
        let dir = self.dirs.session_dir(workspace, session);
        match std::fs::remove_dir_all(&dir) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(_) => Err(WispError::new(
                WispErrorKind::Persistence,
                "The session files could not be removed",
            )),
        }
    }
}

fn append_jsonl<T: Serialize>(path: &std::path::Path, body: &T) -> Result<(), WispError> {
    let parent = path.parent().ok_or_else(|| {
        WispError::new(WispErrorKind::Persistence, "Invalid session storage path")
    })?;
    std::fs::create_dir_all(parent).map_err(|_| {
        WispError::new(
            WispErrorKind::Persistence,
            "The session storage folder could not be created",
        )
    })?;
    let record = JsonlRecord {
        v: SCHEMA_VERSION,
        body,
    };
    let mut line = serde_json::to_string(&record).map_err(|_| {
        WispError::new(WispErrorKind::Persistence, "A record could not be encoded")
    })?;
    line.push('\n');
    let mut file = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|_| {
            WispError::new(
                WispErrorKind::Persistence,
                "The session history file could not be opened",
            )
        })?;
    file.write_all(line.as_bytes())
        .and_then(|()| file.sync_data())
        .map_err(|_| {
            WispError::new(
                WispErrorKind::Persistence,
                "A record could not be appended to the session history",
            )
        })
}

/// Read a JSONL file. A partial trailing line is ignored and reported; a
/// damaged line elsewhere fails the load so damage is never silently
/// dropped from the middle of a history.
fn read_jsonl<T: DeserializeOwned>(
    path: &std::path::Path,
    label: &str,
) -> Result<(Vec<T>, Vec<String>), WispError> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok((Vec::new(), Vec::new()))
        }
        Err(_) => {
            return Err(WispError::new(
                WispErrorKind::Persistence,
                format!("The {label} file could not be read"),
            ))
        }
    };
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    let mut records = Vec::with_capacity(lines.len());
    let mut warnings = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        match serde_json::from_str::<JsonlRecord<T>>(line) {
            Ok(record) => {
                check_schema_version(record.v, &format!("A {label} record"))?;
                records.push(record.body);
            }
            Err(_) if index == lines.len() - 1 => {
                // Torn trailing record after a crash: recovered
                // (`WISP-QA-PERS-002`).
                warnings.push(format!(
                    "The last record of the {label} was incomplete (probably an interrupted \
                     save) and was skipped. All earlier records were loaded."
                ));
            }
            Err(_) => {
                return Err(WispError::new(
                    WispErrorKind::Persistence,
                    format!(
                        "The {label} is damaged in the middle and cannot be loaded safely"
                    ),
                ));
            }
        }
    }
    Ok((records, warnings))
}

#[cfg(test)]
mod tests {
    use super::*;
    use time::OffsetDateTime;

    fn meta(id: SessionId, workspace_id: WorkspaceId, title: &str) -> SessionMeta {
        SessionMeta {
            id,
            workspace_id,
            workspace_path: "/tmp/ws".into(),
            title: title.into(),
            created_at: OffsetDateTime::now_utc(),
            updated_at: OffsetDateTime::now_utc(),
            provider: None,
            model: None,
            last_operation_state: None,
            provider_session: None,
            selected_resources: Vec::new(),
        }
    }

    fn store() -> (tempfile::TempDir, SessionStore, WorkspaceId) {
        let dir = tempfile::tempdir().unwrap();
        let store = SessionStore::new(DataDirs::at(dir.path().to_path_buf()));
        (dir, store, WorkspaceId::new())
    }

    #[test]
    fn round_trips_meta_and_messages() {
        let (_dir, store, ws) = store();
        let session = SessionId::new();
        store.save_meta(ws, &meta(session, ws, "First")).unwrap();
        store
            .append_message(ws, &Message::user(session, "hello"))
            .unwrap();
        store
            .append_message(ws, &Message::user(session, "again"))
            .unwrap();
        let loaded = store.load_session(ws, session).unwrap();
        assert_eq!(loaded.meta.title, "First");
        assert_eq!(loaded.messages.len(), 2);
        assert!(loaded.warnings.is_empty());
    }

    #[test]
    fn torn_trailing_record_is_recovered_and_reported() {
        let (dir, store, ws) = store();
        let session = SessionId::new();
        store.save_meta(ws, &meta(session, ws, "S")).unwrap();
        store
            .append_message(ws, &Message::user(session, "kept"))
            .unwrap();
        // Simulate a crash mid-append.
        let path = dir
            .path()
            .join("sessions")
            .join(ws.to_string())
            .join(session.to_string())
            .join("messages.jsonl");
        let mut file = std::fs::OpenOptions::new().append(true).open(&path).unwrap();
        file.write_all(b"{\"v\":1,\"id\":\"trunc").unwrap();
        drop(file);

        let loaded = store.load_session(ws, session).unwrap();
        assert_eq!(loaded.messages.len(), 1);
        assert_eq!(loaded.warnings.len(), 1);
        assert!(loaded.warnings[0].contains("incomplete"));
    }

    #[test]
    fn damaged_middle_fails_loud() {
        let (dir, store, ws) = store();
        let session = SessionId::new();
        store.save_meta(ws, &meta(session, ws, "S")).unwrap();
        let path = dir
            .path()
            .join("sessions")
            .join(ws.to_string())
            .join(session.to_string())
            .join("messages.jsonl");
        std::fs::write(&path, "garbage\n").unwrap();
        store
            .append_message(ws, &Message::user(session, "after"))
            .unwrap();
        assert!(store.load_session(ws, session).is_err());
    }

    #[test]
    fn damaged_session_is_isolated_in_listing() {
        let (dir, store, ws) = store();
        let good = SessionId::new();
        store.save_meta(ws, &meta(good, ws, "Good")).unwrap();
        // A second session directory with an unreadable session.json.
        let bad_dir = dir
            .path()
            .join("sessions")
            .join(ws.to_string())
            .join(SessionId::new().to_string());
        std::fs::create_dir_all(&bad_dir).unwrap();
        std::fs::write(bad_dir.join("session.json"), "{broken").unwrap();

        let (sessions, damaged) = store.list_sessions(ws).unwrap();
        assert_eq!(sessions.len(), 1, "healthy session must remain available");
        assert_eq!(sessions[0].title, "Good");
        assert_eq!(damaged.len(), 1, "damage must be reported, not hidden");
    }

    #[test]
    fn newer_schema_session_is_a_compatibility_error() {
        let (dir, store, ws) = store();
        let session = SessionId::new();
        store.save_meta(ws, &meta(session, ws, "S")).unwrap();
        let path = dir
            .path()
            .join("sessions")
            .join(ws.to_string())
            .join(session.to_string())
            .join("session.json");
        let mut value: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        value["schemaVersion"] = serde_json::json!(99);
        std::fs::write(&path, serde_json::to_string(&value).unwrap()).unwrap();
        let err = store.load_session(ws, session).unwrap_err();
        assert!(err.summary.contains("newer version"));
    }

    #[test]
    fn delete_session_removes_records() {
        let (_dir, store, ws) = store();
        let session = SessionId::new();
        store.save_meta(ws, &meta(session, ws, "S")).unwrap();
        store.delete_session(ws, session).unwrap();
        assert!(store.load_session(ws, session).is_err());
        let (sessions, _) = store.list_sessions(ws).unwrap();
        assert!(sessions.is_empty());
    }

    #[test]
    fn sessions_ordered_by_recent_activity() {
        let (_dir, store, ws) = store();
        let older = SessionId::new();
        let newer = SessionId::new();
        let mut m1 = meta(older, ws, "older");
        m1.updated_at = OffsetDateTime::now_utc() - time::Duration::hours(2);
        let m2 = meta(newer, ws, "newer");
        store.save_meta(ws, &m1).unwrap();
        store.save_meta(ws, &m2).unwrap();
        let (sessions, _) = store.list_sessions(ws).unwrap();
        assert_eq!(sessions[0].title, "newer");
    }
}
