//! Diagnostics of a document: live check results (cached by statement text) and
//! the last execution failure, combined into what is published.

use crate::execute::{Problem, Severity, statement_diagnostic};
use crate::position::Encoding;
use querymoon_db::split::{Dialect, split};
use std::collections::{HashMap, HashSet};
use tower_lsp_server::ls_types::{Diagnostic, DiagnosticSeverity};

/// A statement that failed when it was run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunFailure {
    /// The statement's text; the failure shows while this text is in the document.
    pub sql: String,
    pub message: String,
    pub position: Option<usize>,
}

/// Diagnostic state of one document.
#[derive(Debug, Default)]
pub struct DocumentDiagnostics {
    /// Bumped on every change; a scheduled check only publishes if it is current.
    pub generation: u64,
    /// Check results by statement text (`None`: no problem).
    pub checked: HashMap<String, Option<Problem>>,
    pub run_failure: Option<RunFailure>,
}

impl DocumentDiagnostics {
    /// Statement texts in `text` that have not been checked yet (each once).
    #[must_use]
    pub fn unchecked(&self, text: &str, dialect: Dialect) -> Vec<String> {
        let mut seen = HashSet::new();
        split(text, dialect)
            .iter()
            .map(|s| s.text(text).to_owned())
            .filter(|sql| !self.checked.contains_key(sql) && seen.insert(sql.clone()))
            .collect()
    }

    /// Forgets results of statements no longer in `text`, and a run failure whose
    /// statement was edited away.
    pub fn prune(&mut self, text: &str, dialect: Dialect) {
        let present: HashSet<&str> = split(text, dialect).iter().map(|s| s.text(text)).collect();
        self.checked.retain(|sql, _| present.contains(sql.as_str()));
        if self
            .run_failure
            .as_ref()
            .is_some_and(|f| !present.contains(f.sql.as_str()))
        {
            self.run_failure = None;
        }
    }

    /// The diagnostics to publish for `text`: the run failure where its statement
    /// is, and check results for the other statements.
    #[must_use]
    pub fn compose(&self, text: &str, dialect: Dialect, encoding: Encoding) -> Vec<Diagnostic> {
        split(text, dialect)
            .iter()
            .filter_map(|statement| {
                let sql = statement.text(text);
                let start = statement.range.start;
                if let Some(failure) = self.run_failure.as_ref().filter(|f| f.sql == sql) {
                    return Some(statement_diagnostic(
                        text,
                        start,
                        sql.len(),
                        &failure.message,
                        failure.position,
                        DiagnosticSeverity::ERROR,
                        encoding,
                    ));
                }
                let problem = self.checked.get(sql)?.as_ref()?;
                Some(statement_diagnostic(
                    text,
                    start,
                    sql.len(),
                    &problem.message,
                    problem.position,
                    match problem.severity {
                        Severity::Error => DiagnosticSeverity::ERROR,
                        Severity::Warning => DiagnosticSeverity::WARNING,
                    },
                    encoding,
                ))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tower_lsp_server::ls_types::{Position, Range};

    const TEXT: &str = "select 1;\nselect * frm t;\nselect x from missing;\n";

    #[allow(clippy::unnecessary_wraps)] // Check results are optional; this builds one.
    fn problem(message: &str, position: Option<usize>, severity: Severity) -> Option<Problem> {
        Some(Problem {
            message: message.into(),
            position,
            severity,
        })
    }

    #[test]
    fn lists_unchecked_statements_once() {
        let mut state = DocumentDiagnostics::default();
        let text = "select 1; select 1; select 2";
        assert_eq!(
            state.unchecked(text, Dialect::Postgres),
            ["select 1", "select 2"]
        );
        state.checked.insert("select 1".into(), None);
        assert_eq!(state.unchecked(text, Dialect::Postgres), ["select 2"]);
    }

    #[test]
    fn composes_check_results_with_severities() {
        let mut state = DocumentDiagnostics::default();
        state.checked.insert("select 1".into(), None);
        state.checked.insert(
            "select * frm t".into(),
            problem("syntax error", Some(9), Severity::Error),
        );
        state.checked.insert(
            "select x from missing".into(),
            problem("relation does not exist", None, Severity::Warning),
        );
        let diagnostics = state.compose(TEXT, Dialect::Postgres, Encoding::Utf8);
        assert_eq!(diagnostics.len(), 2);
        assert_eq!(diagnostics[0].severity, Some(DiagnosticSeverity::ERROR));
        assert_eq!(
            diagnostics[0].range,
            Range::new(Position::new(1, 9), Position::new(1, 12))
        );
        assert_eq!(diagnostics[1].severity, Some(DiagnosticSeverity::WARNING));
        assert_eq!(
            diagnostics[1].range,
            Range::new(Position::new(2, 0), Position::new(2, 21))
        );
    }

    #[test]
    fn run_failures_follow_their_statement_and_win() {
        let mut state = DocumentDiagnostics::default();
        state.checked.insert(
            "select * frm t".into(),
            problem("check says", Some(9), Severity::Error),
        );
        state.run_failure = Some(RunFailure {
            sql: "select * frm t".into(),
            message: "run says".into(),
            position: Some(9),
        });
        // Lines inserted above: the failure moves along.
        let moved = format!("-- new line\n{TEXT}");
        let diagnostics = state.compose(&moved, Dialect::Postgres, Encoding::Utf8);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].message, "run says");
        assert_eq!(diagnostics[0].range.start, Position::new(2, 9));
        // Editing the statement drops the failure and its stale check result.
        let edited = TEXT.replace("frm", "from");
        state.prune(&edited, Dialect::Postgres);
        assert_eq!(state.run_failure, None);
        assert!(!state.checked.contains_key("select * frm t"));
        assert_eq!(
            state.compose(&edited, Dialect::Postgres, Encoding::Utf8),
            []
        );
        // Unchanged statements keep their results.
        state.checked.insert("select 1".into(), None);
        state.prune(&edited, Dialect::Postgres);
        assert!(state.checked.contains_key("select 1"));
    }
}
