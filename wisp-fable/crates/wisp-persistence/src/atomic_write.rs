//! Atomic-replace JSON writes (tech spec §18.3, design D3): write a temp
//! file in the same directory, fsync, rename over the target.

use std::io::Write as _;
use std::path::Path;

use serde::de::DeserializeOwned;
use serde::Serialize;

use wisp_domain::{WispError, WispErrorKind};

fn persistence_error(context: &str) -> WispError {
    WispError::new(
        WispErrorKind::Persistence,
        format!("{context}. Your workspace files are unaffected."),
    )
}

pub fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), WispError> {
    let parent = path
        .parent()
        .ok_or_else(|| persistence_error("The state file location is invalid"))?;
    std::fs::create_dir_all(parent)
        .map_err(|_| persistence_error("The application data folder could not be created"))?;
    let json = serde_json::to_vec_pretty(value)
        .map_err(|_| persistence_error("Application state could not be encoded"))?;
    let tmp = parent.join(format!(
        ".{}.tmp-{}",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("state"),
        std::process::id()
    ));
    let result: std::io::Result<()> = (|| {
        let mut file = std::fs::File::create(&tmp)?;
        file.write_all(&json)?;
        file.sync_all()?;
        drop(file);
        match std::fs::rename(&tmp, path) {
            Ok(()) => Ok(()),
            Err(_) if cfg!(windows) && path.exists() => {
                std::fs::remove_file(path)?;
                std::fs::rename(&tmp, path)
            }
            Err(e) => Err(e),
        }
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&tmp);
        return Err(persistence_error("Application state could not be saved"));
    }
    Ok(())
}

/// Load a JSON file, distinguishing "missing" (`Ok(None)`) from damage.
pub fn read_json<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, WispError> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(persistence_error("A state file could not be read")),
    };
    let value = serde_json::from_slice(&bytes).map_err(|_| {
        persistence_error("A state file is damaged and could not be interpreted")
    })?;
    Ok(Some(value))
}

/// Reject files written by a newer WISP (`WISP-QA-PERS-003`).
pub fn check_schema_version(found: u32, file_label: &str) -> Result<(), WispError> {
    if found > crate::SCHEMA_VERSION {
        return Err(WispError::new(
            WispErrorKind::Persistence,
            format!(
                "{file_label} was created by a newer version of WISP (format {found}, this \
                 version supports up to {}). Update WISP to read it.",
                crate::SCHEMA_VERSION
            ),
        ));
    }
    Ok(())
}
