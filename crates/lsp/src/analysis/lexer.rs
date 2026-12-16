//! A forgiving SQL tokenizer: never fails, unterminated strings and comments run to
//! the end. Comments and whitespace are dropped.

use std::ops::Range;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A bare word: keyword or identifier.
    Word,
    /// A quoted identifier (`"x"`, and in SQLite `` `x` `` / `[x]`).
    Quoted,
    /// A string or number literal, or a parameter.
    Literal,
    Dot,
    Comma,
    Open,
    Close,
    Semicolon,
    /// Any other operator or symbol.
    Symbol,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: Kind,
    pub range: Range<usize>,
    /// The name for words and quoted identifiers (quotes removed), else the text.
    pub text: String,
}

impl Token {
    /// A name (bare or quoted identifier).
    #[must_use]
    pub fn is_name(&self) -> bool {
        matches!(self.kind, Kind::Word | Kind::Quoted)
    }

    /// A bare word equal to `keyword` (case-insensitive).
    #[must_use]
    pub fn is(&self, keyword: &str) -> bool {
        self.kind == Kind::Word && self.text.eq_ignore_ascii_case(keyword)
    }
}

fn ident_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || c == '$'
}

/// Tokenizes `sql`. `brackets_quote`: `[x]` and backticks are identifiers (SQLite).
#[must_use]
pub fn tokenize(sql: &str, brackets_quote: bool) -> Vec<Token> {
    let mut tokens = Vec::new();
    let chars: Vec<(usize, char)> = sql.char_indices().collect();
    let end_of = |i: usize| chars.get(i).map_or(sql.len(), |&(at, _)| at);
    let mut i = 0;
    while i < chars.len() {
        let (start, c) = chars[i];
        let next = chars.get(i + 1).map(|&(_, n)| n);
        let push = |tokens: &mut Vec<Token>, kind, j: usize, text: String| {
            tokens.push(Token {
                kind,
                range: start..end_of(j),
                text,
            });
        };
        if c.is_whitespace() {
            i += 1;
        } else if c == '-' && next == Some('-') {
            while i < chars.len() && chars[i].1 != '\n' {
                i += 1;
            }
        } else if c == '/' && next == Some('*') {
            i += 2;
            while i < chars.len()
                && !(chars[i].1 == '*' && chars.get(i + 1).map(|p| p.1) == Some('/'))
            {
                i += 1;
            }
            i = (i + 2).min(chars.len());
        } else if c == '"' || (brackets_quote && (c == '`' || c == '[')) {
            let close = if c == '[' { ']' } else { c };
            let mut j = i + 1;
            let mut name = String::new();
            while j < chars.len() {
                if chars[j].1 == close {
                    if close != ']' && chars.get(j + 1).map(|p| p.1) == Some(close) {
                        name.push(close);
                        j += 2;
                        continue;
                    }
                    j += 1;
                    break;
                }
                name.push(chars[j].1);
                j += 1;
            }
            push(&mut tokens, Kind::Quoted, j, name);
            i = j;
        } else if c == '\'' {
            let mut j = i + 1;
            while j < chars.len() {
                if chars[j].1 == '\'' {
                    if chars.get(j + 1).map(|p| p.1) == Some('\'') {
                        j += 2;
                        continue;
                    }
                    j += 1;
                    break;
                }
                j += 1;
            }
            push(
                &mut tokens,
                Kind::Literal,
                j,
                sql[start..end_of(j)].to_owned(),
            );
            i = j;
        } else if c.is_ascii_digit() {
            let mut j = i + 1;
            while j < chars.len() && (chars[j].1.is_ascii_alphanumeric() || chars[j].1 == '.') {
                j += 1;
            }
            push(
                &mut tokens,
                Kind::Literal,
                j,
                sql[start..end_of(j)].to_owned(),
            );
            i = j;
        } else if ident_char(c) {
            let mut j = i + 1;
            while j < chars.len() && ident_char(chars[j].1) {
                j += 1;
            }
            push(&mut tokens, Kind::Word, j, sql[start..end_of(j)].to_owned());
            i = j;
        } else {
            let kind = match c {
                '.' => Kind::Dot,
                ',' => Kind::Comma,
                '(' => Kind::Open,
                ')' => Kind::Close,
                ';' => Kind::Semicolon,
                _ => Kind::Symbol,
            };
            push(&mut tokens, kind, i + 1, c.to_string());
            i += 1;
        }
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(sql: &str) -> Vec<(Kind, String)> {
        tokenize(sql, true)
            .into_iter()
            .map(|t| (t.kind, t.text))
            .collect()
    }

    #[test]
    fn tokenizes_names_literals_and_symbols() {
        assert_eq!(
            kinds("select u.\"Full Name\", 'it''s', 42 from [t] -- x\n/* y */ ;"),
            [
                (Kind::Word, "select".into()),
                (Kind::Word, "u".into()),
                (Kind::Dot, ".".into()),
                (Kind::Quoted, "Full Name".into()),
                (Kind::Comma, ",".into()),
                (Kind::Literal, "'it''s'".into()),
                (Kind::Comma, ",".into()),
                (Kind::Literal, "42".into()),
                (Kind::Word, "from".into()),
                (Kind::Quoted, "t".into()),
                (Kind::Semicolon, ";".into()),
            ]
        );
    }

    #[test]
    fn records_byte_ranges_and_tolerates_unterminated_input() {
        let tokens = tokenize("ä.b 'open", false);
        assert_eq!(tokens[0].range, 0..2);
        assert_eq!(tokens[1].kind, Kind::Dot);
        assert_eq!(tokens[2].range, 3..4);
        assert_eq!(tokens[3].kind, Kind::Literal);
        assert_eq!(tokens[3].range.end, "ä.b 'open".len());
        assert_eq!(
            kinds("\"unterminated"),
            [(Kind::Quoted, "unterminated".into())]
        );
        assert_eq!(kinds("/* open"), []);
        // Brackets are not quotes in PostgreSQL.
        assert_eq!(tokenize("[a]", false)[0].kind, Kind::Symbol);
        assert!(tokenize("x", false)[0].is("X"));
        assert!(tokenize("\"x\"", false)[0].is_name());
        assert!(!tokenize("\"select\"", false)[0].is("select"));
    }
}
