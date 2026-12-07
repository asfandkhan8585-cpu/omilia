//! Pure guard tests: no OS clipboard, Enigo, or application event loop access.
use super::{clipboard_still_owned, guarded_input};
use std::cell::{Cell, RefCell};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{mpsc, Arc};
use std::thread;
use std::time::Duration;

#[test]
fn cancellation_before_callback_skips_injection_and_returns_none() {
    let checks = Cell::new(0);
    let injected = Cell::new(0);
    let result = guarded_input(
        &|| {
            checks.set(checks.get() + 1);
            false
        },
        || {
            injected.set(injected.get() + 1);
            Ok("must not be injected")
        },
    );
    assert_eq!(result, Ok(None));
    assert_eq!(checks.get(), 1);
    assert_eq!(injected.get(), 0);
}

#[test]
fn cancellation_after_queue_snapshot_is_observed_when_delayed_callback_runs() {
    let valid = Arc::new(AtomicBool::new(true));
    let injected = Arc::new(AtomicUsize::new(0));
    let callback_valid = Arc::clone(&valid);
    let callback_injected = Arc::clone(&injected);
    let (snapshot_tx, snapshot_rx) = mpsc::channel();
    let (resume_tx, resume_rx) = mpsc::channel();
    let callback = thread::spawn(move || {
        snapshot_tx
            .send(callback_valid.load(Ordering::Acquire))
            .unwrap();
        resume_rx.recv_timeout(Duration::from_secs(5)).unwrap();
        guarded_input(&|| callback_valid.load(Ordering::Acquire), || {
            callback_injected.fetch_add(1, Ordering::Relaxed);
            Ok("mock input")
        })
    });
    assert!(snapshot_rx.recv_timeout(Duration::from_secs(5)).unwrap());
    valid.store(false, Ordering::Release);
    resume_tx.send(()).unwrap();
    assert_eq!(callback.join().unwrap(), Ok(None));
    assert_eq!(injected.load(Ordering::Relaxed), 0);
}

#[test]
fn valid_input_invokes_once_and_returns_the_owned_generic_result() {
    let checks = Cell::new(0);
    let injected = Cell::new(0);
    let owned_result = String::from("owned mock result");
    let result = guarded_input(
        &|| {
            checks.set(checks.get() + 1);
            true
        },
        || {
            injected.set(injected.get() + 1);
            Ok(owned_result)
        },
    );
    assert_eq!(result, Ok(Some(String::from("owned mock result"))));
    assert_eq!(checks.get(), 1);
    assert_eq!(injected.get(), 1);
}

#[test]
fn valid_input_invokes_once_and_preserves_the_exact_injection_failure() {
    let injected = Cell::new(0);
    let result = guarded_input::<()>(&|| true, || {
        injected.set(injected.get() + 1);
        Err(String::from("mock input failed: permission denied"))
    });
    assert_eq!(
        result,
        Err(String::from("mock input failed: permission denied"))
    );
    assert_eq!(injected.get(), 1);
}

#[test]
fn clipboard_ownership_requires_an_unchanged_nonzero_sequence() {
    for sequence in [1, 42, u32::MAX] {
        assert!(clipboard_still_owned(sequence, sequence));
    }
    for (published, current) in [
        (0, 0),
        (0, 1),
        (1, 0),
        (42, 43),
        (42, 41),
        (u32::MAX, 1),
        (u32::MAX, 0),
    ] {
        assert!(
            !clipboard_still_owned(published, current),
            "published={published}, current={current}"
        );
    }
}

#[test]
fn newer_copy_after_snapshot_prevents_mock_restore_even_for_identical_text() {
    for newer_copy in ["new user copy", "published transcript"] {
        let published = 100;
        let current = Cell::new(published);
        let contents = RefCell::new(String::from("published transcript"));
        let restores = Cell::new(0);
        assert!(clipboard_still_owned(published, current.get()));
        let queued_restore = || {
            if clipboard_still_owned(published, current.get()) {
                restores.set(restores.get() + 1);
                contents.replace(String::from("original clipboard"));
            }
        };
        // Simulate another copy while restoration is waiting in a mock queue.
        current.set(published + 1);
        contents.replace(String::from(newer_copy));
        queued_restore();
        assert_eq!(*contents.borrow(), newer_copy);
        assert_eq!(restores.get(), 0);
    }
}

#[test]
fn unchanged_sequence_allows_mock_restore_once() {
    let published = 100;
    let contents = RefCell::new(String::from("published transcript"));
    let restores = Cell::new(0);
    if clipboard_still_owned(published, published) {
        restores.set(restores.get() + 1);
        contents.replace(String::from("original clipboard"));
    }
    assert_eq!(*contents.borrow(), "original clipboard");
    assert_eq!(restores.get(), 1);
}

#[test]
fn separately_queued_callbacks_recheck_the_latest_validity_at_execution() {
    let valid = Cell::new(true);
    let checks = Cell::new(0);
    let injected = Cell::new(0);
    let predicate = || {
        checks.set(checks.get() + 1);
        valid.get()
    };
    let first = || {
        guarded_input(&predicate, || {
            injected.set(injected.get() + 1);
            Ok("first callback")
        })
    };
    let second = || {
        guarded_input(&predicate, || {
            injected.set(injected.get() + 1);
            Ok("second callback")
        })
    };
    assert_eq!(checks.get(), 0, "mock queueing must not capture validity");
    assert_eq!(first(), Ok(Some("first callback")));
    valid.set(false);
    assert_eq!(second(), Ok(None));
    assert_eq!(checks.get(), 2);
    assert_eq!(injected.get(), 1);
}
