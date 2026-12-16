//! Parsing Neovim `redraw` notifications (`ext_linegrid` protocol).
//!
//! A `redraw` notification carries a list of batches, each `[name, args...]` where
//! every `args` entry is one invocation of the event. Events we do not handle yet
//! are reported as [`RedrawEvent::Unknown`] so callers can ignore them.

use crate::style::{DefaultColors, HlAttrs, ModeInfo};
use nvim_rs::Value;

/// One cell run of a `grid_line` event: text repeated `repeat` times, with an
/// optional highlight id (absent means "same as the previous cell").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LineCell {
    pub text: String,
    pub hl_id: Option<u64>,
    pub repeat: u64,
}

/// A parsed redraw event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RedrawEvent {
    GridResize {
        grid: u64,
        width: u64,
        height: u64,
    },
    GridClear {
        grid: u64,
    },
    GridLine {
        grid: u64,
        row: u64,
        col_start: u64,
        cells: Vec<LineCell>,
    },
    GridScroll {
        grid: u64,
        top: u64,
        bot: u64,
        left: u64,
        right: u64,
        rows: i64,
    },
    GridCursorGoto {
        grid: u64,
        row: u64,
        col: u64,
    },
    DefaultColorsSet(DefaultColors),
    HlAttrDefine {
        id: u64,
        attrs: HlAttrs,
    },
    ModeInfoSet {
        cursor_style_enabled: bool,
        modes: Vec<ModeInfo>,
    },
    ModeChange {
        mode: String,
        mode_idx: u64,
    },
    BusyStart,
    BusyStop,
    /// `option_set` for `guifont`.
    GuiFont(String),
    /// `option_set` for `linespace`.
    LineSpace(i64),
    Flush,
    /// An event we do not handle (yet), by name.
    Unknown(String),
}

fn u(v: &Value) -> Option<u64> {
    v.as_u64()
}

fn args<const N: usize>(v: &Value) -> Option<[&Value; N]> {
    let items = v.as_array()?;
    let mut out = [&Value::Nil; N];
    for (slot, item) in out.iter_mut().zip(items.iter()) {
        *slot = item;
    }
    (items.len() >= N).then_some(out)
}

fn parse_cells(v: &Value) -> Option<Vec<LineCell>> {
    v.as_array()?
        .iter()
        .map(|cell| {
            let parts = cell.as_array()?;
            Some(LineCell {
                text: parts.first()?.as_str()?.to_owned(),
                hl_id: optional_u(parts.get(1)).ok()?,
                repeat: parts.get(2).map_or(Some(1), u)?,
            })
        })
        .collect()
}

/// An optional unsigned field: absent → `Ok(None)`, present but not a number →
/// `Err(())` (malformed).
fn optional_u(v: Option<&Value>) -> Result<Option<u64>, ()> {
    v.map_or(Ok(None), |v| v.as_u64().map(Some).ok_or(()))
}

fn parse_one(name: &str, a: &Value) -> Option<RedrawEvent> {
    Some(match name {
        "grid_resize" => {
            let [grid, width, height] = args(a)?;
            RedrawEvent::GridResize {
                grid: u(grid)?,
                width: u(width)?,
                height: u(height)?,
            }
        }
        "grid_clear" => {
            let [grid] = args(a)?;
            RedrawEvent::GridClear { grid: u(grid)? }
        }
        "grid_line" => {
            let [grid, row, col_start, cells] = args(a)?;
            RedrawEvent::GridLine {
                grid: u(grid)?,
                row: u(row)?,
                col_start: u(col_start)?,
                cells: parse_cells(cells)?,
            }
        }
        "grid_scroll" => {
            let [grid, top, bot, left, right, rows] = args(a)?;
            RedrawEvent::GridScroll {
                grid: u(grid)?,
                top: u(top)?,
                bot: u(bot)?,
                left: u(left)?,
                right: u(right)?,
                rows: rows.as_i64()?,
            }
        }
        "grid_cursor_goto" => {
            let [grid, row, col] = args(a)?;
            RedrawEvent::GridCursorGoto {
                grid: u(grid)?,
                row: u(row)?,
                col: u(col)?,
            }
        }
        "default_colors_set" => {
            let [fg, bg, sp] = args(a)?;
            RedrawEvent::DefaultColorsSet(DefaultColors::from_values(fg, bg, sp))
        }
        "hl_attr_define" => {
            let [id, rgb_attr] = args(a)?;
            RedrawEvent::HlAttrDefine {
                id: u(id)?,
                attrs: HlAttrs::from_map(rgb_attr),
            }
        }
        "mode_info_set" => {
            let [enabled, modes] = args(a)?;
            RedrawEvent::ModeInfoSet {
                cursor_style_enabled: enabled.as_bool()?,
                modes: modes.as_array()?.iter().map(ModeInfo::from_map).collect(),
            }
        }
        "mode_change" => {
            let [mode, mode_idx] = args(a)?;
            RedrawEvent::ModeChange {
                mode: mode.as_str()?.to_owned(),
                mode_idx: u(mode_idx)?,
            }
        }
        "option_set" => {
            let [name, value] = args(a)?;
            match name.as_str()? {
                "guifont" => RedrawEvent::GuiFont(value.as_str()?.to_owned()),
                "linespace" => RedrawEvent::LineSpace(value.as_i64()?),
                other => RedrawEvent::Unknown(format!("option_set:{other}")),
            }
        }
        "busy_start" => RedrawEvent::BusyStart,
        "busy_stop" => RedrawEvent::BusyStop,
        "flush" => RedrawEvent::Flush,
        other => RedrawEvent::Unknown(other.to_owned()),
    })
}

