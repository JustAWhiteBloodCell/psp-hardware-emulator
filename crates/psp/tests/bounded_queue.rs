//! The work in these tests is invented.

use psp::bounded_queue::{Closed, Limits, Received, Receiver, bounded};
use std::{sync::mpsc, thread, time::Duration};

const LIMITS: Limits = Limits {
    items: 3,
    bytes: 100,
};
const LONG: Duration = Duration::from_secs(60);
/// Long enough that a thread without a wait would be complete.
const SHORT: Duration = Duration::from_millis(50);

fn all<T>(receiver: &Receiver<T>) -> Vec<T> {
    let next = || match receiver.receive(LONG) {
        Received::Item(item) => Some(item),
        Received::Nothing | Received::Closed => None,
    };
    std::iter::from_fn(next).collect()
}

/// Sends these bytes and tells after each item that it is in the queue.
fn sent_without_a_receiver(sizes: &'static [usize]) -> usize {
    let (sender, receiver) = bounded(LIMITS);
    let (tell, told) = mpsc::channel();
    let thread = thread::spawn(move || {
        for &size in sizes {
            sender.send(size, size).unwrap();
            tell.send(()).unwrap();
        }
    });
    let mut count = 0;
    while told.recv_timeout(SHORT).is_ok() {
        count += 1;
    }
    assert_eq!(all(&receiver), sizes);
    thread.join().unwrap();
    count
}

#[test]
fn the_items_keep_their_sequence() {
    let (sender, receiver) = bounded(LIMITS);
    let thread = thread::spawn(move || (0..10_000).try_for_each(|item| sender.send(item, 1)));
    assert!(all(&receiver).into_iter().eq(0..10_000));
    assert_eq!(thread.join().unwrap(), Ok(()));
}

#[test]
fn the_sender_waits_at_each_limit() {
    assert_eq!(sent_without_a_receiver(&[1, 1, 1, 1, 1]), 3);
    assert_eq!(sent_without_a_receiver(&[60, 40, 1]), 2);
    assert_eq!(sent_without_a_receiver(&[60, 41]), 1);
}

#[test]
fn an_item_that_is_too_large_waits_for_an_empty_queue() {
    assert_eq!(sent_without_a_receiver(&[500, 1]), 1);
    assert_eq!(sent_without_a_receiver(&[1, 500, 1]), 1);
}

#[test]
fn a_receiver_without_an_item_does_not_wait_too_long() {
    let (_sender, receiver) = bounded::<u8>(LIMITS);
    assert_eq!(receiver.receive(Duration::ZERO), Received::Nothing);
    assert_eq!(receiver.receive(SHORT), Received::Nothing);
}

#[test]
fn the_receiver_gets_all_items_of_a_closed_queue() {
    let (sender, receiver) = bounded(LIMITS);
    sender.send(5, 1).unwrap();
    drop(sender);
    assert_eq!(receiver.receive(LONG), Received::Item(5));
    assert_eq!(receiver.receive(LONG), Received::Closed);
}

#[test]
fn the_end_of_the_receiver_stops_a_waiting_sender() {
    let (sender, receiver) = bounded(LIMITS);
    sender.send((), 500).unwrap();
    let thread = thread::spawn(move || sender.send((), 1));
    thread::sleep(SHORT);
    drop(receiver);
    assert_eq!(thread.join().unwrap(), Err(Closed));
}

/// A thread that waits for an answer must see that no answer comes.
#[test]
fn the_end_of_the_receiver_removes_the_items() {
    let (sender, receiver) = bounded(LIMITS);
    let (answer, waiting) = mpsc::channel::<()>();
    sender.send(answer, 1).unwrap();
    drop(receiver);
    assert!(waiting.recv().is_err());
}
