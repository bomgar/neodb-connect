//! The editor grid model: applies redraw events and produces [`Frame`]s with the
//! rows that changed since the last flush.

use crate::redraw::{LineCell, RedrawEvent};
use serde::Serialize;
use std::collections::BTreeSet;

/// The only grid we draw (no multigrid support).
pub const MAIN_GRID: u64 = 1;

#[derive(Debug, Clone, PartialEq, Eq)]
struct Cell {
    text: String,
    hl: u64,
}

impl Cell {
    fn blank() -> Self {
        Self {
            text: " ".to_owned(),
            hl: 0,
        }
    }
}

/// Consecutive cells of one row sharing a highlight id.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Run {
    pub col: u16,
    pub hl: u64,
    /// One entry per cell; the right half of a double-width char is `""`.
    pub cells: Vec<String>,
}

/// The full content of one row.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RowUpdate {
    pub row: u16,
    pub runs: Vec<Run>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Cursor {
    pub row: u16,
    pub col: u16,
}

/// What the frontend needs to update its copy of the grid.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Frame {
    pub width: u16,
    pub height: u16,
    /// The grid was resized or this is a snapshot: drop everything not in `rows`.
    pub reset: bool,
    pub rows: Vec<RowUpdate>,
    pub cursor: Cursor,
}

/// The main grid's state.
#[derive(Debug, Default, Clone)]
pub struct Grid {
    width: usize,
    height: usize,
    cells: Vec<Cell>,
    cursor: Cursor,
    dirty: BTreeSet<usize>,
    reset: bool,
}

fn clamp_u16(n: usize) -> u16 {
    u16::try_from(n).unwrap_or(u16::MAX)
}

fn to_usize(n: u64) -> usize {
    usize::try_from(n).unwrap_or(usize::MAX)
}

impl Grid {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn size(&self) -> (usize, usize) {
        (self.width, self.height)
    }

    /// Text of a row (cells concatenated), mainly for tests and debugging.
    #[must_use]
    pub fn row_text(&self, row: usize) -> String {
        if row >= self.height {
            return String::new();
        }
        self.cells[row * self.width..(row + 1) * self.width]
            .iter()
            .map(|c| c.text.as_str())
            .collect()
    }

    fn mark_all(&mut self) {
        self.dirty.extend(0..self.height);
    }

    fn resize(&mut self, width: usize, height: usize) {
        let mut cells = vec![Cell::blank(); width * height];
        for row in 0..height.min(self.height) {
            for col in 0..width.min(self.width) {
                cells[row * width + col] = self.cells[row * self.width + col].clone();
            }
        }
        self.width = width;
        self.height = height;
        self.cells = cells;
        self.dirty.clear();
        self.mark_all();
        self.reset = true;
    }

    fn clear(&mut self) {
        self.cells.fill(Cell::blank());
        self.mark_all();
    }

    fn line(&mut self, row: usize, col_start: usize, cells: &[LineCell]) {
        if row >= self.height {
            return;
        }
        let mut col = col_start;
        let mut hl = 0;
        for cell in cells {
            if let Some(id) = cell.hl_id {
                hl = id;
            }
            for _ in 0..cell.repeat {
                if col >= self.width {
                    break;
                }
                self.cells[row * self.width + col] = Cell {
                    text: cell.text.clone(),
                    hl,
                };
                col += 1;
            }
        }
        self.dirty.insert(row);
    }

    fn scroll(&mut self, top: usize, bot: usize, left: usize, right: usize, rows: i64) {
        let bot = bot.min(self.height);
        let right = right.min(self.width);
        if top >= bot || left >= right || rows == 0 {
            return;
        }
        let shift = usize::try_from(rows.unsigned_abs()).unwrap_or(usize::MAX);
        let copy_row = |grid: &mut Self, dst: usize, src: usize| {
            for col in left..right {
                let cell = grid.cells[src * grid.width + col].clone();
                grid.cells[dst * grid.width + col] = cell;
            }
        };
        if rows > 0 {
            // Content moves up: row r takes row r + shift.
            for dst in top..bot.saturating_sub(shift) {
                copy_row(self, dst, dst + shift);
            }
        } else {
            // Content moves down: row r takes row r - shift.
            for dst in (top.saturating_add(shift)..bot).rev() {
                copy_row(self, dst, dst - shift);
            }
        }
        self.dirty.extend(top..bot);
    }

