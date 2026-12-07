use super::*;

fn accept_voiced(state: &mut Incremental, speech_end: usize, text: &str) {
    let request = state
        .request_voiced(false, Some(speech_end), &[])
        .expect("new speech must reach the decoder");
    state.accept(request, text.into(), Duration::from_millis(10));
}

#[test]
fn six_minutes_of_silence_never_decode_or_exhaust_the_preview_budget() {
    let mut state = Incremental::new(true);
    let frame = vec![0.0; RATE / 10];
    for _ in 0..3600 {
        state.push(&frame);
        assert!(state.request_voiced(false, None, &[]).is_none());
        assert!(state.audio.len() <= super::super::activity::CONTEXT);
        assert_eq!(state.offset + state.audio.len(), state.samples());
        assert_eq!(state.result().as_deref(), Some(""));
        assert!(state.recovery.is_none());
    }
    assert!(state.samples() > 5 * 60 * RATE);
    assert!(state.request_voiced(true, None, &[]).is_none());
}

#[test]
fn silence_after_a_complete_utterance_preserves_text_without_more_requests() {
    let mut state = Incremental::new(true);
    state.push(&vec![0.2; RATE]);
    state.push(&vec![0.0; RATE]);
    let activity_end = RATE + super::super::activity::CONTEXT;
    accept_voiced(&mut state, activity_end, "please save the document");
    for _ in 0..800 {
        state.push(&vec![0.0; RATE / 10]);
        assert!(state
            .request_voiced(false, Some(activity_end), &[])
            .is_none());
        assert_eq!(state.result().as_deref(), Some("please save the document"));
        assert_eq!(state.preview(), ("", "please save the document"));
        assert!(state.recovery.is_none());
    }
    assert!(state
        .request_voiced(true, Some(activity_end), &[])
        .is_none());
}

#[test]
fn resumed_quiet_speech_keeps_its_onset_and_appends_after_a_long_pause() {
    let mut state = Incremental::new(true);
    state.push(&vec![0.2; RATE]);
    accept_voiced(&mut state, RATE, "first sentence");
    for _ in 0..800 {
        state.push(&vec![0.0; RATE / 10]);
        assert!(state.request_voiced(false, Some(RATE), &[]).is_none());
    }
    let onset = state.samples();
    state.push(&vec![0.00001; RATE]);
    let end = state.samples();
    let request = state.request_voiced(false, Some(end), &[]).unwrap();
    assert!(request.start <= onset);
    assert_eq!(request.end, end);
    assert_eq!(request.audio.len(), super::super::activity::CONTEXT + RATE);
    assert!(request.audio[super::super::activity::CONTEXT..]
        .iter()
        .all(|sample| *sample == 0.00001));
    state.accept(request, "second sentence".into(), Duration::from_millis(10));
    assert_eq!(
        state.result().as_deref(),
        Some("first sentence second sentence")
    );
}

#[test]
fn quiet_audio_cannot_retire_an_inflight_requests_origin() {
    let mut state = Incremental::new(true);
    state.push(&vec![0.2; RATE]);
    let request = state.request_voiced(false, Some(RATE), &[]).unwrap();
    let original_offset = state.offset;
    let original_decoded = state.decoded_end;
    state.push(&vec![0.0; 3 * RATE]);
    assert!(state.request_voiced(false, Some(RATE), &[]).is_none());
    assert_eq!(state.offset, original_offset);
    assert_eq!(state.decoded_end, original_decoded);
    assert!(state.busy);
    state.accept(request, "first sentence".into(), Duration::from_millis(10));
    assert!(state.request_voiced(true, Some(RATE), &[]).is_none());
    assert_eq!(state.result().as_deref(), Some("first sentence"));
}

#[test]
fn silent_coverage_does_not_certify_a_previous_overlap_mismatch() {
    let mut state = Incremental::new(true);
    state.push(&vec![0.2; INITIAL_WINDOW]);
    accept_voiced(&mut state, INITIAL_WINDOW, "trusted opening final anchor");
    state.push(&vec![0.2; WINDOW - state.audio.len()]);
    let end = state.samples();
    accept_voiced(&mut state, end, "unrelated middle words");
    assert!(state.recovery.is_some());
    for _ in 0..700 {
        state.push(&vec![0.0; RATE / 10]);
        assert!(state.request_voiced(false, Some(end), &[]).is_none());
        assert!(state.result().is_none());
        assert_eq!(state.text(), "trusted opening final anchor");
    }
    assert!(state.request_voiced(true, Some(end), &[]).is_none());
    state.push(&vec![0.2; RATE]);
    let new_end = state.samples();
    assert!(state.request_voiced(false, Some(new_end), &[]).is_some());
}

