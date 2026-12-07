//! Engine boundary for dictation. Native Omilia live decoding remains unchanged;
//! this milestone routes its batch paths through the same controller used by tests.

use anyhow::Result;

use super::Transcription;

pub(super) trait DictationEngine {
    fn start(&mut self) -> Result<()>;
    fn push_audio(&mut self, pcm: Vec<f32>) -> Result<()>;
    fn poll_partial(&mut self) -> Result<Option<String>>;
    fn finish(&mut self) -> Result<Transcription>;
    fn cancel(&mut self);
    fn is_streaming(&self) -> bool;
}

/// Existing batch engines decode only at finish. The first owned audio buffer
/// moves into the adapter, avoiding a second whole-recording allocation.
pub(super) struct BatchEngine<F> {
    decode: F,
    audio: Vec<f32>,
}

impl<F> BatchEngine<F> {
    pub(super) fn new(decode: F) -> Self {
        Self {
            decode,
            audio: Vec::new(),
        }
    }
}

impl<F> DictationEngine for BatchEngine<F>
where
    F: FnMut(Vec<f32>) -> Result<Transcription>,
{
    fn start(&mut self) -> Result<()> {
        self.audio.clear();
        Ok(())
    }

    fn push_audio(&mut self, mut pcm: Vec<f32>) -> Result<()> {
        if self.audio.is_empty() {
            self.audio = pcm;
        } else {
            self.audio.append(&mut pcm);
        }
        Ok(())
    }

    fn poll_partial(&mut self) -> Result<Option<String>> {
        Ok(None)
    }

    fn finish(&mut self) -> Result<Transcription> {
        (self.decode)(std::mem::take(&mut self.audio))
    }

    fn cancel(&mut self) {
        self.audio.clear();
    }

    fn is_streaming(&self) -> bool {
        false
    }
}

/// Feed and poll before finalizing. Chunks are consumed as the iterator yields
/// them; no collection or wait for a complete recording occurs in this helper.
/// Callers can also drive the engine methods directly for a live session.
pub(super) fn run_engine(
    engine: &mut dyn DictationEngine,
    chunks: impl IntoIterator<Item = Vec<f32>>,
    mut on_partial: impl FnMut(String),
) -> Result<Transcription> {
    let result = (|| {
        engine.start()?;
        for pcm in chunks {
            engine.push_audio(pcm)?;
            if let Some(text) = engine.poll_partial()? {
                if engine.is_streaming() {
                    on_partial(text);
                }
            }
        }
        engine.finish()
    })();
    if result.is_err() {
        // Includes a start that allocated resources before it failed.
        engine.cancel();
    }
    result
}