    /// Applies one event. Returns a [`Frame`] when the event is a `flush`.
    pub fn apply(&mut self, event: &RedrawEvent) -> Option<Frame> {
        match *event {
            RedrawEvent::GridResize {
                grid: MAIN_GRID,
                width,
                height,
            } => self.resize(to_usize(width), to_usize(height)),
            RedrawEvent::GridClear { grid: MAIN_GRID } => self.clear(),
            RedrawEvent::GridLine {
                grid: MAIN_GRID,
                row,
                col_start,
                ref cells,
            } => self.line(to_usize(row), to_usize(col_start), cells),
            RedrawEvent::GridScroll {
                grid: MAIN_GRID,
                top,
                bot,
                left,
                right,
                rows,
            } => self.scroll(
                to_usize(top),
                to_usize(bot),
                to_usize(left),
                to_usize(right),
                rows,
            ),
            RedrawEvent::GridCursorGoto {
                grid: MAIN_GRID,
                row,
                col,
            } => {
                self.cursor = Cursor {
                    row: clamp_u16(to_usize(row)),
                    col: clamp_u16(to_usize(col)),
                };
            }
            RedrawEvent::Flush => return Some(self.take_frame()),
            _ => {}
        }
        None
    }

    fn row_update(&self, row: usize) -> RowUpdate {
        let mut runs: Vec<Run> = Vec::new();
        for (col, cell) in self.cells[row * self.width..(row + 1) * self.width]
            .iter()
            .enumerate()
        {
            match runs.last_mut() {
                Some(run) if run.hl == cell.hl => run.cells.push(cell.text.clone()),
                _ => runs.push(Run {
                    col: clamp_u16(col),
                    hl: cell.hl,
                    cells: vec![cell.text.clone()],
                }),
            }
        }
        RowUpdate {
            row: clamp_u16(row),
            runs,
        }
    }

    fn frame_for(&self, rows: impl Iterator<Item = usize>, reset: bool) -> Frame {
        Frame {
            width: clamp_u16(self.width),
            height: clamp_u16(self.height),
            reset,
            rows: rows.map(|r| self.row_update(r)).collect(),
            cursor: self.cursor,
        }
    }

    /// The changes since the previous frame.
    pub fn take_frame(&mut self) -> Frame {
        let dirty = std::mem::take(&mut self.dirty);
        let reset = std::mem::take(&mut self.reset);
        self.frame_for(dirty.into_iter(), reset)
    }

