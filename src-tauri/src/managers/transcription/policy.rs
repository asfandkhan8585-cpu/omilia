//! How audio is decoded: the one place the model's traits and the settings
//! choose between streaming, long-form chunking and a single run.

use crate::audio_toolkit::audio::VadPolicy;
use crate::engine_supervisor::LoadedInfo;

/// Qwen's audio is the primary batch input, not a capped live-recovery copy.
/// Preserve every raw sample with the existing unfiltered batch capture policy.
pub fn capture_policy(architecture: Option<&str>) -> VadPolicy {
    if architecture == Some("qwen3_asr") {
        VadPolicy::Disabled
    } else {
        VadPolicy::StreamingRaw
    }
}

/// What a model can do that decides how its audio is decoded.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ModelTraits {
    /// Qwen3-ASR uses its normal batch path only after recording stops.
    pub release_only: bool,
    /// Decodes audio incrementally as it is recorded.
    pub streaming: bool,
    /// Keeps its accuracy on audio longer than its native window in one run
    /// (whisper today).
    pub long_form: bool,
}

impl ModelTraits {
    /// The loaded model's own traits: the authority once a model is loaded.
    pub fn of(info: &LoadedInfo) -> Self {
        Self {
            release_only: info.arch == "qwen3_asr",
            streaming: info.capabilities.supports_streaming,
            long_form: info.supports_long_form,
        }
    }
}

/// How a recording is decoded while it is still going.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LiveDecode {
    /// Record now; use the normal batch decoder when the hotkey is released.
    AfterRelease,
    /// The model decodes the audio as it arrives.
    Stream,
    /// Batch-only model, using overlapping windows while recording.
    Incremental,
}

/// How a whole clip is decoded: a recording without a live result, a
/// re-transcribed history entry, or a file from the CLI.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchDecode {
    /// Cut at pauses into chunks of about 30 s, each decoded in turn; a clip
    /// of 40 s or less is one chunk.
    Chunked,
    /// One run.
    Whole,
}

/// Qwen3-ASR waits for release. All other models keep native streaming or
/// incremental windows, independently of the batch chunking setting.
pub fn live_decode(model: ModelTraits, _long_form_chunking: bool) -> LiveDecode {
    if model.release_only {
        LiveDecode::AfterRelease
    } else if model.streaming {
        LiveDecode::Stream
    } else {
        LiveDecode::Incremental
    }
}

/// As live, except that a streaming model takes a whole clip in one run, as
/// it did before long-form chunking existed.
pub fn batch_decode(model: ModelTraits, long_form_chunking: bool) -> BatchDecode {
    if long_form_chunking && !model.long_form && !model.streaming {
        BatchDecode::Chunked
    } else {
        BatchDecode::Whole
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loaded_model(arch: &str, variant: &str, streaming: bool, long_form: bool) -> LoadedInfo {
        serde_json::from_value(serde_json::json!({
            "arch": arch,
            "variant": variant,
            "backend": "CPU",
            "device": "test CPU",
            "on_gpu": false,
            "capabilities": {
                "native_sample_rate": 16000,
                "translate_target_languages": [],
                "max_timestamp_kind": "Segment",
                "supports_streaming": streaming,
                "supports_translate": false,
                "supports_language_detect": false,
                "supports_spec_decode": false,
                "max_audio_ms": 0,
                "languages": ["en"]
            },
            "supports_initial_prompt": false,
            "supports_long_form": long_form,
            "supports_vocabulary": false
        }))
        .expect("loaded model fixture must match the worker protocol")
    }

    #[test]
    fn qwen_primary_batch_audio_is_not_a_capped_recovery_copy() {
        assert_eq!(capture_policy(Some("qwen3_asr")), VadPolicy::Disabled);
    }

    #[test]
    fn every_other_architecture_keeps_capped_live_recovery_audio() {
        for arch in crate::managers::model_capabilities::KNOWN_ARCHES {
            if *arch != "qwen3_asr" {
                assert_eq!(capture_policy(Some(arch)), VadPolicy::StreamingRaw);
            }
        }
        for arch in [None, Some("custom_unknown"), Some("renamed-Qwen3-ASR")] {
            assert_eq!(capture_policy(arch), VadPolicy::StreamingRaw);
        }
    }

    #[test]
    fn non_qwen_model_traits_and_settings_keep_live_inference() {
        for streaming in [false, true] {
            for long_form in [false, true] {
                for chunking in [false, true] {
                    assert_eq!(
                        live_decode(
                            ModelTraits {
                                release_only: false,
                                streaming,
                                long_form
                            },
                            chunking
                        ),
                        if streaming {
                            LiveDecode::Stream
                        } else {
                            LiveDecode::Incremental
                        }
                    );
                }
            }
        }
    }

    #[test]
    fn both_qwen_sizes_and_renamed_variants_wait_for_release() {
        for variant in ["Qwen3-ASR-0.6B", "Qwen3-ASR-1.7B", "renamed-local-Q4_K_M"] {
            for streaming in [false, true] {
                for long_form in [false, true] {
                    let model =
                        ModelTraits::of(&loaded_model("qwen3_asr", variant, streaming, long_form));
                    for chunking in [false, true] {
                        assert_eq!(live_decode(model, chunking), LiveDecode::AfterRelease);
                    }
                }
            }
        }
    }

    #[test]
    fn every_other_known_architecture_keeps_its_previous_live_path() {
        for arch in crate::managers::model_capabilities::KNOWN_ARCHES {
            if *arch == "qwen3_asr" {
                continue;
            }
            for streaming in [false, true] {
                for long_form in [false, true] {
                    let model = ModelTraits::of(&loaded_model(
                        arch,
                        "normal-variant",
                        streaming,
                        long_form,
                    ));
                    for chunking in [false, true] {
                        assert_eq!(
                            live_decode(model, chunking),
                            if streaming {
                                LiveDecode::Stream
                            } else {
                                LiveDecode::Incremental
                            },
                            "unexpected change for architecture {arch}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn qwen_name_in_another_architecture_does_not_disable_live_decoding() {
        for arch in ["canary_qwen", "custom_unknown", "whisper"] {
            for streaming in [false, true] {
                let model = ModelTraits::of(&loaded_model(
                    arch,
                    "Qwen3-ASR-1.7B-renamed",
                    streaming,
                    false,
                ));
                assert_eq!(
                    live_decode(model, true),
                    if streaming {
                        LiveDecode::Stream
                    } else {
                        LiveDecode::Incremental
                    }
                );
            }
        }
    }

    #[test]
    fn release_only_routing_does_not_override_batch_settings() {
        for arch in ["qwen3_asr", "whisper", "canary_qwen", "custom_unknown"] {
            for streaming in [false, true] {
                for long_form in [false, true] {
                    let model = ModelTraits::of(&loaded_model(
                        arch,
                        "normal-variant",
                        streaming,
                        long_form,
                    ));
                    for chunking in [false, true] {
                        assert_eq!(
                            batch_decode(model, chunking),
                            if chunking && !long_form && !streaming {
                                BatchDecode::Chunked
                            } else {
                                BatchDecode::Whole
                            }
                        );
                    }
                }
            }
        }
    }
}
