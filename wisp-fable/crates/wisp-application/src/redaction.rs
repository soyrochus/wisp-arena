//! Credential redaction layer (`WISP-TS-SEC-005`, `WISP-SEC-DATA-007`).
//!
//! Applied to every activity summary/detail and every user-visible error
//! before it leaves the application core. No complete credential,
//! authorisation header, or token may survive this pass.

/// Token-ish prefixes that are always secrets when followed by a body.
const SECRET_PREFIXES: &[&str] = &[
    "ghp_",          // GitHub personal access token
    "gho_",          // GitHub OAuth token
    "ghu_",          // GitHub user-to-server
    "ghs_",          // GitHub server-to-server
    "ghr_",          // GitHub refresh token
    "github_pat_",   // fine-grained PAT
    "sk-",           // generic API secret style
    "xoxb-",         // bot tokens
    "xoxp-",
    "AKIA",          // AWS access key id
];

/// Header-style markers whose following value is a secret.
const VALUE_MARKERS: &[&str] = &["Bearer ", "Authorization: ", "token=", "api_key="];

const REPLACEMENT: &str = "«redacted»";

fn is_token_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.' || c == '+' || c == '/'
}

/// Redact secrets from free text.
#[must_use]
pub fn redact_text(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    'outer: while !rest.is_empty() {
        // Find the earliest match among all patterns.
        let mut earliest: Option<(usize, usize)> = None; // (start, secret_body_start)
        for prefix in SECRET_PREFIXES {
            if let Some(pos) = rest.find(prefix) {
                let candidate = (pos, pos); // whole token including prefix is secret
                if earliest.is_none_or(|(e, _)| pos < e) {
                    // Require at least a few token chars after the prefix to
                    // avoid redacting prose like "sk-".
                    let after = &rest[pos + prefix.len()..];
                    if after.chars().take(4).filter(|c| is_token_char(*c)).count() >= 4 {
                        earliest = Some(candidate);
                    }
                }
            }
        }
        for marker in VALUE_MARKERS {
            if let Some(pos) = rest.find(marker) {
                let body = pos + marker.len();
                let after = &rest[body..];
                if after.chars().take(4).filter(|c| is_token_char(*c)).count() >= 4
                    && earliest.is_none_or(|(e, _)| pos < e)
                {
                    earliest = Some((pos, body));
                }
            }
        }
        let Some((start, body_start)) = earliest else {
            out.push_str(rest);
            break 'outer;
        };
        // Keep everything before the secret; keep marker text (it is not
        // secret itself), drop the token body.
        out.push_str(&rest[..body_start.max(start)]);
        if body_start > start {
            // marker case: text up to body_start already pushed
        } else {
            // prefix case: nothing of the token is kept
        }
        out.push_str(REPLACEMENT);
        let tail = &rest[body_start.max(start)..];
        let consumed = tail.chars().take_while(|c| is_token_char(*c)).map(char::len_utf8).sum::<usize>();
        rest = &tail[consumed..];
    }
    out
}

/// Redact secrets inside a JSON value (strings only, recursively).
#[must_use]
pub fn redact_json(value: &serde_json::Value) -> serde_json::Value {
    match value {
        serde_json::Value::String(s) => serde_json::Value::String(redact_text(s)),
        serde_json::Value::Array(items) => {
            serde_json::Value::Array(items.iter().map(redact_json).collect())
        }
        serde_json::Value::Object(map) => serde_json::Value::Object(
            map.iter()
                .map(|(k, v)| {
                    // Keys that obviously hold secrets are fully masked.
                    let lower = k.to_lowercase();
                    if lower.contains("token")
                        || lower.contains("secret")
                        || lower.contains("password")
                        || lower.contains("api_key")
                        || lower.contains("apikey")
                    {
                        (k.clone(), serde_json::Value::String(REPLACEMENT.into()))
                    } else {
                        (k.clone(), redact_json(v))
                    }
                })
                .collect(),
        ),
        other => other.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn github_tokens_are_redacted() {
        let text = "auth failed for ghp_AbCd1234EfGh5678IjKl9012MnOp3456QrSt while connecting";
        let redacted = redact_text(text);
        assert!(!redacted.contains("ghp_AbCd"), "{redacted}");
        assert!(redacted.contains("«redacted»"));
        assert!(redacted.contains("while connecting"));
    }

    #[test]
    fn bearer_headers_are_redacted() {
        let redacted = redact_text("request sent Authorization: Bearer abc123def456 today");
        assert!(!redacted.contains("abc123def456"), "{redacted}");
        assert!(redacted.contains("today"));
    }

    #[test]
    fn fine_grained_pat_is_redacted() {
        let redacted = redact_text("github_pat_11ABCDEFG0123456789_abcdefghij");
        assert_eq!(redacted, "«redacted»");
    }

    #[test]
    fn ordinary_text_untouched() {
        let text = "Read 2 files and wrote reports/summary.md in 1.2 s";
        assert_eq!(redact_text(text), text);
    }

    #[test]
    fn json_secret_keys_are_masked() {
        let value = serde_json::json!({
            "path": "a/b.txt",
            "token": "some-plain-value",
            "nested": { "api_key": "x", "note": "fine" }
        });
        let redacted = redact_json(&value);
        assert_eq!(redacted["token"], "«redacted»");
        assert_eq!(redacted["nested"]["api_key"], "«redacted»");
        assert_eq!(redacted["nested"]["note"], "fine");
        assert_eq!(redacted["path"], "a/b.txt");
    }
}
