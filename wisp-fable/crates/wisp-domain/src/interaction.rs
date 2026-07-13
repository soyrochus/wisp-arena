//! Structured interaction requests and responses (tech spec §13.16–§13.17).

use serde::{Deserialize, Serialize};

use crate::artefact::FormSpec;
use crate::ids::{InteractionId, OperationId};

/// A provider request for structured user input, correlated by
/// `InteractionId`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum InteractionRequest {
    Form {
        id: InteractionId,
        operation_id: OperationId,
        spec: FormSpec,
    },
    Question {
        id: InteractionId,
        operation_id: OperationId,
        prompt: String,
        choices: Vec<String>,
        allow_freeform: bool,
    },
}

impl InteractionRequest {
    #[must_use]
    pub fn id(&self) -> InteractionId {
        match self {
            Self::Form { id, .. } | Self::Question { id, .. } => *id,
        }
    }

    #[must_use]
    pub fn operation_id(&self) -> OperationId {
        match self {
            Self::Form { operation_id, .. } | Self::Question { operation_id, .. } => {
                *operation_id
            }
        }
    }
}

/// The user's resolution of an interaction.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum InteractionResponse {
    /// Validated structured values for a form.
    Submitted { values: serde_json::Value },
    /// Answer to a question: a chosen option or free-form text.
    Answered { answer: String },
    /// The user declined or the operation terminated.
    Cancelled,
    /// WISP could not present the request (unsupported schema/mode).
    Unsupported { explanation: String },
}
