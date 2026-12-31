//! Speed of the brew unit in windows, as the original firmware measures it.

use ecam_model::time::Millis;

/// Length of a window in milliseconds.
const WINDOW: u32 = 500;

/// Edges of the encoder in windows that follow each other.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Speed {
    /// Edges in the present window.
    edges: u32,
    /// Edges in the last window.
    last:  u32,
    /// Start of the present window.
    since: Millis,
}

impl Speed {
    /// Whether the last window had no edge.
    pub const fn is_zero(&self) -> bool { self.last == 0 }

    /// Take the new `edges` at `now`.
    pub const fn step(&mut self, now: Millis, edges: u32) {
        self.edges = self.edges.saturating_add(edges);
        if now.since(self.since) >= WINDOW {
            self.last = self.edges;
            self.edges = 0;
            self.since = now;
        }
    }
}
