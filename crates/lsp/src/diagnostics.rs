//! Diagnostics of a document: live check results (cached by statement text) and
//! the last execution failure (kept by byte range), combined into what is published.

use crate::execute::{Problem, Severity, statement_diagnostic};
use crate::position::Encoding;
use querymoon_db::split::{Dialect, split};
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use tower_lsp_server::ls_types::{Diagnostic, DiagnosticSeverity};

/// SQL that failed when it was run: a whole statement or part of a selection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunFailure {
    /// Where the SQL is in the document (bytes); follows edits around it.
    pub range: Range<usize>,
    /// The SQL's text; the failure shows while `range` still holds exactly this.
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
    /// Bumped when the check results are thrown away (the schema may have
    /// changed); a check started in an older epoch must not store its results.
    pub epoch: u64,
    pub run_failure: Option<RunFailure>,
}

/// Where `range` of `old` is in `new`, if the text in it was not touched by the edit
/// that turned `old` into `new` (the edit is taken to be the span between their
/// common prefix and suffix).
#[must_use]
pub fn remap(range: &Range<usize>, old: &str, new: &str) -> Option<Range<usize>> {
    let (old_bytes, new_bytes) = (old.as_bytes(), new.as_bytes());
    let prefix = old_bytes
        .iter()
        .zip(new_bytes)
        .take_while(|(a, b)| a == b)
        .count();
    let max_suffix = old.len().min(new.len()) - prefix;
    let suffix = old_bytes
        .iter()
        .rev()
        .zip(new_bytes.iter().rev())
        .take(max_suffix)
        .take_while(|(a, b)| a == b)
        .count();
    if range.start > range.end || range.end > old.len() {
        None
    } else if range.end <= prefix {
        Some(range.clone())
    } else if range.start >= old.len() - suffix {
        let shift = |at: usize| at + new.len() - old.len();
        Some(shift(range.start)..shift(range.end))
    } else {
        None
    }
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

    /// Throws the check results away (the schema may have changed); checks still
    /// in flight will not store theirs.
    pub fn invalidate_checks(&mut self) {
        self.checked.clear();
        self.epoch += 1;
    }

    /// Stores results of a check started in `epoch`, unless they went stale since.
    pub fn store_checked(
        &mut self,
        epoch: u64,
        results: impl IntoIterator<Item = (String, Option<Problem>)>,
    ) {
        if epoch == self.epoch {
            self.checked.extend(results);
        }
    }

    /// The document changed from `old` to `new`: the run failure follows the edit,
    /// or is dropped when the edit touches its text.
    pub fn edited(&mut self, old: &str, new: &str) {
        if let Some(failure) = self.run_failure.take() {
            self.run_failure =
                remap(&failure.range, old, new).map(|range| RunFailure { range, ..failure });
        }
    }

    /// Forgets results of statements no longer in `text`, and a run failure whose
    /// text is no longer where it was.
    pub fn prune(&mut self, text: &str, dialect: Dialect) {
        let present: HashSet<&str> = split(text, dialect).iter().map(|s| s.text(text)).collect();
        self.checked.retain(|sql, _| present.contains(sql.as_str()));
        if self
            .run_failure
            .as_ref()
            .is_some_and(|f| text.get(f.range.clone()) != Some(f.sql.as_str()))
        {
            self.run_failure = None;
        }
    }

    /// The diagnostics to publish for `text`, in document order: the run failure
    /// at its range, and check results for the statements it does not overlap.
    #[must_use]
    pub fn compose(&self, text: &str, dialect: Dialect, encoding: Encoding) -> Vec<Diagnostic> {
        let failure = self
            .run_failure
            .as_ref()
            .filter(|f| text.get(f.range.clone()) == Some(f.sql.as_str()));
        let mut located: Vec<(usize, Diagnostic)> = split(text, dialect)
            .iter()
            .filter(|statement| {
                failure.is_none_or(|f| {
                    statement.range.end <= f.range.start || f.range.end <= statement.range.start
                })
            })
            .filter_map(|statement| {
                let sql = statement.text(text);
                let start = statement.range.start;
                let problem = self.checked.get(sql)?.as_ref()?;
                Some((
                    start,
                    statement_diagnostic(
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
                    ),
                ))
            })
            .collect();
        if let Some(failure) = failure {
            located.push((
                failure.range.start,
                statement_diagnostic(
                    text,
                    failure.range.start,
                    failure.sql.len(),
                    &failure.message,
                    failure.position,
                    DiagnosticSeverity::ERROR,
                    encoding,
                ),
            ));
        }
        located.sort_by_key(|(start, _)| *start);
        located.into_iter().map(|(_, d)| d).collect()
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
            range: 10..24,
            sql: "select * frm t".into(),
            message: "run says".into(),
            position: Some(9),
        });
        // Lines inserted above: the failure moves along.
        let moved = format!("-- new line\n{TEXT}");
        state.edited(TEXT, &moved);
        state.prune(&moved, Dialect::Postgres);
        let diagnostics = state.compose(&moved, Dialect::Postgres, Encoding::Utf8);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].message, "run says");
        assert_eq!(diagnostics[0].range.start, Position::new(2, 9));
        state.edited(&moved, TEXT);
        // Editing the statement drops the failure and its stale check result.
        let edited = TEXT.replace("frm", "from");
        state.edited(TEXT, &edited);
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

    #[test]
    fn failures_of_a_selection_stay_inside_their_statement() {
        let mut state = DocumentDiagnostics::default();
        state.checked.insert("select 1".into(), None);
        state.checked.insert(
            "select x from missing".into(),
            problem("check says", None, Severity::Warning),
        );
        // `x from missing` of the third statement was selected and run.
        let start = TEXT.find("x from").unwrap();
        state.run_failure = Some(RunFailure {
            range: start..start + "x from missing".len(),
            sql: "x from missing".into(),
            message: "syntax error at or near \"x\"".into(),
            position: Some(0),
        });
        state.prune(TEXT, Dialect::Postgres);
        let diagnostics = state.compose(TEXT, Dialect::Postgres, Encoding::Utf8);
        // The failure replaces the check result of the statement it lies in.
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].message, "syntax error at or near \"x\"");
        assert_eq!(
            diagnostics[0].range,
            Range::new(Position::new(2, 7), Position::new(2, 8))
        );
        // Edits after it leave it in place; editing its text drops it.
        let appended = format!("{TEXT}select 4;\n");
        state.edited(TEXT, &appended);
        state.prune(&appended, Dialect::Postgres);
        assert!(state.run_failure.is_some());
        let edited = appended.replace("missing", "present");
        state.edited(&appended, &edited);
        state.prune(&edited, Dialect::Postgres);
        assert_eq!(state.run_failure, None);
    }

    #[test]
    fn failures_whose_text_changed_unseen_are_dropped() {
        let mut state = DocumentDiagnostics {
            run_failure: Some(RunFailure {
                range: 0..8,
                sql: "select 1".into(),
                message: "boom".into(),
                position: None,
            }),
            ..DocumentDiagnostics::default()
        };
        assert_eq!(
            state
                .compose("select 2", Dialect::Postgres, Encoding::Utf8)
                .len(),
            0
        );
        state.prune("select 2", Dialect::Postgres);
        assert_eq!(state.run_failure, None);
    }

    #[test]
    fn checks_from_before_an_invalidation_are_discarded() {
        let mut state = DocumentDiagnostics::default();
        state.store_checked(0, [("select 1".to_owned(), None)]);
        let started = state.epoch;
        state.invalidate_checks();
        assert!(state.checked.is_empty());
        // A check that started before is stale; one started after counts.
        let outdated = problem("relation \"t\" does not exist", None, Severity::Warning);
        state.store_checked(started, [("select * from t".to_owned(), outdated)]);
        assert!(state.checked.is_empty());
        state.store_checked(state.epoch, [("select * from t".to_owned(), None)]);
        assert_eq!(state.checked.get("select * from t"), Some(&None));
    }

    #[test]
    fn remaps_ranges_around_an_edit() {
        let old = "aaa bbb ccc";
        // Before, after and inside the edited span.
        assert_eq!(remap(&(0..3), old, "aaa XX ccc"), Some(0..3));
        assert_eq!(remap(&(8..11), old, "aaa XX ccc"), Some(7..10));
        assert_eq!(remap(&(4..7), old, "aaa XX ccc"), None);
        // Insertions right before and right after a range keep it.
        assert_eq!(remap(&(4..7), old, "aaa _bbb ccc"), Some(5..8));
        assert_eq!(remap(&(4..7), old, "aaa bbb_ ccc"), Some(4..7));
        // Unchanged text, ranges out of bounds.
        assert_eq!(remap(&(4..7), old, old), Some(4..7));
        assert_eq!(remap(&(4..20), old, old), None);
        // Deleting the text in front of it.
        assert_eq!(remap(&(8..11), old, "ccc"), Some(0..3));
    }
}
