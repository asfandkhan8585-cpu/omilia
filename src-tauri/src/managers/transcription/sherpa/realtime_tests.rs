use super::*;
use anyhow::bail;
use std::cell::RefCell;
use std::rc::Rc;

#[derive(Default)]
struct Observed {
    calls: Vec<&'static str>,
    audio: Vec<Vec<f32>>,
    suppress_partials: bool,
}

#[derive(Default)]
struct RecordingEngine {
    observed: Rc<RefCell<Observed>>,
    fail_at: Option<&'static str>,
}

impl RecordingEngine {
    fn step(&self, name: &'static str) -> Result<()> {
        self.observed.borrow_mut().calls.push(name);
        if self.fail_at == Some(name) {
            bail!("forced {name} failure");
        }
        Ok(())
    }
}

impl DictationEngine for RecordingEngine {
    fn start(&mut self) -> Result<()> {
        self.step("start")
    }

    fn push_audio(&mut self, pcm: Vec<f32>) -> Result<()> {
        self.step("push")?;
        self.observed.borrow_mut().audio.push(pcm);
        Ok(())
    }

    fn poll_partial(&mut self) -> Result<Option<String>> {
        self.step("poll")?;
        let state = self.observed.borrow();
        Ok((!state.suppress_partials).then(|| format!("partial {}", state.audio.len())))
    }

    fn finish(&mut self) -> Result<Transcription> {
        self.step("finish")?;
        Ok(Transcription {
            text: "final text".into(),
            language: None,
        })
    }

    fn cancel(&mut self) {
        self.observed.borrow_mut().calls.push("cancel");
    }

    fn is_streaming(&self) -> bool {
        true
    }
}

#[test]
fn start_error_is_returned_and_cancels_partially_initialized_engine_once() {
    let mut engine = RecordingEngine {
        fail_at: Some("start"),
        ..Default::default()
    };
    let observed = Rc::clone(&engine.observed);
    let error = Feeder::new(&mut engine).err().unwrap();
    assert_eq!(error.to_string(), "forced start failure");
    assert_eq!(observed.borrow().calls, ["start", "cancel"]);
    assert!(observed.borrow().audio.is_empty());
}

#[test]
fn arbitrary_frame_boundaries_preserve_every_sample_in_order() {
    let input: Vec<f32> = (0..CHUNK_SAMPLES * 3 + 17).map(|n| n as f32).collect();
    for frame_size in [
        1,
        3,
        257,
        CHUNK_SAMPLES - 1,
        CHUNK_SAMPLES,
        CHUNK_SAMPLES + 1,
        7000,
    ] {
        let mut engine = RecordingEngine::default();
        let observed = Rc::clone(&engine.observed);
        {
            let mut feeder = Feeder::new(&mut engine).unwrap();
            for frame in input.chunks(frame_size) {
                feeder.push(&[]).unwrap();
                feeder.push(frame).unwrap();
            }
            assert_eq!(feeder.received, input.len());
            assert_eq!(feeder.chunks, 3);
            feeder.finish().unwrap();
            assert_eq!(feeder.chunks, 4);
        }
        let state = observed.borrow();
        let flattened: Vec<f32> = state.audio.iter().flatten().copied().collect();
        assert_eq!(flattened, input, "frame size {frame_size}");
        assert_eq!(
            state.audio.iter().map(Vec::len).collect::<Vec<_>>(),
            [CHUNK_SAMPLES, CHUNK_SAMPLES, CHUNK_SAMPLES, 17]
        );
    }
}

#[test]
fn full_chunks_are_pushed_and_polled_immediately_before_finish() {
    assert_eq!(CHUNK_SAMPLES, 2560);
    let mut engine = RecordingEngine::default();
    let observed = Rc::clone(&engine.observed);
    let mut feeder = Feeder::new(&mut engine).unwrap();
    feeder.push(&vec![0.25; CHUNK_SAMPLES - 1]).unwrap();
    assert_eq!(observed.borrow().calls, ["start"]);
    feeder.push(&[0.5]).unwrap();
    assert_eq!(observed.borrow().calls, ["start", "push", "poll"]);
    assert_eq!(feeder.latest, "partial 1");
    feeder.push(&vec![0.75; CHUNK_SAMPLES * 2]).unwrap();
    assert_eq!(
        observed.borrow().calls,
        ["start", "push", "poll", "push", "poll", "push", "poll"]
    );
    assert_eq!(feeder.latest, "partial 3");
    assert_eq!(feeder.chunks, 3);
    assert_eq!(feeder.finish().unwrap().text, "final text");
    drop(feeder);
    assert_eq!(
        observed.borrow().calls,
        ["start", "push", "poll", "push", "poll", "push", "poll", "finish", "cancel"]
    );
}

#[test]
fn finish_flushes_the_unpadded_tail_once_and_drop_does_not_refeed_it() {
    let mut engine = RecordingEngine::default();
    let observed = Rc::clone(&engine.observed);
    let mut feeder = Feeder::new(&mut engine).unwrap();
    feeder.push(&[1.0, 2.0, 3.0]).unwrap();
    assert!(observed.borrow().audio.is_empty());
    feeder.finish().unwrap();
    assert_eq!(feeder.chunks, 1);
    assert_eq!(feeder.latest, "partial 1");
    drop(feeder);
    let state = observed.borrow();
    assert_eq!(state.audio, [vec![1.0, 2.0, 3.0]]);
    assert_eq!(state.calls, ["start", "push", "poll", "finish", "cancel"]);
}

