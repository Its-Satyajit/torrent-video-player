//! JSON Lines protocol for the development-only debug bridge.
//!
//! Every request is one JSON object with a `command` field and optional `id`.
//! Responses echo `id`, `ok`, and either `result` or `error`.

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Maximum accepted request line size.
pub const MAX_REQUEST_BYTES: usize = 64 * 1024;
/// Maximum accepted typed text length.
pub const MAX_TEXT_CHARS: usize = 4096;

#[derive(Clone, Debug, PartialEq)]
pub enum BridgeCommand {
    GetUiTree,
    GetUiState,
    GetElement {
        element_id: String,
    },
    GetFocus,
    GetBounds {
        element_id: String,
    },
    GetLogs {
        limit: usize,
        severity: Option<String>,
        component: Option<String>,
    },
    GetErrors {
        limit: usize,
    },
    GetScreenshot {
        name: Option<String>,
        inline: bool,
        include_ui: bool,
    },
    Click {
        element_id: Option<String>,
        x: Option<f64>,
        y: Option<f64>,
    },
    TypeText {
        text: String,
        element_id: Option<String>,
    },
    PressKey {
        key: String,
    },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct BridgeError {
    pub code: String,
    pub message: String,
}

impl BridgeError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }

    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new("invalid_request", message)
    }
}

/// A validated request paired with the client connection's response channel.
pub struct BridgeJob {
    pub request_id: Value,
    pub command: BridgeCommand,
    pub responder: std::sync::mpsc::Sender<BridgeResponse>,
}

#[derive(Clone, Debug, Serialize)]
pub struct BridgeResponse {
    pub id: Value,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<BridgeError>,
}

impl BridgeResponse {
    pub fn ok(id: Value, result: Value) -> Self {
        Self {
            id,
            ok: true,
            result: Some(result),
            error: None,
        }
    }