#[test]
fn a_closed_pause_flushes_the_short_release_tail_before_cadence_budget() {
    let mut state = Incremental::new(true);
    state.push(&vec![0.2; RATE]);
    let initial = state.request_voiced(false, Some(RATE), &[]).unwrap();
    state.accept(initial, "first sentence".into(), Duration::from_millis(10));
    state.push(&vec![0.0; RATE]);
    let end = RATE + super::super::activity::CONTEXT;
    let tail = state
        .request_voiced(false, Some(end), &[])
        .expect("closed speech tail must finish before silence can be acknowledged");
    assert_eq!(tail.end, end);
    state.accept(tail, "first sentence".into(), Duration::from_millis(10));
    for _ in 0..300 {
        state.push(&vec![0.0; RATE / 10]);
        assert!(state.request_voiced(false, Some(end), &[]).is_none());
        assert_eq!(state.result().as_deref(), Some("first sentence"));
    }
}

#[test]
fn preview_input_stops_at_the_activity_tail_while_raw_samples_remain_accounted() {
    let mut state = Incremental::new(true);
    state.push(&vec![0.2; RATE]);
    state.push(&vec![0.0; 9 * RATE]);
    let end = RATE + super::super::activity::CONTEXT;
    let request = state.request_voiced(true, Some(end), &[]).unwrap();
    assert_eq!(request.audio.len(), end);
    assert!(!request.sealed);
    assert_eq!(state.samples(), 10 * RATE);
    state.accept(
        request,
        "only actual words".into(),
        Duration::from_millis(10),
    );
    assert!(state.request_voiced(true, Some(end), &[]).is_none());
    assert_eq!(state.result().as_deref(), Some("only actual words"));
}

#[test]
fn silence_after_a_hard_window_does_not_require_a_new_overlap_join() {
    let mut state = Incremental::new(true);
    state.push(&vec![0.2; INITIAL_WINDOW]);
    accept_voiced(&mut state, INITIAL_WINDOW, "opening second third fourth");
    assert!(state.needs_join);
    state.push(&vec![0.0; RATE]);
    assert!(state
        .request_voiced(false, Some(INITIAL_WINDOW), &[])
        .is_none());
    assert!(!state.needs_join);
    let end = state.samples() + RATE;
    state.push(&vec![0.2; RATE]);
    accept_voiced(&mut state, end, "new sentence");
    assert_eq!(
        state.result().as_deref(),
        Some("opening second third fourth new sentence")
    );
}

#[test]
fn polling_without_new_audio_keeps_the_live_overlap_context() {
    let mut state = Incremental::new(true);
    state.push(&vec![0.2; INITIAL_WINDOW]);
    accept_voiced(&mut state, INITIAL_WINDOW, "opening second third fourth");
    let offset = state.offset;
    let buffered = state.audio.clone();
    for _ in 0..5 {
        assert!(state
            .request_voiced(false, Some(INITIAL_WINDOW), &[])
            .is_none());
        assert_eq!(state.offset, offset);
        assert_eq!(state.audio, buffered);
        assert!(state.needs_join);
    }
    state.push(&vec![0.2; RATE]);
    let end = state.samples();
    accept_voiced(&mut state, end, "second third fourth ending");
    assert_eq!(
        state.result().as_deref(),
        Some("opening second third fourth ending")
    );
}

#[test]
fn a_breath_before_speech_adds_no_words_and_never_forces_recovery() {
    let mut state = Incremental::new(true);
    state.push(&vec![0.2; RATE]);
    accept_voiced(&mut state, RATE, "");
    state.push(&vec![0.0; RATE]);
    assert!(state.request_voiced(false, Some(RATE), &[]).is_none());
    assert!(state.recovery.is_none());
    state.push(&vec![0.2; RATE]);
    let end = state.samples();
    accept_voiced(&mut state, end, "please save the document");
    assert_eq!(state.result().as_deref(), Some("please save the document"));
}

#[test]
fn a_long_voiced_stretch_that_decodes_empty_still_requires_recovery() {
    let mut state = Incremental::new(true);
    state.push(&vec![0.2; 3 * RATE]);
    accept_voiced(&mut state, 3 * RATE, "");
    state.push(&vec![0.0; RATE]);
    assert!(state.request_voiced(false, Some(3 * RATE), &[]).is_none());
    assert!(state.recovery.is_some());
    assert!(state.result().is_none());
}
