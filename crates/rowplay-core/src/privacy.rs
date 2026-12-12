// SPDX-License-Identifier: GPL-3.0-or-later
//! The Concept2 share-link check and the log redaction.
//!
//! All code that logs user data must use [`redact`] or [`PrivacySafeLogger`].

use std::fmt::Display;
use std::sync::LazyLock;

use regex::Regex;

/// The Concept2 privacy level that makes a workout public.
const PUBLIC_PRIVACY: &str = "everyone";

/// The text that replaces sensitive content.
pub const REDACTED: &str = "[REDACTED]";

/// The maximum input length, in characters. [`redact`] truncates longer input
/// before the regex pass, so that hostile input cannot make it slow.
pub const MAX_REDACT_INPUT_CHARS: usize = 16_384;
const TRUNCATED_MARKER: &str = " [TRUNCATED]";

/// Returns true if a public share link can show the workout.
///
/// A public link is permitted only if the trimmed Concept2 `privacy` value is
/// `everyone`, in upper or lower case. All other values, and no value, are
/// not public, thus the athlete's preference always applies.
#[must_use]
pub fn is_publicly_shareable(privacy: Option<&str>) -> bool {
    privacy.is_some_and(|value| value.trim().eq_ignore_ascii_case(PUBLIC_PRIVACY))
}

struct RedactionRule {
    regex: Regex,
    replacement: &'static str,
}

static RULES: LazyLock<Vec<RedactionRule>> = LazyLock::new(|| {
    let specs: [(&str, &str); 11] = [
        // A Concept2 API token: a hex string of 32 characters or more.
        (r"(?i)\b[a-f0-9]{32,}\b", REDACTED),
        // The sealed session cookies.
        (r"(?i)rp_tok=[^;]+", REDACTED),
        (r"(?i)session=[^;]+", REDACTED),
        // An `Authorization: Bearer` header.
        (r"(?i)Authorization:\s*Bearer\s+\S+", REDACTED),
        (r"(?i)SESSION_SECRET[=:]\s*\S+", REDACTED),
        // The cookie headers.
        (r"(?i)(Cookie|Set-Cookie):\s*[^\n]+", "${1}: [REDACTED]"),
        // A credential in JSON. The key stays and the value goes.
        (
            r#"(?i)("(?:token|access_token|refresh_token|id_token|client_secret|password)"\s*:\s*")(?:\\.|[^"\\])*(")"#,
            "${1}[REDACTED]${2}",
        ),
        // A credential in a query or a form, for example `token=`.
        (
            r"(?i)\b(token|access_token|refresh_token|id_token|client_secret|password)\s*=\s*[^\s&]+",
            "${1}=[REDACTED]",
        ),
        // A workout payload: a JSON object or array of 100 units or more, with
        // one level of nesting.
        (r"\{(?:[^{}]|\{[^{}]*\}){100,}\}", REDACTED),
        (r"\[(?:[^\[\]]|\[[^\[\]]*\]){100,}\]", REDACTED),
        // A debug dump of workout detail on many lines.
        (
            r"(?i)workoutDetail:\s*\{[\s\S]*?\b(?:strokes|splits)\b[\s\S]*?\}",
            REDACTED,
        ),
    ];
    specs
        .into_iter()
        .map(|(pattern, replacement)| RedactionRule {
            regex: Regex::new(pattern).expect("redaction pattern compiles"),
            replacement,
        })
        .collect()
});

/// Replaces the sensitive content of a string with [`REDACTED`].
///
/// A second call on the result changes nothing. The function truncates and
/// marks input of more than [`MAX_REDACT_INPUT_CHARS`] characters.
#[must_use]
pub fn redact(input: &str) -> String {
    let mut result: String = if input.chars().count() > MAX_REDACT_INPUT_CHARS {
        let mut truncated: String = input.chars().take(MAX_REDACT_INPUT_CHARS).collect();
        truncated.push_str(TRUNCATED_MARKER);
        truncated
    } else {
        input.to_owned()
    };
    for rule in RULES.iter() {
        if let std::borrow::Cow::Owned(replaced) = rule.regex.replace_all(&result, rule.replacement)
        {
            result = replaced;
        }
    }
    result
}

