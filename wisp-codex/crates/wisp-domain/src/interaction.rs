use crate::{InteractionId, OperationId, SessionId};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub enum FieldKind {
    ShortText,
    LongText,
    Boolean,
    Integer,
    Number,
    SingleChoice(Vec<String>),
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct FormField {
    pub key: String,
    pub label: String,
    pub required: bool,
    pub kind: FieldKind,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub enum InteractionKind {
    Form {
        fields: Vec<FormField>,
    },
    Question {
        prompt: String,
        choices: Vec<String>,
    },
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct InteractionRequest {
    pub schema_version: u32,
    pub id: InteractionId,
    pub session_id: SessionId,
    pub operation_id: OperationId,
    pub kind: InteractionKind,
    pub pending: bool,
}

impl InteractionRequest {
    pub fn validate_response(&self, value: &Value) -> Result<(), String> {
        match &self.kind {
            InteractionKind::Question { choices, .. } => {
                let answer = value.as_str().ok_or("question response must be text")?;
                if !choices.is_empty() && !choices.iter().any(|choice| choice == answer) {
                    return Err("question response is not an offered choice".into());
                }
            }
            InteractionKind::Form { fields } => {
                let values = value.as_object().ok_or("form response must be an object")?;
                for field in fields {
                    let Some(value) = values.get(&field.key) else {
                        if field.required {
                            return Err(format!("{} is required", field.label));
                        } else {
                            continue;
                        }
                    };
                    let valid = match &field.kind {
                        FieldKind::ShortText | FieldKind::LongText => value.is_string(),
                        FieldKind::Boolean => value.is_boolean(),
                        FieldKind::Integer => value.as_i64().is_some() || value.as_u64().is_some(),
                        FieldKind::Number => value.is_number(),
                        FieldKind::SingleChoice(choices) => {
                            value.as_str().is_some_and(|candidate| {
                                choices.iter().any(|choice| choice == candidate)
                            })
                        }
                    };
                    if !valid {
                        return Err(format!("{} has an invalid value", field.label));
                    }
                }
                reject_unknown(values, fields)?;
            }
        }
        Ok(())
    }
}

fn reject_unknown(values: &Map<String, Value>, fields: &[FormField]) -> Result<(), String> {
    if let Some(key) = values
        .keys()
        .find(|key| !fields.iter().any(|field| &field.key == *key))
    {
        return Err(format!("unknown form field: {key}"));
    }
    Ok(())
}
