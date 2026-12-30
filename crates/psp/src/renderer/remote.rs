//! The renderer with its two parts in two threads. The front is in the thread of the emulator, and
//! the back is in the thread of the GPU. See docs/design.md#renderer-in-two-threads

use super::{
    Error,
    back::Back,
    error::report,
    front::Front,
    order::{Order, Orders},
    target_list::Number,
};
use crate::{
    bounded_queue::Closed,
    long_wait::{self, Progress},
};
use psp_core::{
    fault::Fault,
    graphics_engine::{
        renderer::{Draw, Renderer},
        state::State,
    },
    memory::Memory,
    scanout::Framebuffer,
};
use std::{
    mem,
    ops::Range,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
};

/// A message wakes the other thread, so it has more than one order. The number has no effect on the
/// pixels.
const MOST_ORDERS: usize = 32;

/// Orders with large textures go away earlier, because the limit of the queue does not count the
/// waiting orders. The number also has no effect on the pixels.
const MOST_BYTES: usize = 4 << 20;

/// What the front tells the thread of the GPU.
pub enum Message {
    Orders(Vec<Order>),
    /// The answer has the bytes for the memory. After an error, no answer comes.
    TakeTarget(Number, mpsc::Sender<Vec<u8>>),
}

/// Sends a message with this number of bytes. It waits if there are too many of them.
type Send = Box<dyn Fn(Message, usize) -> Result<(), Closed>>;

/// The front gives its work to a different thread.
pub struct RemoteRenderer {
    front: Front,
    orders: RemoteOrders,
}

/// The part in the thread of the GPU.
pub struct RemoteBack {
    back: Back,
    has_error: Arc<AtomicBool>,
    /// The emulator possibly waits for this thread.
    progress: Arc<Progress>,
}

struct RemoteOrders {
    send: Send,
    waiting: Vec<Order>,
    bytes: usize,
    has_error: Arc<AtomicBool>,
    progress: Arc<Progress>,
}

impl RemoteRenderer {
    /// The two parts must have the same `has_error` and the same `progress`.
    pub fn new(send: Send, has_error: Arc<AtomicBool>, progress: Arc<Progress>) -> Self {
        Self {
            front: Front::new(),
            orders: RemoteOrders {
                send,
                waiting: Vec::new(),
                bytes: 0,
                has_error,
                progress,
            },
        }
    }
}

impl Renderer for RemoteRenderer {
    fn draw(&mut self, draw: &Draw<'_>, state: &State, memory: &mut Memory) -> Result<(), Fault> {
        self.front
            .draw(draw, state, memory, &mut self.orders)
            .map_err(|error| report(&error))
    }

    fn write_back(&mut self, area: &Range<u64>, memory: &mut Memory) -> Result<(), Fault> {
        self.front
            .write_back(area, memory, &mut self.orders)
            .map_err(|error| report(&error))
    }

    fn show(&mut self, picture: &Framebuffer) -> Result<bool, Fault> {
        let is_shown = self.front.show(picture, &mut self.orders);
        // The window comes next, and it needs the picture.
        is_shown
            .and_then(|is_shown| self.orders.send_waiting().map(|()| is_shown))
            .map_err(|error| report(&error))
    }
}

impl RemoteOrders {
    fn send_waiting(&mut self) -> Result<(), Error> {
        if self.has_error.load(Ordering::Relaxed) {
            return Err(Error::NoAnswer);
        }
        if self.waiting.is_empty() {
            return Ok(());
        }
        let orders = mem::take(&mut self.waiting);
        let bytes = mem::take(&mut self.bytes);
        (self.send)(Message::Orders(orders), bytes).map_err(|Closed| Error::NoAnswer)
    }
}

impl Orders for RemoteOrders {
    fn send(&mut self, order: Order) -> Result<(), Error> {
        self.bytes += order.bytes();
        self.waiting.push(order);
        if self.waiting.len() < MOST_ORDERS && self.bytes < MOST_BYTES {
            return Ok(());
        }
        self.send_waiting()
    }

    fn take_target(&mut self, number: Number) -> Result<Vec<u8>, Error> {
        self.send_waiting()?;
        let (answer, bytes) = mpsc::channel();
        (self.send)(Message::TakeTarget(number, answer), 0).map_err(|Closed| Error::NoAnswer)?;
        long_wait::receive(&bytes, &self.progress).map_err(|_| Error::NoAnswer)
    }
}

impl RemoteBack {
    pub fn new(back: Back, has_error: Arc<AtomicBool>, progress: Arc<Progress>) -> Self {
        Self {
            back,
            has_error,
            progress,
        }
    }

    /// After the first error, the pixels can be wrong, so the back does no more work.
    pub fn handle(&mut self, message: Message) {
        if self.has_error.load(Ordering::Relaxed) {
            return;
        }
        if let Err(error) = self.try_to_handle(message) {
            eprintln!("{error}");
            self.has_error.store(true, Ordering::Relaxed);
        }
    }

    fn try_to_handle(&mut self, message: Message) -> Result<(), Error> {
        match message {
            Message::Orders(orders) => {
                for order in orders {
                    self.back.send(order)?;
                    self.progress.add();
                }
            }
            Message::TakeTarget(number, answer) => {
                let bytes = self.back.take_target(number)?;
                // Without a receiver, the emulator does not exist, and nobody needs the bytes.
                drop(answer.send(bytes));
            }
        }
        Ok(())
    }
}
