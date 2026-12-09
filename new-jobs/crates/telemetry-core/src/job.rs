use serde::Serialize;

use crate::event::RawEvent;

/// A telemetry stream processor.
///
/// The runtime feeds every parsed event to [`Job::accept`] in arrival order; the job ignores
/// events it does not consume. Results must not depend on arrival order: duplicates, late and
/// out-of-order events are all handled inside the job, so replays and re-deliveries are safe.
pub trait Job: Default {
    type Output: Serialize;

    /// Job name; matches the legacy job and the `test-data/expected/<name>.jsonl` file.
    const NAME: &'static str;

    fn accept(&mut self, event: &RawEvent);

    /// Emits results sorted by the job's key columns.
    fn finish(self) -> Vec<Self::Output>;
}