/// Parses the arguments of a `redraw` notification. Malformed invocations are
/// skipped (and counted in the second return value) rather than aborting the batch.
#[must_use]
pub fn parse_redraw(batches: &[Value]) -> (Vec<RedrawEvent>, usize) {
    let mut events = Vec::new();
    let mut malformed = 0;
    for batch in batches {
        let Some(items) = batch.as_array() else {
            malformed += 1;
            continue;
        };
        let Some(name) = items.first().and_then(Value::as_str) else {
            malformed += 1;
            continue;
        };
        let invocations = &items[1..];
        if invocations.is_empty() {
            // Argument-less events may come without an (empty) invocation.
            match name {
                "flush" => events.push(RedrawEvent::Flush),
                "busy_start" => events.push(RedrawEvent::BusyStart),
                "busy_stop" => events.push(RedrawEvent::BusyStop),
                _ => {}
            }
        }
        for invocation in invocations {
            match parse_one(name, invocation) {
                Some(event) => events.push(event),
                None => malformed += 1,
            }
        }
    }
    (events, malformed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v<T: Into<Value>>(x: T) -> Value {
        x.into()
    }

    fn arr(items: Vec<Value>) -> Value {
        Value::Array(items)
    }

    fn batch(name: &str, invocations: Vec<Value>) -> Value {
        let mut items = vec![v(name)];
        items.extend(invocations);
        arr(items)
    }

    #[test]
    fn parses_grid_events() {
        let batches = vec![
            batch("grid_resize", vec![arr(vec![v(1), v(80), v(24)])]),
            batch("grid_clear", vec![arr(vec![v(1)])]),
            batch(
                "grid_cursor_goto",
                vec![arr(vec![v(1), v(2), v(3)]), arr(vec![v(1), v(4), v(5)])],
            ),
            batch(
                "grid_scroll",
                vec![arr(vec![v(1), v(0), v(24), v(0), v(80), v(-2), v(0)])],
            ),
            batch("flush", vec![arr(vec![])]),
        ];
        let (events, malformed) = parse_redraw(&batches);
        assert_eq!(malformed, 0);
        assert_eq!(
            events,
            vec![
                RedrawEvent::GridResize {
                    grid: 1,
                    width: 80,
                    height: 24
                },
                RedrawEvent::GridClear { grid: 1 },
                RedrawEvent::GridCursorGoto {
                    grid: 1,
                    row: 2,
                    col: 3
                },
                RedrawEvent::GridCursorGoto {
                    grid: 1,
                    row: 4,
                    col: 5
                },
                RedrawEvent::GridScroll {
                    grid: 1,
                    top: 0,
                    bot: 24,
                    left: 0,
                    right: 80,
                    rows: -2
                },
                RedrawEvent::Flush,
            ]
        );
    }

    #[test]
    fn parses_grid_line_cells_with_optional_fields() {
        let cells = arr(vec![
            arr(vec![v("a"), v(7)]),
            arr(vec![v("b")]),
            arr(vec![v(" "), v(0), v(3)]),
        ]);
        let (events, malformed) = parse_redraw(&[batch(
            "grid_line",
            vec![arr(vec![v(1), v(2), v(4), cells, v(false)])],
        )]);
        assert_eq!(malformed, 0);
        assert_eq!(
            events,
            vec![RedrawEvent::GridLine {
                grid: 1,
                row: 2,
                col_start: 4,
                cells: vec![
                    LineCell {
                        text: "a".into(),
                        hl_id: Some(7),
                        repeat: 1
                    },
                    LineCell {
                        text: "b".into(),
                        hl_id: None,
                        repeat: 1
                    },
                    LineCell {
                        text: " ".into(),
                        hl_id: Some(0),
                        repeat: 3
                    },
                ],
            }]
        );
    }

    #[test]
    fn unknown_events_are_named() {
        let (events, malformed) =
            parse_redraw(&[batch("hl_group_set", vec![arr(vec![v("Normal"), v(1)])])]);
        assert_eq!(malformed, 0);
        assert_eq!(events, vec![RedrawEvent::Unknown("hl_group_set".into())]);
    }

    fn map(pairs: Vec<(&str, Value)>) -> Value {
        Value::Map(pairs.into_iter().map(|(k, v)| (k.into(), v)).collect())
    }

    #[test]
    fn parses_style_and_mode_events() {
        let batches = vec![
            batch(
                "default_colors_set",
                vec![arr(vec![v(0xff_ffff), v(0), v(-1), v(15), v(0)])],
            ),
            batch(
                "hl_attr_define",
                vec![arr(vec![
                    v(3),
                    map(vec![("bold", v(true))]),
                    map(vec![]),
                    arr(vec![]),
                ])],
            ),
            batch(
                "mode_info_set",
                vec![arr(vec![
                    v(true),
                    arr(vec![map(vec![
                        ("name", v("normal")),
                        ("cursor_shape", v("block")),
                    ])]),
                ])],
            ),
            batch("mode_change", vec![arr(vec![v("insert"), v(1)])]),
            batch("busy_start", vec![arr(vec![])]),
            arr(vec![v("busy_stop")]),
        ];
        let (events, malformed) = parse_redraw(&batches);
        assert_eq!(malformed, 0);
        assert_eq!(
            events,
            vec![
                RedrawEvent::DefaultColorsSet(DefaultColors {
                    foreground: Some(0xff_ffff),
                    background: Some(0),
                    special: None,
                }),
                RedrawEvent::HlAttrDefine {
                    id: 3,
                    attrs: HlAttrs {
                        bold: true,
                        ..HlAttrs::default()
                    },
                },
                RedrawEvent::ModeInfoSet {
                    cursor_style_enabled: true,
                    modes: vec![ModeInfo {
                        name: "normal".into(),
                        cell_percentage: 100,
                        ..ModeInfo::default()
                    }],
                },
                RedrawEvent::ModeChange {
                    mode: "insert".into(),
                    mode_idx: 1,
                },
                RedrawEvent::BusyStart,
                RedrawEvent::BusyStop,
            ]
        );
    }

    #[test]
    fn malformed_style_events_are_counted() {
        let batches = vec![
            batch("hl_attr_define", vec![arr(vec![v("x"), map(vec![])])]),
            batch("mode_info_set", vec![arr(vec![v(1), arr(vec![])])]),
            batch("mode_change", vec![arr(vec![v(1), v(1)])]),
            batch("default_colors_set", vec![arr(vec![v(1)])]),
        ];
        let (events, malformed) = parse_redraw(&batches);
        assert_eq!(malformed, 4);
        assert_eq!(events, vec![]);
    }

    #[test]
    fn bare_flush_without_invocation_counts() {
        let (events, _) = parse_redraw(&[arr(vec![v("flush")])]);
        assert_eq!(events, vec![RedrawEvent::Flush]);
    }

    #[test]
    fn malformed_input_is_skipped_and_counted() {
        let batches = vec![
            v("not a batch"),
            arr(vec![v(3)]),
            batch("grid_resize", vec![arr(vec![v(1), v(80)])]),
            batch("grid_clear", vec![v("x")]),
            batch("grid_line", vec![arr(vec![v(1), v(0), v(0), v("cells")])]),
            batch(
                "grid_line",
                vec![arr(vec![v(1), v(0), v(0), arr(vec![arr(vec![v(1)])])])],
            ),
            batch(
                "grid_line",
                vec![arr(vec![
                    v(1),
                    v(0),
                    v(0),
                    arr(vec![arr(vec![v("a"), v("x")])]),
                ])],
            ),
            batch("grid_clear", vec![arr(vec![v(1)])]),
        ];
        let (events, malformed) = parse_redraw(&batches);
        assert_eq!(malformed, 7);
        assert_eq!(events, vec![RedrawEvent::GridClear { grid: 1 }]);
    }

    #[test]
    fn parses_ui_options() {
        let batches = vec![batch(
            "option_set",
            vec![
                arr(vec![v("guifont"), v("Mono:h12")]),
                arr(vec![v("linespace"), v(2)]),
                arr(vec![v("arabicshape"), v(true)]),
                arr(vec![v("guifont"), v(3)]),
            ],
        )];
        let (events, malformed) = parse_redraw(&batches);
        assert_eq!(malformed, 1);
        assert_eq!(
            events,
            vec![
                RedrawEvent::GuiFont("Mono:h12".into()),
                RedrawEvent::LineSpace(2),
                RedrawEvent::Unknown("option_set:arabicshape".into()),
            ]
        );
    }
}
