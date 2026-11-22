pub mod elevenlabs;
pub mod openai_compat;
pub mod sarvam;

#[cfg(test)]
mod mock_tests;

pub use elevenlabs::synthesize as synthesize_elevenlabs;
pub use openai_compat::synthesize as synthesize_openai_compat;
pub use sarvam::synthesize as synthesize_sarvam;