#[test]
fn empty_input_finishes_without_feeding_or_polling_empty_chunks() {
    let mut engine = RecordingEngine::default();
    let observed = Rc::clone(&engine.observed);
    let mut feeder = Feeder::new(&mut engine).unwrap();
    feeder.push(&[]).unwrap();
    assert_eq!(feeder.received, 0);
    assert_eq!(feeder.chunks, 0);
    assert!(feeder.latest.is_empty());
    assert_eq!(feeder.finish().unwrap().text, "final text");
    drop(feeder);
    assert_eq!(observed.borrow().calls, ["start", "finish", "cancel"]);
    assert!(observed.borrow().audio.is_empty());
}

#[test]
fn dropping_an_unfinished_feeder_cancels_once_and_discards_pending_tail() {
    for samples in [0, 7, CHUNK_SAMPLES + 7] {
        let mut engine = RecordingEngine::default();
        let observed = Rc::clone(&engine.observed);
        {
            let mut feeder = Feeder::new(&mut engine).unwrap();
            feeder.push(&vec![0.25; samples]).unwrap();
        }
        let state = observed.borrow();
        let expected = if samples < CHUNK_SAMPLES {
            vec!["start", "cancel"]
        } else {
            vec!["start", "push", "poll", "cancel"]
        };
        assert_eq!(state.calls, expected);
        assert_eq!(state.audio.len(), samples / CHUNK_SAMPLES);
        assert!(state.audio.iter().all(|pcm| pcm.len() == CHUNK_SAMPLES));
    }
}

#[test]
fn feed_and_poll_errors_propagate_and_drop_cleans_up_without_finish() {
    for stage in ["push", "poll"] {
        let mut engine = RecordingEngine {
            fail_at: Some(stage),
            ..Default::default()
        };
        let observed = Rc::clone(&engine.observed);
        {
            let mut feeder = Feeder::new(&mut engine).unwrap();
            let error = feeder.push(&vec![0.25; CHUNK_SAMPLES]).unwrap_err();
            assert_eq!(error.to_string(), format!("forced {stage} failure"));
        }
        let expected = if stage == "push" {
            vec!["start", "push", "cancel"]
        } else {
            vec!["start", "push", "poll", "cancel"]
        };
        assert_eq!(observed.borrow().calls, expected);
    }
}

#[test]
fn finish_tail_feed_poll_and_engine_errors_propagate_and_release_once() {
    for stage in ["push", "poll", "finish"] {
        let mut engine = RecordingEngine {
            fail_at: Some(stage),
            ..Default::default()
        };
        let observed = Rc::clone(&engine.observed);
        {
            let mut feeder = Feeder::new(&mut engine).unwrap();
            feeder.push(&[0.25]).unwrap();
            let error = feeder.finish().err().unwrap();
            assert_eq!(error.to_string(), format!("forced {stage} failure"));
        }
        let expected = match stage {
            "push" => vec!["start", "push", "cancel"],
            "poll" => vec!["start", "push", "poll", "cancel"],
            _ => vec!["start", "push", "poll", "finish", "cancel"],
        };
        assert_eq!(observed.borrow().calls, expected);
    }
}

#[test]
fn a_poll_without_new_text_preserves_the_last_partial() {
    let mut engine = RecordingEngine::default();
    let observed = Rc::clone(&engine.observed);
    let mut feeder = Feeder::new(&mut engine).unwrap();
    feeder.push(&vec![0.25; CHUNK_SAMPLES]).unwrap();
    assert_eq!(feeder.latest, "partial 1");
    observed.borrow_mut().suppress_partials = true;
    feeder.push(&vec![0.5; CHUNK_SAMPLES]).unwrap();
    assert_eq!(feeder.latest, "partial 1");
    assert_eq!(observed.borrow().audio.len(), 2);
}

#[test]
fn streaming_continues_beyond_five_minutes_in_order_with_a_bounded_tail() {
    const RECOVERY_CAP: usize = 4_800_000;
    assert_eq!(CHUNK_SAMPLES, 2560);
    let input: Vec<f32> = (0..RECOVERY_CAP + CHUNK_SAMPLES * 3 + 17)
        .map(|n| n as f32)
        .collect();
    // Exercise both ordinary frame boundaries and one input larger than the
    // entire recovery limit. Neither may cap or truncate live recognition.
    for frame_size in [3333, input.len()] {
        let mut engine = RecordingEngine::default();
        let observed = Rc::clone(&engine.observed);
        let mut feeder = Feeder::new(&mut engine).unwrap();
        let mut supplied = 0;
        for frame in input.chunks(frame_size) {
            feeder.push(frame).unwrap();
            supplied += frame.len();
            assert_eq!(feeder.received, supplied);
            assert_eq!(feeder.chunks, supplied / CHUNK_SAMPLES);
            assert_eq!(feeder.tail.len(), supplied % CHUNK_SAMPLES);
            assert!(feeder.tail.len() < CHUNK_SAMPLES);
            assert!(feeder.tail.capacity() <= CHUNK_SAMPLES);
        }
        assert!(feeder.received > RECOVERY_CAP);
        assert_eq!(feeder.tail, input[input.len() - 17..]);
        assert_eq!(feeder.finish().unwrap().text, "final text");
        assert!(feeder.tail.is_empty());
        assert!(feeder.tail.capacity() <= CHUNK_SAMPLES);
        drop(feeder);
        let state = observed.borrow();
        assert_eq!(state.audio.iter().map(Vec::len).sum::<usize>(), input.len());
        assert!(state
            .audio
            .iter()
            .flatten()
            .copied()
            .eq(input.iter().copied()));
        let (tail, full_chunks) = state.audio.split_last().unwrap();
        assert_eq!(tail.len(), 17);
        assert!(full_chunks.iter().all(|pcm| pcm.len() == CHUNK_SAMPLES));
    }
}
