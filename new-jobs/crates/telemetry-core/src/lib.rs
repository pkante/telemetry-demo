//! Shared building blocks for the Rust telemetry stream processors.
//!
//! Every job is a [`Job`]: an incremental processor that receives parsed events one at a
//! time, keeps keyed state, and emits its results. The semantics here mirror the legacy
//! Spark helpers in `old-jobs/src/main/scala/com/demo/telemetry/common/`.

pub mod cleaning;
pub mod event;
pub mod job;
pub mod privacy;
pub mod runtime;
pub mod testing;

pub use cleaning::{is_on_time, Dedup, LATE_CUTOFF_MS};
pub use event::{parse_line, Envelope, RawEvent};
pub use job::Job;
pub use privacy::{coarse, CoarseLocation};