/// Recover only from complete local audio; preserve the last streamed text
/// if batch fails or returns empty. Explicit cancellation never becomes text.
pub(super) fn recover(
    last_partial: Option<String>,
    audio_complete: bool,
    batch: impl FnOnce() -> Result<Transcription>,
) -> Result<Transcription> {
    let result = if audio_complete {
        batch()
    } else {
        Err(anyhow::anyhow!(
            "Recovery audio exceeds the five-minute buffer; refusing an incomplete batch result"
        ))
    };
    match result {
        Ok(text) if !text.text.trim().is_empty() => Ok(text),
        Err(error)
            if error
                .downcast_ref::<crate::engine_supervisor::EngineError>()
                .is_some_and(|e| matches!(e, crate::engine_supervisor::EngineError::Cancelled)) =>
        {
            Err(error)
        }
        result => {
            if let Some(text) = last_partial.filter(|text| !text.trim().is_empty()) {
                Ok(Transcription {
                    text,
                    language: None,
                })
            } else {
                result
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    struct MockStreaming {
        calls: Rc<RefCell<Vec<&'static str>>>,
        fail_at: Option<&'static str>,
        streaming: bool,
        queued: Option<String>,
        frames: usize,
    }

    impl MockStreaming {
        fn new(calls: Rc<RefCell<Vec<&'static str>>>) -> Self {
            Self {
                calls,
                fail_at: None,
                streaming: true,
                queued: None,
                frames: 0,
            }
        }

        fn step(&self, stage: &'static str) -> Result<()> {
            self.calls.borrow_mut().push(stage);
            if self.fail_at == Some(stage) {
                anyhow::bail!("forced {stage} failure");
            }
            Ok(())
        }
    }

    impl DictationEngine for MockStreaming {
        fn start(&mut self) -> Result<()> {
            self.step("start")
        }

        fn push_audio(&mut self, _pcm: Vec<f32>) -> Result<()> {
            self.step("push")?;
            self.frames += 1;
            self.queued = Some(format!("partial {}", self.frames));
            Ok(())
        }

        fn poll_partial(&mut self) -> Result<Option<String>> {
            self.step("poll")?;
            Ok(self.queued.take())
        }

        fn finish(&mut self) -> Result<Transcription> {
            self.step("finish")?;
            Ok(Transcription {
                text: format!("final {}", self.frames),
                language: None,
            })
        }

        fn cancel(&mut self) {
            self.calls.borrow_mut().push("cancel");
        }

        fn is_streaming(&self) -> bool {
            self.streaming
        }
    }

    #[test]
    fn controller_delivers_mock_partials_before_next_chunk_and_finish() {
        let calls = Rc::new(RefCell::new(Vec::new()));
        let mut engine = MockStreaming::new(Rc::clone(&calls));
        let callbacks = Cell::new(0);
        let mut yielded = 0;
        let chunks = std::iter::from_fn(|| {
            // The controller must deliver the preceding partial before asking
            // the source for more audio, rather than collecting the iterator.
            assert_eq!(callbacks.get(), yielded);
            if yielded == 3 {
                return None;
            }
            yielded += 1;
            Some(vec![0.25; 2560])
        });
        let mut partials = Vec::new();
        let result = run_engine(&mut engine, chunks, |partial| {
            assert!(!calls.borrow().contains(&"finish"));
            calls.borrow_mut().push("callback");
            callbacks.set(callbacks.get() + 1);
            partials.push(partial);
        })
        .unwrap();
        assert_eq!(partials, ["partial 1", "partial 2", "partial 3"]);
        assert_eq!(result.text, "final 3");
        assert_eq!(calls.borrow().last(), Some(&"finish"));
        assert!(!calls.borrow().contains(&"cancel"));
    }

    #[test]
    fn controller_cancels_once_on_each_engine_error() {
        for stage in ["start", "push", "poll", "finish"] {
            let calls = Rc::new(RefCell::new(Vec::new()));
            let mut engine = MockStreaming::new(Rc::clone(&calls));
            engine.fail_at = Some(stage);
            let result = run_engine(&mut engine, [vec![0.5]], |_| {});
            let error = match result {
                Err(error) => error,
                Ok(_) => panic!("forced engine error must propagate"),
            };
            assert_eq!(error.to_string(), format!("forced {stage} failure"));
            let expected: &[&str] = match stage {
                "start" => &["start", "cancel"],
                "push" => &["start", "push", "cancel"],
                "poll" => &["start", "push", "poll", "cancel"],
                "finish" => &["start", "push", "poll", "finish", "cancel"],
                _ => unreachable!(),
            };
            assert_eq!(calls.borrow().as_slice(), expected);
        }
    }

    #[test]
    fn batch_buffers_chunks_in_order_and_decodes_only_at_finish() {
        let decoded = RefCell::new(Vec::new());
        let mut engine = BatchEngine::new(|audio: Vec<f32>| {
            decoded.borrow_mut().push(audio);
            Ok(Transcription {
                text: "batch final".to_string(),
                language: None,
            })
        });
        engine.start().unwrap();
        assert!(!engine.is_streaming());
        for chunk in [vec![1.0, 2.0], vec![], vec![3.0, 4.0]] {
            engine.push_audio(chunk).unwrap();
            assert_eq!(engine.poll_partial().unwrap(), None);
            assert!(decoded.borrow().is_empty());
        }
        assert_eq!(engine.finish().unwrap().text, "batch final");
        assert_eq!(*decoded.borrow(), [vec![1.0, 2.0, 3.0, 4.0]]);
    }

    #[test]
    fn batch_cancel_and_restart_discard_previous_audio() {
        let decoded = RefCell::new(Vec::new());
        let mut engine = BatchEngine::new(|audio: Vec<f32>| {
            decoded.borrow_mut().push(audio);
            Ok(Transcription {
                text: String::new(),
                language: None,
            })
        });
        engine.start().unwrap();
        engine.push_audio(vec![1.0]).unwrap();
        engine.cancel();
        assert!(decoded.borrow().is_empty());
        engine.start().unwrap();
        engine.push_audio(vec![2.0]).unwrap();
        // Starting over is also a reset, without a preceding cancel.
        engine.start().unwrap();
        engine.push_audio(vec![3.0]).unwrap();
        engine.finish().unwrap();
        assert_eq!(*decoded.borrow(), [vec![3.0]]);
    }

    #[test]
    fn batch_moves_first_owned_chunk_into_decoder_without_copying() {
        let audio = vec![0.25; 16_000];
        let original = audio.as_ptr();
        let decoded = Cell::new(false);
        let mut engine = BatchEngine::new(|audio: Vec<f32>| {
            assert!(std::ptr::eq(audio.as_ptr(), original));
            assert_eq!(audio.len(), 16_000);
            decoded.set(true);
            Ok(Transcription {
                text: String::new(),
                language: None,
            })
        });
        run_engine(&mut engine, [audio], |_| panic!("batch has no partials")).unwrap();
        assert!(decoded.get());
    }

    #[test]
    fn nonstreaming_engine_cannot_publish_live_partials() {
        let mut engine = MockStreaming::new(Rc::new(RefCell::new(Vec::new())));
        engine.streaming = false;
        let result = run_engine(&mut engine, [vec![0.5]], |_| {
            panic!("nonstreaming preview must not be emitted as a live partial");
        })
        .unwrap();
        assert_eq!(result.text, "final 1");
    }
}

#[cfg(test)]
#[path = "dictation_recovery_tests.rs"]
mod recovery_tests;