/// Redacts the `Display` text of a value.
#[must_use]
pub fn redact_display(value: &dyn Display) -> String {
    redact(&value.to_string())
}

/// Redacts a message and each argument, then joins them with spaces.
#[must_use]
pub fn format_privacy_safe_log_message(message: &str, args: &[&dyn Display]) -> String {
    let mut parts = Vec::with_capacity(args.len() + 1);
    parts.push(redact(message));
    parts.extend(args.iter().map(|arg| redact_display(*arg)));
    parts.join(" ")
}

/// The severity of a log line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LogLevel {
    /// An expected event.
    Info,
    /// A fault from which the app can recover.
    Warn,
    /// A failure.
    Error,
}

impl LogLevel {
    /// Returns the label in upper case.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            LogLevel::Info => "INFO",
            LogLevel::Warn => "WARN",
            LogLevel::Error => "ERROR",
        }
    }
}

/// The destination of redacted log lines.
///
/// The core crate does no I/O, thus the platform crate supplies the sink. A
/// backend object logs from the thread that calls it, thus a sink must be
/// `Send + Sync`.
pub trait LogSink: Send + Sync {
    /// Receives one redacted line.
    fn write(&self, level: LogLevel, category: &str, message: &str);
}

/// A logger that redacts each message and argument before it gives the line
/// to its sink.
pub struct PrivacySafeLogger<'a> {
    category: String,
    sink: &'a dyn LogSink,
}

impl<'a> PrivacySafeLogger<'a> {
    /// Makes a logger for a category, for example `sync`, `token` or `cache`.
    pub fn new(category: impl Into<String>, sink: &'a dyn LogSink) -> Self {
        PrivacySafeLogger {
            category: category.into(),
            sink,
        }
    }

    /// Logs an error with redacted arguments.
    pub fn error(&self, message: &str, args: &[&dyn Display]) {
        self.sink.write(
            LogLevel::Error,
            &self.category,
            &format_privacy_safe_log_message(message, args),
        );
    }

    /// Logs an information line with redacted arguments.
    pub fn info(&self, message: &str, args: &[&dyn Display]) {
        self.sink.write(
            LogLevel::Info,
            &self.category,
            &format_privacy_safe_log_message(message, args),
        );
    }

    /// Logs a warning with redacted arguments.
    pub fn warn(&self, message: &str, args: &[&dyn Display]) {
        self.sink.write(
            LogLevel::Warn,
            &self.category,
            &format_privacy_safe_log_message(message, args),
        );
    }
}

/// A sink in memory, for tests.
#[derive(Debug, Default)]
pub struct MemorySink {
    lines: std::sync::Mutex<Vec<(LogLevel, String, String)>>,
}

impl MemorySink {
    /// Returns the received lines as `(level, category, message)`.
    #[must_use]
    pub fn lines(&self) -> Vec<(LogLevel, String, String)> {
        self.lines.lock().expect("sink lock").clone()
    }
}

