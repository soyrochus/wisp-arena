//! Structured artefact model (tech spec §17.7, functional `WISP-FR-ART-*`).
//!
//! Every artefact has a stable identity within its session and is validated
//! before rendering; unsupported or invalid payloads fall back to a safe
//! diagnostic card (`WISP-FR-ART-001..003`).

use serde::{Deserialize, Serialize};

use crate::ids::{ArtefactId, InteractionId, OperationId};
use crate::resource::ResourcePath;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum ArtefactKind {
    Markdown,
    Progress,
    Notification,
    Table,
    Form,
    Diagram,
    FilePreview,
    FileDiff,
    Approval,
    Unsupported,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum NotificationLevel {
    Info,
    Success,
    Warning,
    Error,
}

impl NotificationLevel {
    /// Textual label so state is never colour-only (`WISP-QA-ACC-005`).
    #[must_use]
    pub fn label(&self) -> &str {
        match self {
            Self::Info => "Info",
            Self::Success => "Success",
            Self::Warning => "Warning",
            Self::Error => "Error",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProgressPayload {
    pub label: String,
    /// `Some((done, total))` for known progress; `None` for indeterminate
    /// activity (`WISP-FR-ART-PROG-003`).
    pub steps: Option<(u32, u32)>,
    pub completed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TablePayload {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

impl TablePayload {
    /// Copyable conventional representation (`WISP-FR-ART-TBL-003`): TSV.
    #[must_use]
    pub fn to_tsv(&self) -> String {
        let mut out = self.columns.join("\t");
        for row in &self.rows {
            out.push('\n');
            out.push_str(&row.join("\t"));
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum FormFieldKind {
    /// Single-line text.
    Text,
    /// Multi-line text.
    MultilineText,
    Boolean,
    Integer,
    Number,
    /// Single choice among fixed options.
    SingleChoice { options: Vec<String> },
    /// Multiple choice among fixed options.
    MultipleChoice { options: Vec<String> },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FormField {
    /// Stable key used in the structured response object.
    pub key: String,
    pub label: String,
    pub kind: FormFieldKind,
    pub required: bool,
    pub help: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FormSpec {
    pub title: String,
    pub description: Option<String>,
    pub fields: Vec<FormField>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FormValidationError {
    #[error("field '{field}' is required")]
    MissingRequired { field: String },
    #[error("field '{field}' has an invalid value: {reason}")]
    InvalidValue { field: String, reason: String },
    #[error("unknown field '{field}'")]
    UnknownField { field: String },
    #[error("form values must be a JSON object")]
    NotAnObject,
}

impl FormSpec {
    /// Structural validation of a spec before rendering
    /// (`WISP-TS-COP-032`).
    #[must_use]
    pub fn is_renderable(&self) -> bool {
        !self.fields.is_empty()
            && self.fields.iter().all(|f| {
                !f.key.is_empty()
                    && match &f.kind {
                        FormFieldKind::SingleChoice { options }
                        | FormFieldKind::MultipleChoice { options } => !options.is_empty(),
                        _ => true,
                    }
            })
    }

    /// Validate submitted values against the spec. Used at submit time and
    /// again in the Interaction Broker (`WISP-TS-COP-033`).
    pub fn validate(&self, values: &serde_json::Value) -> Result<(), FormValidationError> {
        let object = values
            .as_object()
            .ok_or(FormValidationError::NotAnObject)?;
        for key in object.keys() {
            if !self.fields.iter().any(|f| &f.key == key) {
                return Err(FormValidationError::UnknownField { field: key.clone() });
            }
        }
        for field in &self.fields {
            let value = object.get(&field.key);
            let missing = match value {
                None | Some(serde_json::Value::Null) => true,
                Some(serde_json::Value::String(s)) => s.trim().is_empty(),
                _ => false,
            };
            if missing {
                if field.required {
                    return Err(FormValidationError::MissingRequired {
                        field: field.key.clone(),
                    });
                }
                continue;
            }
            let value = value.expect("checked above");
            let ok = match &field.kind {
                FormFieldKind::Text | FormFieldKind::MultilineText => value.is_string(),
                FormFieldKind::Boolean => value.is_boolean(),
                FormFieldKind::Integer => value.is_i64() || value.is_u64(),
                FormFieldKind::Number => value.is_number(),
                FormFieldKind::SingleChoice { options } => value
                    .as_str()
                    .is_some_and(|s| options.iter().any(|o| o == s)),
                FormFieldKind::MultipleChoice { options } => {
                    value.as_array().is_some_and(|items| {
                        items.iter().all(|item| {
                            item.as_str().is_some_and(|s| options.iter().any(|o| o == s))
                        })
                    })
                }
            };
            if !ok {
                return Err(FormValidationError::InvalidValue {
                    field: field.key.clone(),
                    reason: "value does not match the declared field type".into(),
                });
            }
        }
        Ok(())
    }
}

/// Unified diff payload for proposed file changes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiffPayload {
    pub target: ResourcePath,
    /// `None` when the file does not yet exist.
    pub before: Option<String>,
    pub after: String,
    /// Rendered unified diff for display.
    pub unified_diff: String,
    /// SHA-256 of the proposed bytes; approval binds to exactly this hash.
    pub content_sha256: String,
}

/// A validated structured artefact ready for rendering.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiArtefact {
    pub id: ArtefactId,
    pub operation_id: OperationId,
    pub title: Option<String>,
    pub payload: ArtefactPayload,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum ArtefactPayload {
    Markdown {
        source: String,
    },
    Progress(ProgressPayload),
    Notification {
        level: NotificationLevel,
        message: String,
        /// Optional action label the operation can respond to.
        action_label: Option<String>,
    },
    Table(TablePayload),
    Form {
        interaction_id: InteractionId,
        spec: FormSpec,
    },
    /// Pre-rendered raster image bytes (PNG etc.) or sanitised SVG source.
    Diagram {
        image_bytes: Option<Vec<u8>>,
        svg_source: Option<String>,
        /// Readable fallback when rendering fails (`WISP-FR-ART-DIA-003`).
        source_text: Option<String>,
    },
    FilePreview {
        path: ResourcePath,
        content: String,
        truncated: bool,
    },
    FileDiff(DiffPayload),
    /// Safe fallback card (`WISP-FR-ART-002`).
    Unsupported {
        declared_kind: String,
        diagnostic: String,
    },
}

impl UiArtefact {
    #[must_use]
    pub fn kind(&self) -> ArtefactKind {
        match &self.payload {
            ArtefactPayload::Markdown { .. } => ArtefactKind::Markdown,
            ArtefactPayload::Progress(_) => ArtefactKind::Progress,
            ArtefactPayload::Notification { .. } => ArtefactKind::Notification,
            ArtefactPayload::Table(_) => ArtefactKind::Table,
            ArtefactPayload::Form { .. } => ArtefactKind::Form,
            ArtefactPayload::Diagram { .. } => ArtefactKind::Diagram,
            ArtefactPayload::FilePreview { .. } => ArtefactKind::FilePreview,
            ArtefactPayload::FileDiff(_) => ArtefactKind::FileDiff,
            ArtefactPayload::Unsupported { .. } => ArtefactKind::Unsupported,
        }
    }

    /// Validate before rendering (`WISP-FR-ART-001`); invalid artefacts are
    /// replaced with an `Unsupported` fallback by the registry.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        match &self.payload {
            ArtefactPayload::Markdown { source } => !source.is_empty(),
            ArtefactPayload::Progress(p) => match p.steps {
                Some((done, total)) => total > 0 && done <= total,
                None => true,
            },
            ArtefactPayload::Notification { message, .. } => !message.is_empty(),
            ArtefactPayload::Table(t) => {
                !t.columns.is_empty() && t.rows.iter().all(|r| r.len() == t.columns.len())
            }
            ArtefactPayload::Form { spec, .. } => spec.is_renderable(),
            ArtefactPayload::Diagram {
                image_bytes,
                svg_source,
                source_text,
            } => image_bytes.is_some() || svg_source.is_some() || source_text.is_some(),
            ArtefactPayload::FilePreview { .. } => true,
            ArtefactPayload::FileDiff(d) => !d.content_sha256.is_empty(),
            ArtefactPayload::Unsupported { .. } => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn spec() -> FormSpec {
        FormSpec {
            title: "Report options".into(),
            description: None,
            fields: vec![
                FormField {
                    key: "title".into(),
                    label: "Title".into(),
                    kind: FormFieldKind::Text,
                    required: true,
                    help: None,
                },
                FormField {
                    key: "count".into(),
                    label: "Count".into(),
                    kind: FormFieldKind::Integer,
                    required: false,
                    help: None,
                },
                FormField {
                    key: "format".into(),
                    label: "Format".into(),
                    kind: FormFieldKind::SingleChoice {
                        options: vec!["md".into(), "txt".into()],
                    },
                    required: true,
                    help: None,
                },
            ],
        }
    }

    #[test]
    fn valid_submission_passes() {
        spec()
            .validate(&json!({"title": "Q3", "count": 4, "format": "md"}))
            .unwrap();
    }

    #[test]
    fn missing_required_fails() {
        let err = spec().validate(&json!({"format": "md"})).unwrap_err();
        assert!(matches!(err, FormValidationError::MissingRequired { field } if field == "title"));
    }

    #[test]
    fn wrong_type_fails() {
        let err = spec()
            .validate(&json!({"title": "x", "count": "four", "format": "md"}))
            .unwrap_err();
        assert!(matches!(err, FormValidationError::InvalidValue { .. }));
    }

    #[test]
    fn unknown_choice_fails() {
        let err = spec()
            .validate(&json!({"title": "x", "format": "pdf"}))
            .unwrap_err();
        assert!(matches!(err, FormValidationError::InvalidValue { .. }));
    }

    #[test]
    fn unknown_field_fails() {
        let err = spec()
            .validate(&json!({"title": "x", "format": "md", "extra": 1}))
            .unwrap_err();
        assert!(matches!(err, FormValidationError::UnknownField { .. }));
    }

    #[test]
    fn progress_validation() {
        let mut artefact = UiArtefact {
            id: ArtefactId::new(),
            operation_id: OperationId::new(),
            title: None,
            payload: ArtefactPayload::Progress(ProgressPayload {
                label: "step".into(),
                steps: Some((2, 5)),
                completed: false,
            }),
        };
        assert!(artefact.is_valid());
        artefact.payload = ArtefactPayload::Progress(ProgressPayload {
            label: "step".into(),
            steps: Some((6, 5)),
            completed: false,
        });
        assert!(!artefact.is_valid());
    }

    #[test]
    fn ragged_table_invalid() {
        let artefact = UiArtefact {
            id: ArtefactId::new(),
            operation_id: OperationId::new(),
            title: None,
            payload: ArtefactPayload::Table(TablePayload {
                columns: vec!["a".into(), "b".into()],
                rows: vec![vec!["1".into()]],
            }),
        };
        assert!(!artefact.is_valid());
    }
}
