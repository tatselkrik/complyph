//! Bounded SSE parsing. Partial output never becomes a completed AI review.
use serde::{Deserialize, Serialize};
use std::io::BufRead;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Completed {
    pub response_id: String,
    pub model: String,
    pub text: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RemoteError {
    pub status: Option<u16>,
    pub code: String,
    pub param: Option<String>,
    pub request_id: Option<String>,
    pub body_shape: String,
}
impl RemoteError {
    pub fn message(&self) -> String {
        let help = match self.code.as_str() {
            "subscription_sharing_usage_limit_exceeded" => {
                "ChatGPT usage limit reached. Open Manage usage to check your plan or app limit."
            }
            "subscription_sharing_user_not_eligible" => {
                "The selected ChatGPT account, workspace or policy does not allow plan usage."
            }
            "subscription_sharing_usage_unavailable" | "subscription_sharing_user_unavailable" => {
                "ChatGPT plan usage is temporarily unavailable. Retry deliberately later."
            }
            "subscription_sharing_unsupported_capability" => {
                "The selected model or request capability is unavailable for ChatGPT plan usage."
            }
            "invalid_client" | "unauthorized_client" => {
                "ChatGPT did not accept the app registration. Check the sign-in setup."
            }
            "invalid_scope" | "invalid_target" => {
                "ChatGPT did not accept the requested permissions or resource."
            }
            "invalid_grant"
            | "invalid_refresh_token"
            | "token_expired"
            | "refresh_token_expired"
            | "refresh_token_invalidated"
            | "refresh_token_reused" => {
                "This renewable session is no longer usable. Sign in again."
            }
            _ => "OpenAI did not complete this request. Review the connection and usage settings.",
        };
        format!(
            "{help} Status: {}. Code: {}. Parameter: {}. Request: {}. Shape: {}.",
            self.status
                .map(|s| s.to_string())
                .unwrap_or_else(|| "stream".into()),
            self.code,
            self.param.as_deref().unwrap_or("unavailable"),
            self.request_id.as_deref().unwrap_or("unavailable"),
            self.body_shape
        )
    }
    pub fn from_body(
        status: Option<u16>,
        request_id: Option<&str>,
        value: &serde_json::Value,
    ) -> Self {
        let safe = |s: &str| {
            s.len() <= 160
                && s.chars()
                    .all(|c| c.is_ascii_alphanumeric() || "_.:-[]".contains(c))
        };
        let error = value.get("error").unwrap_or(value);
        Self {
            status,
            code: error
                .get("code")
                .and_then(|v| v.as_str())
                .filter(|s| safe(s))
                // OAuth can put a string in `error`. Never echo an arbitrary
                // string, description or provider message into diagnostics.
                .or_else(|| {
                    value.get("error")?.as_str().filter(|s| {
                        matches!(
                            *s,
                            "invalid_request"
                                | "invalid_client"
                                | "invalid_grant"
                                | "unauthorized_client"
                                | "unsupported_grant_type"
                                | "invalid_scope"
                                | "invalid_target"
                                | "access_denied"
                                | "server_error"
                                | "temporarily_unavailable"
                        )
                    })
                })
                .unwrap_or("request_failed")
                .into(),
            param: error
                .get("param")
                .and_then(|v| v.as_str())
                .filter(|s| safe(s))
                .map(str::to_owned),
            request_id: request_id.filter(|s| safe(s)).map(str::to_owned),
            body_shape: if value.get("error").is_some() {
                "error"
            } else if value.get("detail").is_some() {
                "detail"
            } else {
                "other"
            }
            .into(),
        }
    }
}
fn event(data: &str, text: &mut String, completed: &mut Option<Completed>) -> Result<(), String> {
    if data.trim().is_empty() || data.trim() == "[DONE]" {
        return Ok(());
    }
    let value: serde_json::Value =
        serde_json::from_str(data).map_err(|_| "OpenAI returned an invalid streaming event.")?;
    match value["type"].as_str().unwrap_or("") {
        "response.output_text.delta" => {
            if completed.is_some() {
                return Err("The AI stream continued text after completion.".into());
            }
            text.push_str(
                value["delta"]
                    .as_str()
                    .ok_or("OpenAI returned an invalid text event.")?,
            );
            if text.len() > crate::MAX_RESULT {
                return Err("AI output exceeded the local limit; the stream was stopped.".into());
            }
        }
        "response.completed" => {
            if completed.is_some() {
                return Err("The stream returned more than one completed response.".into());
            }
            let response = &value["response"];
            if response["status"] != "completed" {
                return Err("The final AI response was not completed.".into());
            }
            let id = response["id"]
                .as_str()
                .filter(|s| {
                    !s.trim().is_empty() && s.len() <= 200 && !s.chars().any(char::is_control)
                })
                .ok_or("The completed AI response has no valid identifier.")?;
            let model = response["model"]
                .as_str()
                .filter(|s| {
                    !s.trim().is_empty() && s.len() <= 200 && !s.chars().any(char::is_control)
                })
                .ok_or("The completed AI response has no valid model.")?;
            let mut final_text = String::new();
            if let Some(outputs) = response["output"].as_array() {
                for output in outputs {
                    if output["type"] == "message"
                        && let Some(parts) = output["content"].as_array()
                    {
                        for part in parts {
                            if part["type"] == "output_text" {
                                final_text.push_str(
                                    part["text"]
                                        .as_str()
                                        .ok_or("The completed response contains invalid text.")?,
                                );
                            }
                        }
                    }
                }
            }
            if final_text.is_empty() {
                return Err("OpenAI completed without a readable review.".into());
            }
            if final_text.len() > crate::MAX_RESULT || (!text.is_empty() && *text != final_text) {
                return Err("The final AI text did not match its bounded stream.".into());
            }
            *completed = Some(Completed {
                response_id: id.into(),
                model: model.into(),
                text: final_text,
            });
        }
        "response.failed" | "error" => {
            return Err(RemoteError::from_body(
                None,
                None,
                if value.get("response").is_some() {
                    &value["response"]
                } else {
                    &value
                },
            )
            .message());
        }
        "response.incomplete" => {
            return Err(
                "OpenAI returned an incomplete review. No completed result was saved.".into(),
            );
        }
        _ => {}
    }
    Ok(())
}
pub fn read_sse(mut reader: impl BufRead) -> Result<Completed, String> {
    let mut total = 0usize;
    let mut data = String::new();
    let mut text = String::new();
    let mut completed = None;
    loop {
        let mut line = Vec::new();
        let read = std::io::Read::take(&mut reader, (crate::MAX_RESULT + 1) as u64)
            .read_until(b'\n', &mut line)
            .map_err(|_| "The AI connection ended while receiving its stream.")?;
        if read == 0 {
            break;
        }
        total += read;
        if total > 4 * crate::MAX_RESULT || line.len() > crate::MAX_RESULT {
            return Err("The AI stream exceeded its local limits.".into());
        }
        let line = std::str::from_utf8(&line)
            .map_err(|_| "The AI stream contained invalid UTF-8.")?
            .trim_end_matches(['\r', '\n']);
        if line.is_empty() {
            event(&data, &mut text, &mut completed)?;
            data.clear();
        } else if let Some(next) = line.strip_prefix("data:") {
            if !data.is_empty() {
                data.push('\n');
            }
            data.push_str(next.strip_prefix(' ').unwrap_or(next));
            if data.len() > crate::MAX_RESULT {
                return Err("The AI event exceeded its local limit.".into());
            }
        }
    }
    if !data.is_empty() {
        event(&data, &mut text, &mut completed)?;
    }
    completed
        .ok_or("The stream ended before response.completed. No completed result was saved.".into())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn oauth_error_strings_are_allowlisted_and_descriptions_stay_private() {
        for (value, expected) in [
            ("invalid_grant", "invalid_grant"),
            ("invalid_client", "invalid_client"),
            ("invalid_request", "invalid_request"),
            ("private_value", "request_failed"),
        ] {
            let e = RemoteError::from_body(
                Some(400),
                None,
                &serde_json::json!({"error":value,"error_description":"private description"}),
            );
            assert_eq!(e.code, expected);
            assert!(!e.message().contains("private"));
        }
    }
    #[test]
    fn stream_must_finish_and_late_limits_never_become_success() {
        let delta =
            "data: {\"type\":\"response.output_text.delta\",\"delta\":\"Synthetic result\"}\n\n";
        let terminal = "data: {\"type\":\"response.completed\",\"response\":{\"status\":\"completed\",\"id\":\"resp_fixture\",\"model\":\"fixture-model\",\"output\":[{\"type\":\"message\",\"content\":[{\"type\":\"output_text\",\"text\":\"Synthetic result\"}]}]}}\n\n";
        assert!(read_sse(delta.as_bytes()).is_err());
        assert_eq!(
            read_sse(format!("{delta}{terminal}").as_bytes())
                .unwrap()
                .text,
            "Synthetic result"
        );
        assert!(read_sse(format!("{delta}data: {{\"type\":\"response.failed\",\"response\":{{\"error\":{{\"code\":\"subscription_sharing_usage_limit_exceeded\"}}}}}}\n\n").as_bytes()).unwrap_err().contains("usage limit"));
        assert!(read_sse(format!("{terminal}{terminal}").as_bytes()).is_err());
    }
    #[test]
    fn diagnostics_do_not_repeat_remote_messages_or_credentials() {
        let e = RemoteError::from_body(
            Some(401),
            Some("req_fixture"),
            &serde_json::json!({"error":{"code":"invalid_grant","message":"secret-token-do-not-log"}}),
        );
        assert!(e.message().contains("Sign in again"));
        assert!(!e.message().contains("secret-token"));
        assert_eq!(e.status, Some(401));
    }
}
