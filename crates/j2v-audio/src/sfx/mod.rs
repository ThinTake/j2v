//! Procedural UI sound effects: deterministic DSP synthesis.
//!
//! Catalog and authoring types live in `j2v_types::sfx` (validator access);
//! this module owns PCM generation ([`synth`]) over small [`dsp`] primitives.

pub mod dsp;
pub mod schedule;
pub mod synth;

pub use schedule::{collect_auto_sfx_events, SfxEvent};
pub use synth::synthesize;