impl LogSink for MemorySink {
    fn write(&self, level: LogLevel, category: &str, message: &str) {
        self.lines.lock().expect("sink lock").push((
            level,
            category.to_owned(),
            message.to_owned(),
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_everyone_is_shareable() {
        assert!(is_publicly_shareable(Some("everyone")));
        for level in ["logged_in", "partners", "private"] {
            assert!(!is_publicly_shareable(Some(level)));
        }
        assert!(!is_publicly_shareable(None));
        assert!(!is_publicly_shareable(Some("")));
        assert!(!is_publicly_shareable(Some("public")));
        assert!(!is_publicly_shareable(Some("everybody")));
        assert!(!is_publicly_shareable(Some("some_random_value")));
        assert!(is_publicly_shareable(Some(" everyone ")));
        assert!(is_publicly_shareable(Some("EVERYONE")));
        assert!(is_publicly_shareable(Some("Everyone")));
    }

    #[test]
    fn returns_value_unchanged_when_nothing_matches() {
        assert_eq!(redact("Workout sync completed"), "Workout sync completed");
        assert_eq!(
            redact("D1 query failed: no such table: workouts"),
            "D1 query failed: no such table: workouts"
        );
        assert_eq!(
            redact("Normal log message with no secrets"),
            "Normal log message with no secrets"
        );
    }

    #[test]
    fn redacts_web_patterns() {
        assert_eq!(
            redact("Token: abcdef0123456789abcdef0123456789"),
            format!("Token: {REDACTED}")
        );
        let cookie = redact("rp_tok=sealed-value-here; path=/");
        assert!(cookie.contains(REDACTED) && !cookie.contains("sealed-value-here"));
        assert!(redact("Authorization: Bearer token123abc").contains(REDACTED));
        assert!(redact("SESSION_SECRET=my-secret-key").contains(REDACTED));
        let payload = r#"{"workouts":[{"id":1,"date":"2026-01-01","sport":"rower","distance":2000,"time":480,"pace":120,"hasStrokeData":false,"strokes":[]}]}"#;
        let result = redact(payload);
        assert!(result.contains(REDACTED));
        assert!(!result.contains("strokes"));
        assert_eq!(redact_display(&42), "42");
    }

    #[test]
    fn redacts_hex_tokens() {
        let result = redact("Token is abcdef1234567890abcdef1234567890 here");
        assert!(result.contains(REDACTED) && !result.contains("abcdef1234567890abcdef1234567890"));
        assert_eq!(redact("abcdef1234567890abcdef1234567890abcdef"), REDACTED);
        assert_eq!(redact("abc123"), "abc123");
    }

    #[test]
    fn redacts_bearer_headers() {
        let result = redact("Authorization: Bearer abcdef1234567890abcdef1234567890");
        assert!(result.contains(REDACTED) && !result.contains("Bearer"));
        assert!(redact("authorization: bearer mytokenvalue").contains(REDACTED));
    }

    #[test]
    fn redacts_json_credential_values() {
        assert_eq!(
            redact(r#"{"token": "super-secret-value-12345"}"#),
            r#"{"token": "[REDACTED]"}"#
        );
        assert_eq!(
            redact(r#"{"access_token": "super-secret-value-12345"}"#),
            r#"{"access_token": "[REDACTED]"}"#
        );
        assert_eq!(
            redact(r#"{"refresh_token": "refresh-12345"}"#),
            r#"{"refresh_token": "[REDACTED]"}"#
        );
        assert_eq!(
            redact(r#"{"client_secret": "secret-abc"}"#),
            r#"{"client_secret": "[REDACTED]"}"#
        );
        assert_eq!(
            redact(r#"{"id_token": "eyJhbGciOiJSUzI1NiJ9"}"#),
            r#"{"id_token": "[REDACTED]"}"#
        );
        assert_eq!(
            redact(r#"{"password": "hunter2"}"#),
            r#"{"password": "[REDACTED]"}"#
        );
        let escaped = redact(r#"{"password": "abc\"def", "safe": "visible"}"#);
        assert_eq!(escaped, r#"{"password": "[REDACTED]", "safe": "visible"}"#);
    }

    #[test]
    fn redacts_large_json_blobs_but_not_small_ones() {
        let payload = "x".repeat(200);
        assert_eq!(redact(&format!("{{\"{payload}\": \"value\"}}")), REDACTED);
        let items: Vec<String> = (0..20)
            .map(|i| format!(r#"{{"id": {i}, "name": "workout-{i}"}}"#))
            .collect();
        let array = format!("[{}]", items.join(","));
        assert!(array.len() > 100);
        assert_eq!(redact(&array), REDACTED);
        assert_eq!(redact(r#"{"key": "value"}"#), r#"{"key": "value"}"#);
    }

    #[test]
    fn redacts_cookie_headers() {
        let cookie = redact("Cookie: session_id=abcdef1234567890abcdef1234567890");
        assert!(
            cookie.contains(REDACTED)
                && !cookie.contains("session_id=abcdef1234567890abcdef1234567890")
        );
        let set_cookie = redact("Set-Cookie: auth_token=supersecretvalue123; Path=/");
        assert!(set_cookie.contains(REDACTED) && !set_cookie.contains("supersecretvalue123"));
    }

    #[test]
    fn redacts_query_and_form_credentials() {
        let cases = [
            (
                "https://api.example.com/callback?token=abcdef1234567890&state=xyz",
                "abcdef1234567890",
            ),
            (
                "access_token=supersecrettokenvalue12345",
                "supersecrettokenvalue12345",
            ),
            ("refresh_token=refresh-abc12345", "refresh-abc12345"),
            ("client_secret=secret-value-xyz", "secret-value-xyz"),
            (
                "id_token=eyJhbGciOiJSUzI1NiJ9.payload",
                "eyJhbGciOiJSUzI1NiJ9.payload",
            ),
            ("password=hunter2", "hunter2"),
        ];
        for (input, secret) in cases {
            let result = redact(input);
            assert!(result.contains(REDACTED), "{input}");
            assert!(!result.contains(secret), "{input}");
        }
    }

    #[test]
    fn redaction_is_idempotent_and_bounded() {
        let once = redact("Token: abcdef1234567890abcdef1234567890");
        assert_eq!(redact(&once), once);
        assert_eq!(redact(REDACTED), REDACTED);
        let long = "z".repeat(16_385);
        assert_eq!(redact(&long), format!("{} [TRUNCATED]", "z".repeat(16_384)));
        let multi = redact(
            "Token abcdef1234567890abcdef1234567890 and Authorization: Bearer 1234567890abcdef1234567890abcdef",
        );
        assert!(!multi.contains("abcdef1234567890abcdef1234567890"));
        assert!(!multi.contains("1234567890abcdef1234567890abcdef"));
        assert!(multi.matches(REDACTED).count() >= 2);
    }

    #[test]
    fn logger_redacts_message_and_arguments() {
        let formatted = format_privacy_safe_log_message(
            "Sync failed: Authorization: Bearer abcdef1234567890abcdef1234567890",
            &[],
        );
        assert!(
            !formatted.contains("abcdef1234567890abcdef1234567890") && formatted.contains(REDACTED)
        );
        let formatted_token =
            format_privacy_safe_log_message("Token value:", &[&"abcdef1234567890abcdef1234567890"]);
        assert!(
            !formatted_token.contains("abcdef1234567890abcdef1234567890")
                && formatted_token.contains(REDACTED)
        );

        let sink = MemorySink::default();
        let logger = PrivacySafeLogger::new("test", &sink);
        logger.error("Token value:", &[&"abcdef1234567890abcdef1234567890"]);
        logger.warn(
            "Auth header:",
            &[&"Authorization: Bearer abcdef1234567890abcdef1234567890"],
        );
        logger.error("Sync failed", &[&"abcdef0123456789abcdef0123456789"]);
        let lines = sink.lines();
        assert_eq!(lines.len(), 3);
        assert_eq!(lines[0].0, LogLevel::Error);
        assert_eq!(lines[1].0, LogLevel::Warn);
        assert!(
            lines
                .iter()
                .all(|(_, category, msg)| category == "test" && !msg.contains("abcdef"))
        );
        assert_eq!(lines[2].2, format!("Sync failed {REDACTED}"));
    }
}
