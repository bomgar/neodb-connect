//! Converting between byte offsets and LSP positions in the negotiated encoding.

use tower_lsp_server::ls_types::{Position, PositionEncodingKind};

/// How the `character` of a position counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Encoding {
    Utf8,
    /// The protocol's default.
    #[default]
    Utf16,
    Utf32,
}

impl Encoding {
    /// Picks the encoding from what the client offers: UTF-8 if offered (cheapest
    /// for us), else UTF-32, else the protocol default UTF-16.
    #[must_use]
    pub fn negotiate(offered: Option<&[PositionEncodingKind]>) -> Self {
        let offered = offered.unwrap_or_default();
        if offered.contains(&PositionEncodingKind::UTF8) {
            Self::Utf8
        } else if offered.contains(&PositionEncodingKind::UTF32) {
            Self::Utf32
        } else {
            Self::Utf16
        }
    }

    #[must_use]
    pub fn kind(self) -> PositionEncodingKind {
        match self {
            Self::Utf8 => PositionEncodingKind::UTF8,
            Self::Utf16 => PositionEncodingKind::UTF16,
            Self::Utf32 => PositionEncodingKind::UTF32,
        }
    }

    fn width(self, c: char) -> usize {
        match self {
            Self::Utf8 => c.len_utf8(),
            Self::Utf16 => c.len_utf16(),
            Self::Utf32 => 1,
        }
    }
}

/// Byte offset of the start of line `line` (the text's end if there are fewer lines).
fn line_start(text: &str, line: u32) -> usize {
    if line == 0 {
        return 0;
    }
    text.match_indices('\n')
        .nth(line as usize - 1)
        .map_or(text.len(), |(i, _)| i + 1)
}

/// The byte offset of `position`, clamped to its line's end and the text's end.
#[must_use]
pub fn offset_of(text: &str, position: Position, encoding: Encoding) -> usize {
    let start = line_start(text, position.line);
    let rest = &text[start..];
    let line = &rest[..rest.find('\n').unwrap_or(rest.len())];
    let mut units = 0;
    for (i, c) in line.char_indices() {
        if units >= position.character as usize {
            return start + i;
        }
        units += encoding.width(c);
    }
    start + line.len()
}

/// The position of byte `offset` (clamped to the text; inside a character, the
/// character's start).
#[must_use]
pub fn position_of(text: &str, offset: usize, encoding: Encoding) -> Position {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    let before = &text[..offset];
    let line_start = before.rfind('\n').map_or(0, |i| i + 1);
    let line = before.matches('\n').count();
    let character: usize = before[line_start..]
        .chars()
        .map(|c| encoding.width(c))
        .sum();
    Position::new(
        u32::try_from(line).unwrap_or(u32::MAX),
        u32::try_from(character).unwrap_or(u32::MAX),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const TEXT: &str = "select 'ä😀' from t;\nselect 2;\n";

    #[test]
    fn negotiates_encodings() {
        assert_eq!(Encoding::negotiate(None), Encoding::Utf16);
        assert_eq!(
            Encoding::negotiate(Some(&[
                PositionEncodingKind::UTF16,
                PositionEncodingKind::UTF8
            ])),
            Encoding::Utf8
        );
        assert_eq!(
            Encoding::negotiate(Some(&[PositionEncodingKind::UTF32])),
            Encoding::Utf32
        );
        assert_eq!(Encoding::Utf8.kind(), PositionEncodingKind::UTF8);
        assert_eq!(Encoding::Utf16.kind(), PositionEncodingKind::UTF16);
        assert_eq!(Encoding::Utf32.kind(), PositionEncodingKind::UTF32);
    }

    #[test]
    fn round_trips_in_every_encoding() {
        let from = TEXT.find(" from").unwrap();
        for (encoding, character) in [
            (Encoding::Utf8, 15),
            (Encoding::Utf16, 12),
            (Encoding::Utf32, 11),
        ] {
            let position = position_of(TEXT, from, encoding);
            assert_eq!(position, Position::new(0, character), "{encoding:?}");
            assert_eq!(offset_of(TEXT, position, encoding), from, "{encoding:?}");
        }
    }

    #[test]
    fn later_lines_and_clamping() {
        let second = TEXT.find("select 2").unwrap();
        assert_eq!(
            position_of(TEXT, second, Encoding::Utf16),
            Position::new(1, 0)
        );
        assert_eq!(
            offset_of(TEXT, Position::new(1, 0), Encoding::Utf16),
            second
        );
        // Past the line's end: the line's end.
        assert_eq!(
            offset_of(TEXT, Position::new(1, 99), Encoding::Utf8),
            TEXT.len() - 1
        );
        // Past the last line: the text's end.
        assert_eq!(
            offset_of(TEXT, Position::new(9, 0), Encoding::Utf8),
            TEXT.len()
        );
        assert_eq!(
            position_of(TEXT, TEXT.len() + 5, Encoding::Utf8),
            Position::new(2, 0)
        );
        // Inside a multi-byte character: its start.
        let a = TEXT.find('ä').unwrap();
        assert_eq!(
            position_of(TEXT, a + 1, Encoding::Utf8),
            position_of(TEXT, a, Encoding::Utf8)
        );
    }
}
