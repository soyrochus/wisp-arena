use crate::{ArtefactId, OperationId, ResourcePath};
use serde::{Deserialize, Serialize};

pub const MAX_ARTEFACT_TEXT_BYTES: usize = 1_048_576;

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub enum NotificationLevel {
    Information,
    Warning,
    Success,
    Error,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub enum UiArtefactKind {
    Markdown {
        text: String,
    },
    Progress {
        label: String,
        completed: Option<u64>,
        total: Option<u64>,
    },
    Notification {
        level: NotificationLevel,
        message: String,
    },
    Table {
        columns: Vec<String>,
        rows: Vec<Vec<String>>,
    },
    RasterDiagram {
        media_type: String,
        bytes: Vec<u8>,
        description: String,
    },
    SvgFallback {
        source: String,
        description: String,
    },
    FileProposal {
        target: ResourcePath,
        before: Option<String>,
        after: String,
        digest: String,
    },
    Unsupported {
        title: String,
        safe_description: String,
    },
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct UiArtefact {
    pub schema_version: u32,
    pub id: ArtefactId,
    pub operation_id: OperationId,
    pub revision: u32,
    pub kind: UiArtefactKind,
}

impl UiArtefact {
    pub fn validate(&self) -> Result<(), &'static str> {
        let size = serde_json::to_vec(&self.kind)
            .map_err(|_| "artefact cannot be encoded")?
            .len();
        if size > MAX_ARTEFACT_TEXT_BYTES {
            return Err("artefact exceeds payload limit");
        }
        if let UiArtefactKind::Table { columns, rows } = &self.kind
            && (columns.is_empty() || rows.iter().any(|row| row.len() != columns.len()))
        {
            return Err("invalid table dimensions");
        }
        if let UiArtefactKind::Progress {
            completed: Some(done),
            total: Some(total),
            ..
        } = &self.kind
            && done > total
        {
            return Err("progress exceeds total");
        }
        Ok(())
    }
}
