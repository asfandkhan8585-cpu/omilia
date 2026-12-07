use super::*;

fn accept_preview(state: &mut Incremental, text: &str) -> usize {
    let request = state
        .request(false)
        .expect("a live preview must still be requested while speech continues");
    let end = request.end;
    state.accept(request, text.into(), Duration::from_millis(10));
    end
}

fn fill_window(state: &mut Incremental, sample: f32) {
    let remaining = state.window.saturating_sub(state.audio.len());
    state.push(&vec![sample; remaining]);
}

fn displayed(state: &Incremental) -> String {
    let (stable, tentative) = state.preview();
    format!("{stable} {tentative}").trim().to_string()
}

fn reliable_opening() -> (Incremental, String) {
    let mut state = Incremental::new(true);
    state.push(&vec![0.2; INITIAL_WINDOW]);
    accept_preview(&mut state, "reliable opening final anchor");
    let reliable = state.text().to_string();
    assert_eq!(state.result().as_deref(), Some(reliable.as_str()));
    (state, reliable)
}

#[test]
fn sealed_overlap_mismatch_keeps_processing_later_speech_without_trusting_the_join() {
    let (mut state, reliable) = reliable_opening();
    fill_window(&mut state, 0.3);
    let mut end = accept_preview(&mut state, "entirely different middle words");
    assert!(state.result().is_none());
    assert_eq!(state.text(), reliable);

    for index in 0..3 {
        fill_window(&mut state, 0.4);
        let latest = format!("fresh speech from later window {index}");
        let next_end = accept_preview(&mut state, &latest);
        assert!(next_end > end, "later audio must reach another decode");
        end = next_end;
        assert_eq!(displayed(&state), latest);
        assert_eq!(state.text(), reliable);
        assert!(state.result().is_none());
        assert!(state.audio.len() <= MAX_PENDING);
    }

    assert!(state.request(true).is_none());
}

#[test]
fn empty_voiced_seal_does_not_disable_the_remaining_dictation() {
    let (mut state, reliable) = reliable_opening();
    fill_window(&mut state, 0.3);
    accept_preview(&mut state, "");
    assert!(state.result().is_none());
    assert_eq!(state.text(), reliable);

    state.push(&vec![0.4; 4 * RATE]);
    accept_preview(&mut state, "speech resumed after the empty decode");
    assert_eq!(displayed(&state), "speech resumed after the empty decode");
    assert_eq!(state.text(), reliable);
    assert!(state.result().is_none());
    assert!(state.request(true).is_none());
}

#[test]
fn an_empty_first_window_still_allows_later_previews_and_full_audio_recovery() {
    let mut state = Incremental::new(true);
    state.push(&vec![0.2; INITIAL_WINDOW]);
    accept_preview(&mut state, "");
    state.push(&vec![0.3; 4 * RATE]);
    accept_preview(&mut state, "the later speech is visible");

    assert_eq!(displayed(&state), "the later speech is visible");
    assert!(state.text().is_empty());
    assert!(state.result().is_none());
    assert!(state.request(true).is_none());
}

#[test]
fn recovery_previews_continue_beyond_five_minutes_with_bounded_audio() {
    let (mut state, reliable) = reliable_opening();
    fill_window(&mut state, 0.3);
    accept_preview(&mut state, "the overlap could not be aligned");

    for index in 0..25 {
        fill_window(&mut state, 0.4);
        let latest = format!("latest speech in recovery window {index}");
        let request = state
            .request(false)
            .expect("long sessions must keep decoding");
        assert!(request.audio.len() <= WINDOW);
        state.accept(request, latest.clone(), Duration::from_millis(10));
        assert_eq!(displayed(&state), latest);
        assert_eq!(state.text(), reliable);
        assert!(state.result().is_none());
        assert!(state.audio.len() <= MAX_PENDING);
    }

    assert!(state.samples() > 5 * 60 * RATE);
    assert!(state.request(true).is_none());
}

