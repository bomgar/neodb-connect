//! Results of executing SQL: columns, pages of rows, outcomes and errors.

use serde::Serialize;

/// How a column's values should be shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ColumnKind {
    Number,
    Bool,
    Text,
    Json,
    Binary,
    Temporal,
}

/// A column of a result set.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResultColumn {
    pub name: String,
    /// The database's type name (e.g. `int4`, `text`); empty when unknown.
    pub data_type: String,
    pub kind: ColumnKind,
}

/// A cell as the database formats it; `None` is SQL `NULL`. Numbers are text so
/// no precision is lost on the way to the UI.
pub type Cell = Option<String>;

/// Cells longer than this many characters are cut (the grid is for looking, not
/// for transferring huge values).
pub const MAX_CELL_CHARS: usize = 10_000;

/// Largest allowed page size.
pub const MAX_PAGE_SIZE: usize = 10_000;

/// Cuts `text` to [`MAX_CELL_CHARS`] characters, marking the cut with `…`.
#[must_use]
pub fn clip(mut text: String) -> String {
    if let Some((index, _)) = text.char_indices().nth(MAX_CELL_CHARS) {
        text.truncate(index);
        text.push('…');
    }
    text
}

/// Formats bytes like PostgreSQL's `bytea` hex output (`\x0aff`), clipped.
#[must_use]
pub fn hex(bytes: &[u8]) -> String {
    use std::fmt::Write as _;
    let shown = &bytes[..bytes.len().min(MAX_CELL_CHARS / 2)];
    let mut text = String::with_capacity(2 + shown.len() * 2);
    text.push_str("\\x");
    for b in shown {
        let _ = write!(text, "{b:02x}");
    }
    if shown.len() < bytes.len() {
        text.push('…');
    }
    text
}

/// A page of rows; `more` says whether further rows can be fetched.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Page {
    pub rows: Vec<Vec<Cell>>,
    pub more: bool,
}

/// What executing one statement produced.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    rename_all = "camelCase",
    rename_all_fields = "camelCase",
    tag = "type"
)]
pub enum Outcome {
    /// A result set: its columns and the first page.
    Rows {
        columns: Vec<ResultColumn>,
        page: Page,
    },
    /// A statement without a result set.
    Done {
        /// The statement's command, e.g. `INSERT` or `CREATE`.
        command: String,
        /// Rows changed, for commands where that is meaningful.
        rows_affected: Option<u64>,
    },
}

/// An error from executing a statement.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{message}")]
pub struct ExecError {
    pub message: String,
    /// Byte offset into the statement text the database points at, if any.
    pub position: Option<usize>,
}

impl ExecError {
    #[must_use]
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            position: None,
        }
    }
}

impl From<super::DbError> for ExecError {
    fn from(err: super::DbError) -> Self {
        Self::new(err.0)
    }
}

/// How serious a problem found by [`check`](super::Session::check) is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    /// The statement cannot be parsed.
    Error,
    /// It parses, but something else is off (e.g. an unknown table), which may be
    /// fine once earlier statements have run.
    Warning,
}

/// A problem with a statement, found without running it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub message: String,
    /// Byte offset into the statement text, if the database points somewhere.
    pub position: Option<usize>,
    pub severity: Severity,
}

/// The command of a statement: its first word, uppercased (`SQL` if it does not
/// start with a word).
#[must_use]
pub fn command_of(sql: &str) -> String {
    let word: String = sql
        .trim_start()
        .chars()
        .take_while(char::is_ascii_alphabetic)
        .collect();
    if word.is_empty() {
        "SQL".to_owned()
    } else {
        word.to_ascii_uppercase()
    }
}

/// Whether "rows affected" means something for `command`.
#[must_use]
pub fn counts_rows(command: &str) -> bool {
    matches!(
        command,
        "INSERT" | "UPDATE" | "DELETE" | "MERGE" | "COPY" | "WITH" | "REPLACE"
    )
}

/// Clamps a requested page size to `1..=MAX_PAGE_SIZE`.
#[must_use]
pub fn page_size(requested: usize) -> usize {
    requested.clamp(1, MAX_PAGE_SIZE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_keeps_short_and_cuts_long_text() {
        assert_eq!(clip("abc".into()), "abc");
        let long = "ä".repeat(MAX_CELL_CHARS + 5);
        let clipped = clip(long);
        assert_eq!(clipped.chars().count(), MAX_CELL_CHARS + 1);
        assert!(clipped.ends_with('…'));
        assert_eq!(clip("x".repeat(MAX_CELL_CHARS)).len(), MAX_CELL_CHARS);
    }

    #[test]
    fn hex_formats_and_clips() {
        assert_eq!(hex(&[0x0a, 0xff]), "\\x0aff");
        assert_eq!(hex(&[]), "\\x");
        let big = vec![1u8; MAX_CELL_CHARS];
        let text = hex(&big);
        assert!(text.ends_with('…'));
        assert_eq!(text.len(), 2 + MAX_CELL_CHARS + '…'.len_utf8());
    }

    #[test]
    fn commands() {
        assert_eq!(command_of("  insert into t"), "INSERT");
        assert_eq!(command_of("Create table t"), "CREATE");
        assert_eq!(command_of("(select 1)"), "SQL");
        assert!(counts_rows("UPDATE"));
        assert!(!counts_rows("CREATE"));
    }

    #[test]
    fn page_sizes_are_clamped() {
        assert_eq!(page_size(0), 1);
        assert_eq!(page_size(500), 500);
        assert_eq!(page_size(1_000_000), MAX_PAGE_SIZE);
    }

    #[test]
    fn outcomes_serialize_tagged_camel_case() {
        let done = Outcome::Done {
            command: "INSERT".into(),
            rows_affected: Some(2),
        };
        let json = serde_json::to_value(&done).unwrap();
        assert_eq!(json["type"], "done");
        assert_eq!(json["rowsAffected"], 2);
        let rows = Outcome::Rows {
            columns: vec![ResultColumn {
                name: "a".into(),
                data_type: "int4".into(),
                kind: ColumnKind::Number,
            }],
            page: Page {
                rows: vec![vec![Some("1".into()), None]],
                more: true,
            },
        };
        let json = serde_json::to_value(&rows).unwrap();
        assert_eq!(json["type"], "rows");
        assert_eq!(json["columns"][0]["dataType"], "int4");
        assert_eq!(json["page"]["rows"][0][1], serde_json::Value::Null);
    }

    #[test]
    fn exec_error_from_db_error() {
        let err: ExecError = super::super::DbError("boom".into()).into();
        assert_eq!(err, ExecError::new("boom"));
        assert_eq!(err.to_string(), "boom");
    }
}
