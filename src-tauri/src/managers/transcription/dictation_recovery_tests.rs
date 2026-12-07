//! Pure recovery-helper tests, not native inference or microphone soak evidence.
use super::{recover, Transcription};
use crate::engine_supervisor::EngineError;
use crate::latency::LatencySession;
use std::cell::Cell;
use std::time::Instant;

fn transcription(text: &str) -> Transcription {
    Transcription {
        text: text.into(),
        language: None,
    }
}

fn error(result: anyhow::Result<Transcription>) -> anyhow::Error {
    match result {
        Err(error) => error,
        Ok(_) => panic!("recovery must return the expected error"),
    }
}

#[test]
fn successful_batch_is_preferred_over_the_last_partial_and_called_once() {
    let calls = Cell::new(0);
    let result = recover(Some("streamed partial".into()), true, || {
        calls.set(calls.get() + 1);
        Ok(transcription(" complete batch text "))
    })
    .unwrap();
    assert_eq!(result.text, " complete batch text ");
    assert_eq!(calls.get(), 1);
}

#[test]
fn failed_batch_recovers_the_last_partial_without_changing_its_text() {
    let calls = Cell::new(0);
    let result = recover(
        Some(" last partial, with punctuation! ".into()),
        true,
        || {
            calls.set(calls.get() + 1);
            Err(EngineError::Failed("forced batch failure".into()).into())
        },
    )
    .unwrap();
    assert_eq!(result.text, " last partial, with punctuation! ");
    assert!(result.language.is_none());
    assert_eq!(calls.get(), 1);
}

#[test]
fn empty_or_whitespace_batch_recovers_the_last_partial() {
    for batch_text in ["", " \t\r\n"] {
        let calls = Cell::new(0);
        let result = recover(Some("last partial".into()), true, || {
            calls.set(calls.get() + 1);
            Ok(transcription(batch_text))
        })
        .unwrap();
        assert_eq!(result.text, "last partial");
        assert!(result.language.is_none());
        assert_eq!(calls.get(), 1);
    }
}

#[test]
fn explicit_cancellation_never_becomes_partial_text_even_with_error_context() {
    for partial in [None, Some("last partial"), Some(" \t")] {
        for contextual in [false, true] {
            let calls = Cell::new(0);
            let failure = error(recover(partial.map(str::to_owned), true, || {
                calls.set(calls.get() + 1);
                let cancelled = anyhow::Error::new(EngineError::Cancelled);
                Err(if contextual {
                    cancelled.context("batch cancelled during recovery")
                } else {
                    cancelled
                })
            }));
            assert!(matches!(
                failure.downcast_ref::<EngineError>(),
                Some(EngineError::Cancelled)
            ));
            assert_eq!(calls.get(), 1);
            if contextual {
                assert_eq!(failure.to_string(), "batch cancelled during recovery");
            }
        }
    }
}

#[test]
fn missing_or_blank_partial_preserves_the_original_batch_error_and_context() {
    for partial in [None, Some(""), Some(" \t\n")] {
        let failure = error(recover(partial.map(str::to_owned), true, || {
            Err(
                anyhow::Error::new(EngineError::Failed("original failure".into()))
                    .context("original batch context"),
            )
        }));
        assert_eq!(failure.to_string(), "original batch context");
        assert!(matches!(
            failure.downcast_ref::<EngineError>(),
            Some(EngineError::Failed(message)) if message == "original failure"
        ));
    }
}

#[test]
fn missing_or_blank_partial_preserves_the_original_empty_batch_result() {
    for partial in [None, Some(""), Some(" \t\n")] {
        for batch_text in ["", " \t\r\n"] {
            let result = recover(partial.map(str::to_owned), true, || {
                Ok(transcription(batch_text))
            })
            .unwrap();
            assert_eq!(result.text, batch_text);
            assert!(result.language.is_none());
        }
    }
}

#[test]
fn incomplete_audio_returns_the_last_partial_without_invoking_batch() {
    let result = recover(Some("saved partial".into()), false, || {
        panic!("incomplete audio must never be decoded in batch")
    })
    .unwrap();
    assert_eq!(result.text, "saved partial");
    assert!(result.language.is_none());
}

#[test]
fn incomplete_audio_without_a_nonempty_partial_errors_without_invoking_batch() {
    for partial in [None, Some(""), Some(" \t\n")] {
        let failure = error(recover(partial.map(str::to_owned), false, || {
            panic!("incomplete audio must never be decoded in batch")
        }));
        assert!(failure.to_string().contains("incomplete batch result"));
        assert!(failure.to_string().contains("five-minute buffer"));
    }
}

#[test]
fn explicit_latency_fallback_marker_is_sticky_shared_and_session_local() {
    // These explicit markers check report semantics only. The recovery helper
    // has no latency argument and these calls do not prove native execution.
    let session = LatencySession::new(41, Instant::now());
    let clone = session.clone();
    assert!(!session.report().fallback_used);
    assert!(!session.report().stream_mode);
    clone.fallback();
    assert!(session.report().fallback_used);
    session.stream_started();
    session.partial();
    session.fallback();
    session.release(Instant::now());
    session.final_text();
    let report = clone.report();
    assert!(report.fallback_used);
    assert!(report.stream_mode);
    assert_eq!(report.partial_count, 1);
    let next = LatencySession::new(42, Instant::now()).report();
    assert!(!next.fallback_used);
    assert!(!next.stream_mode);
    assert_eq!(next.partial_count, 0);
    assert_eq!(next.first_partial_ms, None);
}

#[test]
fn two_hundred_independent_helper_sessions_do_not_leak_text_errors_or_flags() {
    let mut retained_sessions = Vec::new();
    for id in 0..200u64 {
        let session = LatencySession::new(id, Instant::now());
        let initial = session.report();
        assert_eq!(initial.session_id, id);
        assert!(!initial.fallback_used);
        assert_eq!(initial.partial_count, 0);
        let mode = id % 6;
        let batch_text = format!("batch session {id}");
        let partial_text = format!("partial session {id}");
        let calls = Cell::new(0);
        let partial = (mode < 4).then(|| partial_text.clone());
        let result = recover(partial, mode != 3, || {
            calls.set(calls.get() + 1);
            match mode {
                0 => Ok(transcription(&batch_text)),
                2 => Ok(transcription("")),
                5 => Err(EngineError::Cancelled.into()),
                _ => Err(EngineError::Failed(format!("batch failure {id}")).into()),
            }
        });
        match mode {
            0 => assert_eq!(result.unwrap().text, batch_text),
            1..=3 => assert_eq!(result.unwrap().text, partial_text),
            4 => assert!(matches!(
                error(result).downcast_ref::<EngineError>(),
                Some(EngineError::Failed(message)) if message == &format!("batch failure {id}")
            )),
            _ => assert!(matches!(
                error(result).downcast_ref::<EngineError>(),
                Some(EngineError::Cancelled)
            )),
        }
        assert_eq!(calls.get(), usize::from(mode != 3));
        // Deliberately mark alternating reports to detect shared session state;
        // this is not an assertion about the controller's fallback wiring.
        if id % 2 == 0 {
            session.fallback();
        }
        retained_sessions.push(session);
    }
    assert_eq!(retained_sessions.len(), 200);
    for (id, session) in retained_sessions.iter().enumerate() {
        let report = session.report();
        assert_eq!(report.session_id, id as u64);
        assert_eq!(report.fallback_used, id % 2 == 0);
        assert_eq!(report.partial_count, 0);
        assert!(!report.stream_mode);
    }
}
