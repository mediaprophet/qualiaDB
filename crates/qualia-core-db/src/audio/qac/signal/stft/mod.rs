//! Current-format Hann-windowed STFT provider and typed candidate producer.
use qualia_audio_dsp::qac::stft_provider as provider;
mod writer;
pub use provider::*;
pub use writer::*;

#[cfg(test)]
mod tests;