    pub fn err(id: Value, error: BridgeError) -> Self {
        Self {
            id,
            ok: false,
            result: None,
            error: Some(error),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawRequest {
    #[serde(default)]
    id: Option<Value>,
    command: String,
    element_id: Option<String>,
    x: Option<f64>,
    y: Option<f64>,
    text: Option<String>,
    key: Option<String>,
    name: Option<String>,
    inline: Option<bool>,
    include_ui: Option<bool>,
    limit: Option<usize>,
    severity: Option<String>,
    component: Option<String>,
}

fn validate_element_id(id: String) -> Result<String, BridgeError> {
    if id.is_empty() || id.len() > 256 || id.chars().any(|c| c.is_control()) {
        return Err(BridgeError::invalid(
            "element_id must be a non-empty printable string up to 256 chars",
        ));
    }
    Ok(id)
}

fn validate_name(name: String) -> Result<String, BridgeError> {
    if name.is_empty()
        || name.len() > 64
        || name.contains("..")
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    {
        return Err(BridgeError::invalid(
            "name must be 1-64 characters of letters, digits, '.', '-' or '_' (no path separators)",
        ));
    }
    Ok(name)
}

/// Parse and validate one JSON Lines request.
///
/// Returns the echoed request ID (JSON `null` when omitted) and the validated
/// command. Unknown commands/fields and oversized frames are rejected.
pub fn parse_request(line: &str) -> Result<(Value, BridgeCommand), BridgeError> {
    if line.len() > MAX_REQUEST_BYTES {
        return Err(BridgeError::new(
            "request_too_large",
            format!("request exceeds {MAX_REQUEST_BYTES} bytes"),
        ));
    }
    if line.trim().is_empty() {
        return Err(BridgeError::invalid("empty request"));
    }
    let value: Value = serde_json::from_str(line)
        .map_err(|e| BridgeError::new("invalid_json", format!("invalid request JSON: {e}")))?;
    let object = value
        .as_object()
        .ok_or_else(|| BridgeError::invalid("request must be a JSON object"))?;
    let command_name = object
        .get("command")
        .and_then(Value::as_str)
        .ok_or_else(|| BridgeError::invalid("request requires a string 'command'"))?
        .to_string();
    let allowed: &[&str] = match command_name.as_str() {
        "get_ui_tree" | "get_ui_state" | "get_focus" => &[],
        "get_element" | "get_bounds" => &["element_id"],
        "get_logs" => &["limit", "severity", "component"],
        "get_errors" => &["limit"],
        "get_screenshot" => &["name", "inline", "include_ui"],
        "click" => &["element_id", "x", "y"],
        "type_text" => &["element_id", "text"],
        "press_key" => &["key"],
        other => {
            return Err(BridgeError::new(
                "unknown_command",
                format!("unknown command '{other}'"),
            ));
        }
    };
    for key in object.keys() {
        if key != "id" && key != "command" && !allowed.contains(&key.as_str()) {
            return Err(BridgeError::invalid(format!(
                "field '{key}' is not valid for command '{command_name}'"
            )));
        }
    }
    let raw: RawRequest = serde_json::from_value(value)
        .map_err(|e| BridgeError::invalid(format!("invalid request fields: {e}")))?;
    let id = raw.id.clone().unwrap_or(Value::Null);
    let command = match raw.command.as_str() {
        "get_ui_tree" => BridgeCommand::GetUiTree,
        "get_ui_state" => BridgeCommand::GetUiState,
        "get_element" => BridgeCommand::GetElement {
            element_id: validate_element_id(
                raw.element_id
                    .ok_or_else(|| BridgeError::invalid("get_element requires element_id"))?,
            )?,
        },
        "get_focus" => BridgeCommand::GetFocus,
        "get_bounds" => BridgeCommand::GetBounds {
            element_id: validate_element_id(
                raw.element_id
                    .ok_or_else(|| BridgeError::invalid("get_bounds requires element_id"))?,
            )?,
        },
        "get_logs" => {
            let limit = raw.limit.unwrap_or(200);
            if limit == 0 || limit > 2000 {
                return Err(BridgeError::invalid("limit must be between 1 and 2000"));
            }
            let severity = match raw.severity {
                Some(value) => {
                    let normalized = value.to_ascii_uppercase();
                    if !matches!(normalized.as_str(), "INFO" | "WARN" | "ERROR" | "DEBUG") {
                        return Err(BridgeError::invalid(
                            "severity must be INFO, WARN, ERROR or DEBUG",
                        ));
                    }
                    Some(normalized)
                }
                None => None,
            };
            if let Some(component) = &raw.component
                && (component.is_empty()
                    || component.len() > 64
                    || component.chars().any(|c| c.is_control()))
            {
                return Err(BridgeError::invalid("component filter is invalid"));
            }
            BridgeCommand::GetLogs {
                limit,
                severity,
                component: raw.component,
            }
        }
        "get_errors" => {
            let limit = raw.limit.unwrap_or(200);
            if limit == 0 || limit > 2000 {
                return Err(BridgeError::invalid("limit must be between 1 and 2000"));
            }
            BridgeCommand::GetErrors { limit }
        }
        "get_screenshot" => {
            let name = match raw.name {
                Some(name) => Some(validate_name(name)?),
                None => None,
            };
            BridgeCommand::GetScreenshot {
                name,
                inline: raw.inline.unwrap_or(true),
                include_ui: raw.include_ui.unwrap_or(false),
            }
        }
        "click" => {
            let has_id = raw.element_id.is_some();
            let has_coords = raw.x.is_some() || raw.y.is_some();
            if has_id == has_coords {
                return Err(BridgeError::invalid(
                    "click requires exactly one of element_id or x/y coordinates",
                ));
            }
            let element_id = match raw.element_id {
                Some(id) => Some(validate_element_id(id)?),
                None => None,
            };
            if has_coords {
                let x = raw
                    .x
                    .ok_or_else(|| BridgeError::invalid("click requires x and y"))?;
                let y = raw
                    .y
                    .ok_or_else(|| BridgeError::invalid("click requires x and y"))?;
                if !x.is_finite()
                    || !y.is_finite()
                    || !(-100_000.0..=100_000.0).contains(&x)
                    || !(-100_000.0..=100_000.0).contains(&y)
                {
                    return Err(BridgeError::invalid("click coordinates are out of range"));
                }
                BridgeCommand::Click {
                    element_id: None,
                    x: Some(x),
                    y: Some(y),
                }
            } else {
                BridgeCommand::Click {
                    element_id,
                    x: None,
                    y: None,
                }
            }
        }
        "type_text" => {
            let text = raw
                .text
                .ok_or_else(|| BridgeError::invalid("type_text requires text"))?;
            if text.len() > MAX_TEXT_CHARS * 4 || text.chars().count() > MAX_TEXT_CHARS {
                return Err(BridgeError::invalid(format!(
                    "text exceeds {MAX_TEXT_CHARS} characters"
                )));
            }
            if text.chars().any(|c| c.is_control()) {
                return Err(BridgeError::invalid(
                    "text must not contain control characters",
                ));
            }
            let element_id = match raw.element_id {
                Some(id) => Some(validate_element_id(id)?),
                None => None,
            };
            BridgeCommand::TypeText { text, element_id }
        }
        "press_key" => {
            let key = raw
                .key
                .ok_or_else(|| BridgeError::invalid("press_key requires key"))?;
            if key.is_empty() || key.len() > 64 || key.chars().any(|c| c.is_control()) {
                return Err(BridgeError::invalid(
                    "key must be a keystroke up to 64 chars",
                ));
            }
            BridgeCommand::PressKey { key }
        }
        other => {
            return Err(BridgeError::new(
                "unknown_command",
                format!("unknown command '{other}'"),
            ));
        }
    };
    Ok((id, command))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_read_and_interaction_commands() {
        let (id, cmd) = parse_request(r#"{"id":3,"command":"get_ui_tree"}"#).unwrap();
        assert_eq!(id, Value::from(3));
        assert_eq!(cmd, BridgeCommand::GetUiTree);
        let (_, cmd) =
            parse_request(r#"{"command":"click","element_id":"home.add_torrent"}"#).unwrap();
        assert_eq!(
            cmd,
            BridgeCommand::Click {
                element_id: Some("home.add_torrent".into()),
                x: None,
                y: None
            }
        );
        let (_, cmd) = parse_request(r#"{"command":"click","x":10,"y":20}"#).unwrap();
        assert!(matches!(
            cmd,
            BridgeCommand::Click {
                x: Some(_),
                y: Some(_),
                ..
            }
        ));
        let (_, cmd) = parse_request(
            r#"{"command":"type_text","element_id":"home.torrent_input","text":"abc"}"#,
        )
        .unwrap();
        assert!(matches!(cmd, BridgeCommand::TypeText { .. }));
    }

    #[test]
    fn rejects_invalid_requests() {
        assert_eq!(parse_request("").unwrap_err().code, "invalid_request");
        assert_eq!(parse_request("{not json").unwrap_err().code, "invalid_json");
        assert_eq!(
            parse_request(r#"{"command":"rm_rf"}"#).unwrap_err().code,
            "unknown_command"
        );
        assert_eq!(
            parse_request(r#"{"command":"click"}"#).unwrap_err().code,
            "invalid_request"
        );
        assert_eq!(
            parse_request(r#"{"command":"click","element_id":"x","x":1,"y":2}"#)
                .unwrap_err()
                .code,
            "invalid_request"
        );
        assert_eq!(
            parse_request(r#"{"command":"get_ui_tree","path":"/etc/passwd"}"#)
                .unwrap_err()
                .code,
            "invalid_request"
        );
        assert_eq!(
            parse_request(r#"{"command":"get_screenshot","name":"../x"}"#)
                .unwrap_err()
                .code,
            "invalid_request"
        );
        assert_eq!(
            parse_request(r#"{"command":"type_text","text":"a\nb"}"#)
                .unwrap_err()
                .code,
            "invalid_request"
        );
        assert_eq!(
            parse_request(r#"{"command":"get_subprocess"}"#)
                .unwrap_err()
                .code,
            "unknown_command"
        );
    }
}
