//! Understanding the SQL around the cursor, for completion, hover and navigation.
//!
//! The language server only talks to the [`SqlAnalysis`] trait; the current
//! implementation ([`tolerant::Tolerant`]) is a token-based analysis that copes with
//! incomplete SQL. A parser-based implementation can replace it without touching
//! the features built on top.

pub mod lexer;
pub mod tolerant;

use querymoon_db::split::Dialect;
use std::ops::Range;

/// A table (or view, or CTE) referenced in a statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableRef {
    pub schema: Option<String>,
    pub name: String,
    pub alias: Option<String>,
}

impl TableRef {
    /// Whether `qualifier` refers to this table: its alias if it has one, otherwise
    /// its name (case-insensitive).
    #[must_use]
    pub fn answers_to(&self, qualifier: &str) -> bool {
        match &self.alias {
            Some(alias) => alias.eq_ignore_ascii_case(qualifier),
            None => self.name.eq_ignore_ascii_case(qualifier),
        }
    }
}

/// A common table expression (`WITH name AS (...)`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cte {
    pub name: String,
    /// Column names, if known (explicit list or simple select items).
    pub columns: Vec<String>,
    /// Tables whose columns the CTE selects with `*`.
    pub star_from: Vec<TableRef>,
}

/// What kind of name is expected at the cursor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Expected {
    /// A table: after FROM, JOIN, INTO, UPDATE, TABLE.
    Table,
    /// A column or expression: select list, WHERE, ON, ...
    Column,
    /// At the start of a statement or somewhere unclear: keywords first.
    Keyword,
}

/// Everything completion needs to know about the cursor's position.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompletionContext {
    /// Names before the word being typed, e.g. `["u"]` for `u.na|`.
    pub qualifier: Vec<String>,
    /// The part of the word typed so far, and where it starts (byte offset).
    pub prefix: String,
    pub prefix_start: usize,
    pub expected: Expected,
    /// Tables visible at the cursor (its subquery and the enclosing ones).
    pub tables: Vec<TableRef>,
    pub ctes: Vec<Cte>,
}

/// The (possibly qualified) name under the cursor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reference {
    /// Name parts up to and including the one under the cursor, e.g. hovering
    /// `orders` in `shop.orders.total` gives `["shop", "orders"]`.
    pub parts: Vec<String>,
    /// Byte range of the part under the cursor.
    pub range: Range<usize>,
    pub tables: Vec<TableRef>,
    pub ctes: Vec<Cte>,
}

/// SQL analysis for language features. Offsets are byte offsets into `text`.
pub trait SqlAnalysis: Send + Sync {
    fn completion_context(&self, text: &str, offset: usize, dialect: Dialect) -> CompletionContext;
    fn reference_at(&self, text: &str, offset: usize, dialect: Dialect) -> Option<Reference>;
}
