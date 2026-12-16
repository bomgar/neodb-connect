//! Receives Neovim's redraw notifications, keeps the grid model up to date and
//! hands every flushed [`Frame`] to a sink.

use crate::grid::{Frame, Grid};
use crate::redraw::parse_redraw;
use crate::session::Writer;
use nvim_rs::{Handler, Neovim, Value};
use std::sync::{Arc, Mutex, PoisonError};

/// Receives frames; called from Neovim's I/O task, so it must not block.
pub type FrameSink = Arc<dyn Fn(Frame) + Send + Sync>;

/// [`Handler`] that maintains the main grid.
#[derive(Clone)]
pub struct RedrawHandler {
    grid: Arc<Mutex<Grid>>,
    sink: FrameSink,
}

impl RedrawHandler {
    #[must_use]
    pub fn new(sink: FrameSink) -> Self {
        Self {
            grid: Arc::new(Mutex::new(Grid::new())),
            sink,
        }
    }

    /// Shared access to the grid (e.g. for snapshots).
    #[must_use]
    pub fn grid(&self) -> Arc<Mutex<Grid>> {
        Arc::clone(&self.grid)
    }

    /// Applies the arguments of one `redraw` notification.
    pub fn handle_redraw(&self, batches: &[Value]) {
        let (events, malformed) = parse_redraw(batches);
        if malformed > 0 {
            tracing::warn!(malformed, "skipped malformed redraw events");
        }
        let frames: Vec<Frame> = {
            let mut grid = self.grid.lock().unwrap_or_else(PoisonError::into_inner);
            events.iter().filter_map(|e| grid.apply(e)).collect()
        };
        for frame in frames {
            (self.sink)(frame);
        }
    }
}

impl Handler for RedrawHandler {
    type Writer = Writer;

    fn handle_notify(
        &self,
        name: String,
        args: Vec<Value>,
        _neovim: Neovim<Writer>,
    ) -> impl Future<Output = ()> + Send {
        // Handled synchronously: notifications must be applied in order anyway.
        if name == "redraw" {
            self.handle_redraw(&args);
        }
        std::future::ready(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn arr(items: Vec<Value>) -> Value {
        Value::Array(items)
    }

    #[test]
    fn flush_sends_frames_to_sink() {
        let frames = Arc::new(Mutex::new(Vec::new()));
        let seen = Arc::clone(&frames);
        let handler = RedrawHandler::new(Arc::new(move |f| seen.lock().unwrap().push(f)));
        handler.handle_redraw(&[
            arr(vec![
                "grid_resize".into(),
                arr(vec![1.into(), 3.into(), 1.into()]),
            ]),
            arr(vec![
                "grid_line".into(),
                arr(vec![
                    1.into(),
                    0.into(),
                    0.into(),
                    arr(vec![arr(vec!["h".into()]), arr(vec!["i".into()])]),
                ]),
            ]),
            arr(vec!["flush".into(), arr(vec![])]),
            Value::from("garbage"),
        ]);
        let frames = frames.lock().unwrap();
        assert_eq!(frames.len(), 1);
        assert_eq!(frames[0].rows[0].runs[0].cells, ["h", "i", " "]);
        assert_eq!(handler.grid().lock().unwrap().row_text(0), "hi ");
    }

    #[test]
    fn no_flush_no_frame() {
        let count = Arc::new(Mutex::new(0));
        let seen = Arc::clone(&count);
        let handler = RedrawHandler::new(Arc::new(move |_| *seen.lock().unwrap() += 1));
        handler.handle_redraw(&[arr(vec!["grid_clear".into(), arr(vec![1.into()])])]);
        assert_eq!(*count.lock().unwrap(), 0);
    }
}
