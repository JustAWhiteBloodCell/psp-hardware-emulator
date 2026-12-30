//! The warning for a long wait. See docs/design.md#a-gpu-that-does-not-answer

use psp::{
    bounded_queue::{Limits, Received, bounded},
    long_wait::{Progress, receive_with, wait_while_with},
};
use std::{
    cell::Cell,
    sync::{
        Condvar, Mutex,
        mpsc::{self, RecvError},
    },
    thread,
    time::Duration,
};

const LONG: Duration = Duration::from_secs(60);
const SHORT: Duration = Duration::from_millis(1);
const LATER: Duration = Duration::from_millis(100);

#[test]
fn a_late_answer_gives_one_warning_and_still_comes() {
    for (time, expected) in [(LONG, 0), (SHORT, 1)] {
        let (sender, answer) = mpsc::channel();
        let thread = thread::spawn(move || {
            thread::sleep(LATER);
            sender.send(5).unwrap();
        });
        let warnings = Cell::new(0);
        let result = receive_with(&answer, &Progress::default(), time, || {
            warnings.set(warnings.get() + 1);
        });
        assert_eq!((result, warnings.get()), (Ok(5), expected));
        thread.join().unwrap();
    }
}

#[test]
fn the_end_of_the_other_thread_is_no_long_wait() {
    let (sender, answer) = mpsc::channel::<u32>();
    drop(sender);
    let result = receive_with(&answer, &Progress::default(), LONG, || {
        panic!("there is no wait")
    });
    assert_eq!(result, Err(RecvError));
}

#[test]
fn a_late_change_gives_one_warning() {
    for (time, expected) in [(LONG, 0), (SHORT, 1)] {
        let (is_ready, changed) = (Mutex::new(false), Condvar::new());
        let warnings = Cell::new(0);
        thread::scope(|scope| {
            scope.spawn(|| {
                thread::sleep(LATER);
                *is_ready.lock().unwrap() = true;
                changed.notify_all();
            });
            let tell = || warnings.set(warnings.get() + 1);
            let contents = is_ready.lock().unwrap();
            let contents = wait_while_with(
                &changed,
                contents,
                |ready| !*ready,
                &Progress::default(),
                time,
                tell,
            );
            assert!(*contents);
        });
        assert_eq!(warnings.get(), expected);
    }
}

/// Each wait has at least 1 s, and one step of its work is much shorter than the period.
#[test]
fn a_slow_thread_that_completes_work_gives_no_warning() {
    let (step, period) = (Duration::from_millis(5), Duration::from_millis(500));
    let is_slow = |progress: &Progress| {
        for _ in 0..200 {
            thread::sleep(step);
            progress.add();
        }
    };
    let no_warning = || panic!("the other thread completes work");
    let progress = Progress::default();
    let (sender, answer) = mpsc::channel();
    thread::scope(|scope| {
        scope.spawn(|| {
            is_slow(&progress);
            sender.send(5).unwrap();
        });
        let result = receive_with(&answer, &progress, period, no_warning);
        assert_eq!(result, Ok(5));
    });
    let (is_ready, changed) = (Mutex::new(false), Condvar::new());
    thread::scope(|scope| {
        scope.spawn(|| {
            is_slow(&progress);
            *is_ready.lock().unwrap() = true;
            changed.notify_all();
        });
        let contents = is_ready.lock().unwrap();
        let is_early = |ready: &mut bool| !*ready;
        drop(wait_while_with(
            &changed, contents, is_early, &progress, period, no_warning,
        ));
    });
}

/// The work before the wait is no progress in the wait.
#[test]
fn a_thread_that_stops_after_some_work_gives_one_warning() {
    let progress = Progress::default();
    progress.add();
    let warnings = Cell::new(0);
    let (sender, answer) = mpsc::channel();
    thread::scope(|scope| {
        scope.spawn(|| {
            progress.add();
            thread::sleep(20 * LATER);
            sender.send(5).unwrap();
        });
        let tell = || warnings.set(warnings.get() + 1);
        let result = receive_with(&answer, &progress, LATER, tell);
        assert_eq!((result, warnings.get()), (Ok(5), 1));
    });
}

#[test]
fn only_a_received_item_is_progress_of_a_queue() {
    let (sender, receiver) = bounded(Limits { items: 9, bytes: 9 });
    let is_equal = |sum: u64| assert_eq!(sender.progress().count(), sum);
    is_equal(0);
    sender.send(1, 1).unwrap();
    is_equal(0);
    assert_eq!(receiver.receive(SHORT), Received::Item(1));
    is_equal(1);
    assert_eq!(receiver.receive(SHORT), Received::Nothing);
    is_equal(1);
}