    /// The whole grid, for a newly attached frontend. Does not affect dirty state.
    #[must_use]
    pub fn snapshot(&self) -> Frame {
        self.frame_for(0..self.height, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cell(text: &str, hl: Option<u64>, repeat: u64) -> LineCell {
        LineCell {
            text: text.into(),
            hl_id: hl,
            repeat,
        }
    }

    fn line(row: u64, col: u64, cells: Vec<LineCell>) -> RedrawEvent {
        RedrawEvent::GridLine {
            grid: MAIN_GRID,
            row,
            col_start: col,
            cells,
        }
    }

    fn resized(width: u64, height: u64) -> Grid {
        let mut g = Grid::new();
        g.apply(&RedrawEvent::GridResize {
            grid: MAIN_GRID,
            width,
            height,
        });
        g
    }

    fn write(g: &mut Grid, row: u64, text: &str) {
        let cells = text
            .chars()
            .map(|c| cell(&c.to_string(), None, 1))
            .collect();
        g.apply(&line(row, 0, cells));
    }

    #[test]
    fn resize_resets_and_marks_all_rows() {
        let mut g = resized(4, 2);
        assert_eq!(g.size(), (4, 2));
        let frame = g.apply(&RedrawEvent::Flush).unwrap();
        assert!(frame.reset);
        assert_eq!((frame.width, frame.height), (4, 2));
        assert_eq!(frame.rows.len(), 2);
        assert_eq!(frame.rows[0].runs[0].cells, vec![" "; 4]);
        // Next flush has nothing new.
        let frame = g.take_frame();
        assert!(!frame.reset);
        assert_eq!(frame.rows, Vec::<RowUpdate>::new());
    }

    #[test]
    fn resize_keeps_overlapping_content() {
        let mut g = resized(3, 2);
        write(&mut g, 0, "abc");
        g.apply(&RedrawEvent::GridResize {
            grid: MAIN_GRID,
            width: 2,
            height: 3,
        });
        assert_eq!(g.row_text(0), "ab");
        assert_eq!(g.row_text(2), "  ");
    }

    #[test]
    fn grid_line_applies_repeat_and_carries_highlight() {
        let mut g = resized(6, 1);
        g.take_frame();
        g.apply(&line(
            0,
            1,
            vec![
                cell("x", Some(5), 2),
                cell("y", None, 1),
                cell("z", Some(0), 9),
            ],
        ));
        assert_eq!(g.row_text(0), " xxyzz");
        let frame = g.apply(&RedrawEvent::Flush).unwrap();
        assert_eq!(frame.rows.len(), 1);
        let runs = &frame.rows[0].runs;
        assert_eq!(
            runs,
            &vec![
                Run {
                    col: 0,
                    hl: 0,
                    cells: vec![" ".into()]
                },
                Run {
                    col: 1,
                    hl: 5,
                    cells: vec!["x".into(), "x".into(), "y".into()]
                },
                Run {
                    col: 4,
                    hl: 0,
                    cells: vec!["z".into(), "z".into()]
                },
            ]
        );
    }

    #[test]
    fn out_of_range_lines_are_ignored() {
        let mut g = resized(2, 1);
        g.take_frame();
        g.apply(&line(5, 0, vec![cell("x", None, 1)]));
        assert_eq!(g.take_frame().rows, Vec::<RowUpdate>::new());
    }

    #[test]
    fn clear_blanks_everything() {
        let mut g = resized(2, 2);
        write(&mut g, 1, "ab");
        g.take_frame();
        g.apply(&RedrawEvent::GridClear { grid: MAIN_GRID });
        assert_eq!(g.row_text(1), "  ");
        assert_eq!(g.take_frame().rows.len(), 2);
    }

    fn scrolled(rows: i64) -> Grid {
        let mut g = resized(2, 4);
        for (i, t) in ["aa", "bb", "cc", "dd"].iter().enumerate() {
            write(&mut g, i as u64, t);
        }
        g.take_frame();
        g.apply(&RedrawEvent::GridScroll {
            grid: MAIN_GRID,
            top: 0,
            bot: 4,
            left: 0,
            right: 2,
            rows,
        });
        g
    }

    #[test]
    fn scroll_up_moves_content_up() {
        let mut g = scrolled(1);
        let rows: Vec<_> = (0..4).map(|r| g.row_text(r)).collect();
        // The last row keeps its old content until Neovim redraws it.
        assert_eq!(rows, ["bb", "cc", "dd", "dd"]);
        assert_eq!(g.take_frame().rows.len(), 4);
    }

    #[test]
    fn scroll_down_moves_content_down() {
        let g = scrolled(-2);
        let rows: Vec<_> = (0..4).map(|r| g.row_text(r)).collect();
        assert_eq!(rows, ["aa", "bb", "aa", "bb"]);
    }

    #[test]
    fn scroll_respects_column_region_and_ignores_empty_regions() {
        let mut g = resized(3, 2);
        write(&mut g, 0, "abc");
        write(&mut g, 1, "def");
        g.apply(&RedrawEvent::GridScroll {
            grid: MAIN_GRID,
            top: 0,
            bot: 2,
            left: 1,
            right: 2,
            rows: 1,
        });
        assert_eq!(g.row_text(0), "aec");
        g.take_frame();
        g.apply(&RedrawEvent::GridScroll {
            grid: MAIN_GRID,
            top: 1,
            bot: 1,
            left: 0,
            right: 3,
            rows: 1,
        });
        assert_eq!(g.take_frame().rows, Vec::<RowUpdate>::new());
    }

    #[test]
    fn cursor_is_reported_in_frames() {
        let mut g = resized(4, 4);
        g.apply(&RedrawEvent::GridCursorGoto {
            grid: MAIN_GRID,
            row: 2,
            col: 3,
        });
        let frame = g.apply(&RedrawEvent::Flush).unwrap();
        assert_eq!(frame.cursor, Cursor { row: 2, col: 3 });
    }

    #[test]
    fn other_grids_and_events_are_ignored() {
        let mut g = resized(2, 1);
        g.take_frame();
        g.apply(&RedrawEvent::GridClear { grid: 2 });
        g.apply(&RedrawEvent::Unknown("hl_attr_define".into()));
        assert_eq!(g.take_frame().rows, Vec::<RowUpdate>::new());
    }

    #[test]
    fn snapshot_contains_all_rows_without_consuming_changes() {
        let mut g = resized(2, 2);
        g.take_frame();
        write(&mut g, 1, "hi");
        let snap = g.snapshot();
        assert!(snap.reset);
        assert_eq!(snap.rows.len(), 2);
        assert_eq!(g.take_frame().rows.len(), 1);
        assert_eq!(g.row_text(9), "");
    }

    #[test]
    fn frame_serializes_camel_case() {
        let mut g = resized(1, 1);
        let json = serde_json::to_value(g.take_frame()).unwrap();
        assert_eq!(json["reset"], true);
        assert_eq!(json["rows"][0]["runs"][0]["cells"][0], " ");
        assert_eq!(json["cursor"]["row"], 0);
    }
}
