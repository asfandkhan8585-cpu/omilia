//! Keep speech uninterrupted for TinyASR's native Silero VAD.
//! A fixed-language live stream retains a bounded recovery copy. Auto that
//! must detect a language after release retains its complete primary audio,
//! just like the application's previous unfiltered batch-decoding path.
use crate::audio_toolkit::audio::VadPolicy;

pub fn capture_policy(deferred_primary_decode: bool) -> VadPolicy {
    if deferred_primary_decode {
        VadPolicy::Disabled
    } else {
        VadPolicy::StreamingRaw
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tinyasr_fixed_language_keeps_bounded_live_recovery() {
        assert_eq!(capture_policy(false), VadPolicy::StreamingRaw);
    }
    #[test]
    fn tinyasr_deferred_auto_preserves_full_primary_audio() {
        assert_eq!(capture_policy(true), VadPolicy::Disabled);
    }
}
