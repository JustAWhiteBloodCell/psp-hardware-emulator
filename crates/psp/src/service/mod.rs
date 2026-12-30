//! The emulator has its own thread. The main thread has SDL, the GPU, the window and the sound, and it
//! does what the emulator tells it. See docs/design.md#threads-of-the-program

mod link;
mod main_thread;
pub mod user;

pub use link::{Link, RemoteHost};

use crate::{
    bounded_queue::{Limits, bounded},
    menu::Status,
    renderer::remote,
    volume::Volume,
    window::Picture,
    window_options,
};
use main_thread::MainThread;
use psp_core::audio::Sound;
use std::{
    io, panic,
    rc::Rc,
    sync::{Arc, atomic::AtomicBool, mpsc},
    thread,
};
use user::User;

/// The memory for the messages stays small, also if the GPU is slow. We selected the numbers ourselves.
const LIMITS: Limits = Limits {
    items: 256,
    bytes: 32 << 20,
};

/// The main thread of Linux has the same size. The usual size of a new thread is smaller.
const STACK: usize = 8 << 20;

/// An error is a text, because an error of SDL cannot go to a different thread.
type Answer<T> = mpsc::Sender<Result<T, String>>;

enum Message {
    /// The two threads share the flag for an error of this renderer.
    AddRenderer(RendererNumber, Arc<AtomicBool>, Answer<()>),
    Render(RendererNumber, remote::Message),
    EndRenderer(RendererNumber),
    /// The answer tells if the GPU draws the window.
    OpenHost(window_options::Options, Answer<bool>),
    Frame(Box<Frame>),
    ShowText(String),
    ShowSaved,
    /// Shows the last picture until the user closes the window. The answer comes after that.
    Hold(Picture, mpsc::Sender<()>),
}

/// The load of a state makes a new renderer, and the old one continues until the load is complete.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
struct RendererNumber(u64);

/// All that the user gets from one frame.
struct Frame {
    sound: Sound,
    volume: Volume,
    status: Status,
    picture: Picture,
}

impl Frame {
    fn bytes(&self) -> usize {
        self.picture.bytes() + size_of_val(self.sound.words.as_slice())
    }
}

/// Runs the emulator in a new thread until its end. The caller must be in the main thread.
pub fn run<T: Send>(emulator: impl FnOnce(Rc<Link>) -> T + Send) -> io::Result<T> {
    let (sender, receiver) = bounded(LIMITS);
    let user = Arc::new(User::default());
    let link_user = user.clone();
    thread::scope(|scope| {
        let thread = thread::Builder::new()
            .name("emulator".into())
            .stack_size(STACK)
            .spawn_scoped(scope, move || {
                emulator(Rc::new(Link::new(sender, link_user)))
            })?;
        MainThread::new(receiver, user).serve();
        Ok(thread
            .join()
            .unwrap_or_else(|panic| panic::resume_unwind(panic)))
    })
}