#[test]
fn backlog_resync_discards_an_in_flight_reply_without_underflow_or_stale_text() {
    let (mut state, reliable) = reliable_opening();
    state.push(&vec![0.3; RATE]);
    let stale = state.request(false).expect("start an outstanding preview");
    state.push(&vec![0.4; MAX_PENDING]);
    assert!(state.audio.len() <= MAX_PENDING);

    // Its start/end precede the retained window after backlog recovery. The
    // reply must be ignored before any subtraction or indexing against it.
    state.accept(
        stale,
        "stale reply must stay invisible".into(),
        Duration::from_secs(9),
    );
    assert_eq!(state.text(), reliable);
    assert!(!displayed(&state).contains("stale reply"));

    let current = state
        .request(false)
        .expect("resume from retained newest audio");
    assert_eq!(current.end, state.samples());
    assert!(current.audio.len() <= WINDOW);
    assert_eq!(current.audio.last(), Some(&0.4));
    state.accept(
        current,
        "current speech after the backlog".into(),
        Duration::from_millis(10),
    );
    assert_eq!(displayed(&state), "current speech after the backlog");
    assert_eq!(state.text(), reliable);
    assert!(state.result().is_none());
    assert!(state.request(true).is_none());
}

#[test]
fn capture_retains_the_post_failure_tail_for_complete_release_time_recovery() {
    use crate::audio_toolkit::audio::{CaptureSink, VadPolicy};
    use crate::managers::transcription::{dictation, Transcription};
    use handy_recorder::{AudioChunk, Sink};
    use std::sync::{mpsc, Arc, Mutex};

    fn feed(sink: &mut CaptureSink, samples: usize, value: f32) {
        assert_eq!(samples % 512, 0);
        let frame = [value; 512];
        for _ in 0..samples / 512 {
            sink.process_chunk(AudioChunk {
                samples: &frame,
                valid_frames: frame.len(),
                sample_rate: RATE as u32,
                channels: 1,
            });
        }
    }

    let state = Arc::new(Mutex::new(Incremental::new(true)));
    let live = Arc::clone(&state);
    let (ready, _) = mpsc::channel();
    let mut sink = CaptureSink::new(
        None,
        VadPolicy::StreamingRaw,
        Arc::new(|_| {}),
        Arc::new(move |frame| live.lock().unwrap().push(frame)),
        ready,
        None,
    );

    feed(&mut sink, INITIAL_WINDOW, 0.2);
    let reliable = {
        let mut state = state.lock().unwrap();
        accept_preview(&mut state, "reliable opening final anchor");
        state.text().to_string()
    };
    let until_boundary = {
        let state = state.lock().unwrap();
        state.window - state.audio.len()
    };
    feed(&mut sink, until_boundary, 0.3);
    accept_preview(&mut state.lock().unwrap(), "the window failed to align");

    const TAIL: usize = 4 * RATE;
    feed(&mut sink, TAIL, 0.6);
    let received = {
        let mut state = state.lock().unwrap();
        accept_preview(&mut state, "these final spoken words remain visible");
        assert_eq!(displayed(&state), "these final spoken words remain visible");
        assert_eq!(state.text(), reliable);
        assert!(state.result().is_none());
        assert!(state.request(true).is_none());
        state.samples()
    };
    let captured = sink.finish().samples;
    assert_eq!(captured.len(), received);
    assert_eq!(captured.len(), INITIAL_WINDOW + until_boundary + TAIL);
    assert!(captured[captured.len() - TAIL..]
        .iter()
        .all(|sample| *sample == 0.6));

    let recovered = dictation::recover(Some(reliable), true, || {
        assert_eq!(captured.len(), received);
        assert_eq!(captured.last(), Some(&0.6));
        Ok(Transcription {
            text: "complete opening middle and final spoken words".into(),
            language: None,
        })
    })
    .unwrap();
    assert_eq!(
        recovered.text,
        "complete opening middle and final spoken words"
    );
}
