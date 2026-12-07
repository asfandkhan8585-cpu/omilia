use super::*;

fn trusted_state() -> Incremental {
    let mut state = Incremental::new(true);
    state.push(&vec![0.2; RATE]);
    let request = state.request(false).unwrap();
    state.accept(
        request,
        "trusted opening words".into(),
        Duration::from_millis(10),
    );
    state
}

#[test]
fn a_preview_error_keeps_trusted_text_and_allows_later_new_audio() {
    let mut state = trusted_state();
    state.push(&vec![0.3; RATE]);
    let failed = state.request(false).unwrap();
    let failed_end = failed.end;
    state.reject(failed);
    assert!(!state.busy);
    assert!(!state.failed());
    assert_eq!(state.decoded_end, failed_end);
    assert_eq!(state.text(), "trusted opening words");
    assert!(
        state.result().is_none(),
        "a gap still needs complete raw recovery"
    );
    assert!(
        state.request(false).is_none(),
        "never spin on the failed audio"
    );
    state.push(&vec![0.4; 2 * RATE]);
    let next = state
        .request(false)
        .expect("later speech must still get a preview");
    assert!(next.end > failed_end);
    state.accept(
        next,
        "later words are visible".into(),
        Duration::from_millis(10),
    );
    assert_eq!(state.preview(), ("", "later words are visible"));
    assert_eq!(state.text(), "trusted opening words");
    assert!(state.result().is_none());
}

#[test]
fn an_error_on_a_full_window_retires_audio_and_cannot_starve_future_windows() {
    let mut state = Incremental::new(true);
    state.push(&vec![0.2; INITIAL_WINDOW]);
    let failed = state.request(false).unwrap();
    assert!(failed.sealed);
    state.reject(failed);
    assert_eq!(state.audio.len(), OVERLAP);
    assert_eq!(state.offset + state.audio.len(), state.samples());
    assert!(state.request(false).is_none());
    state.push(&vec![0.3; 2 * RATE]);
    let later = state
        .request(false)
        .expect("a full failed window must not freeze previews");
    assert_eq!(later.end, state.samples());
}

#[test]
fn a_tiny_failed_request_never_subtracts_a_larger_overlap() {
    let mut state = Incremental::new(true);
    state.push(&vec![0.00001; RATE / 10]);
    let failed = state.request(true).unwrap();
    state.reject(failed);
    assert!(!state.failed());
    assert!(!state.busy);
    assert_eq!(state.offset + state.audio.len(), state.samples());
    assert!(state.audio.len() <= RATE / 10);
    assert!(
        state.request(true).is_none(),
        "release must use raw recovery after a failure"
    );
    state.push(&vec![0.00001; 2 * RATE]);
    assert!(state.request(false).is_some());
}

#[test]
fn a_late_error_after_backlog_resync_cannot_retire_the_new_origin() {
    let mut state = trusted_state();
    state.push(&vec![0.2; RATE]);
    let old = state.request(false).unwrap();
    state.push(&vec![0.3; MAX_PENDING]);
    let offset = state.offset;
    let audio = state.audio.clone();
    let decoded = state.decoded_end;
    assert!(offset > old.start);
    state.reject(old);
    assert_eq!(state.offset, offset);
    assert_eq!(state.audio, audio);
    assert_eq!(state.decoded_end, decoded);
    assert!(!state.busy);
    assert!(!state.failed());
    assert!(state.request(false).is_some());
}

#[test]
fn repeated_errors_and_later_previews_stay_bounded_without_certifying_a_gap() {
    let mut state = trusted_state();
    for _ in 0..24 {
        let additional = state.window.saturating_sub(state.audio.len()).max(2 * RATE);
        state.push(&vec![0.2; additional]);
        let failed = state.request(false).unwrap();
        state.reject(failed);
        assert!(state.audio.len() <= OVERLAP);
        assert_eq!(state.offset + state.audio.len(), state.samples());
        assert!(!state.failed());
        assert!(!state.busy);
        assert_eq!(state.text(), "trusted opening words");
        assert!(state.result().is_none());
    }
    assert!(state.samples() > 5 * 60 * RATE);
    assert!(state.request(true).is_none());
    state.push(&vec![0.3; 2 * RATE]);
    let later = state.request(false).unwrap();
    state.accept(
        later,
        "the microphone kept recording".into(),
        Duration::from_millis(10),
    );
    assert_eq!(state.preview(), ("", "the microphone kept recording"));
    assert!(state.result().is_none());
}

#[test]
fn a_closed_pause_failure_does_not_reintroduce_a_spurious_overlap() {
    let mut state = Incremental::new(true);
    state.push(&vec![0.2; 3 * RATE]);
    state.push(&vec![0.0; RATE / 2]);
    state.push(&vec![0.2; RATE]);
    let failed = state.request(false).unwrap();
    assert!(failed.pause_cut);
    let end = failed.end;
    state.reject(failed);
    assert_eq!(state.offset, end);
    assert!(!state.needs_join);
    state.push(&vec![0.3; 2 * RATE]);
    assert!(state.request(false).is_some());
    assert!(state.result().is_none());
}

/// This supplies a model result; it does not claim real TTS/ASR phrase coverage.
#[test]
fn a_voiced_thank_you_model_result_is_preserved_through_following_silence() {
    let mut state = Incremental::new(true);
    state.push(&vec![0.2; RATE]);
    let request = state.request_voiced(false, Some(RATE), &[]).unwrap();
    state.accept(request, "Thank you.".into(), Duration::from_millis(10));
    assert_eq!(state.result().as_deref(), Some("Thank you."));
    state.push(&vec![0.0; 2 * RATE]);
    assert!(state.request_voiced(false, Some(RATE), &[]).is_none());
    assert_eq!(state.result().as_deref(), Some("Thank you."));
    assert_eq!(state.preview(), ("", "Thank you."));
}
