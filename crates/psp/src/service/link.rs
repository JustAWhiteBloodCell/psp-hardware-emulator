//! The side of the emulator. See docs/design.md#threads-of-the-program

use super::{Answer, Frame, Message, RendererNumber, user::User};
use crate::{
    bounded_queue::{Closed, Sender},
    host::{Connection, Wishes},
    long_wait,
    menu::Status,
    pace::Pace,
    renderer::remote::RemoteRenderer,
    volume::Volume,
    window::Picture,
    window_options,
};
use psp_core::machine::Machine;
use std::{
    cell::Cell,
    error::Error,
    rc::Rc,
    sync::{Arc, atomic::AtomicBool, mpsc},
    thread,
    time::Instant,
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;

const NO_MAIN_THREAD: &str = "the main thread of the program ended too early";

/// The connection to the main thread. The main thread ends when all copies of it are gone.
pub struct Link {
    messages: Sender<Message>,
    user: Arc<User>,
    renderers: Cell<u64>,
}

/// The renderer in the main thread ends with this value.
struct RemoteEnd {
    link: Rc<Link>,
    number: RendererNumber,
}

/// The window or the signals, which are in the main thread.
pub struct RemoteHost {
    link: Rc<Link>,
    window: Option<RemoteWindow>,
}

struct RemoteWindow {
    uses_gpu: bool,
    start: Instant,
    pace: Pace,
    sent_frames: u64,
}

impl Link {
    pub(super) fn new(messages: Sender<Message>, user: Arc<User>) -> Self {
        Self {
            messages,
            user,
            renderers: Cell::new(0),
        }
    }

    pub fn renderer(self: &Rc<Self>) -> Result<RemoteRenderer> {
        let number = RendererNumber(self.renderers.get());
        self.renderers.set(number.0 + 1);
        let has_error: Arc<AtomicBool> = Arc::default();
        self.ask(|answer| Message::AddRenderer(number, Arc::clone(&has_error), answer))?;
        let end = RemoteEnd {
            link: self.clone(),
            number,
        };
        let progress = self.messages.progress().clone();
        let send = move |message, bytes| {
            // The closure must own the complete value, because its end is a message.
            let end = &end;
            let message = Message::Render(end.number, message);
            end.link.messages.send(message, bytes)
        };
        Ok(RemoteRenderer::new(Box::new(send), has_error, progress))
    }

    pub fn open_host(self: &Rc<Self>, options: window_options::Options) -> Result<RemoteHost> {
        let uses_gpu = self.ask(|answer| Message::OpenHost(options, answer))?;
        let window = options.is_open.then(|| RemoteWindow {
            uses_gpu,
            start: Instant::now(),
            pace: Pace::default(),
            sent_frames: 0,
        });
        Ok(RemoteHost {
            link: self.clone(),
            window,
        })
    }

    /// Returns when the user closed the window.
    fn hold(&self, picture: Picture) -> Result<()> {
        let bytes = picture.bytes();
        let (sender, answer) = mpsc::channel();
        self.send(Message::Hold(picture, sender), bytes)?;
        // This wait is for the user, so it has no warning.
        answer.recv().map_err(|_| NO_MAIN_THREAD)?;
        Ok(self.user.examine()?)
    }

    fn ask<T>(&self, message: impl FnOnce(Answer<T>) -> Message) -> Result<T> {
        let (sender, answer) = mpsc::channel();
        self.send(message(sender), 0)?;
        Ok(long_wait::receive(&answer, self.messages.progress()).map_err(|_| NO_MAIN_THREAD)??)
    }

    fn send(&self, message: Message, bytes: usize) -> Result<()> {
        let sent = self.messages.send(message, bytes);
        Ok(sent.map_err(|Closed| NO_MAIN_THREAD)?)
    }
}

impl Drop for RemoteEnd {
    /// Without a main thread, there is also no renderer.
    fn drop(&mut self) {
        let end = Message::EndRenderer(self.number);
        _ = self.link.messages.send(end, 0);
    }
}

impl RemoteHost {
    fn show(&self, message: Message) {
        // The end of the frame tells about a main thread that ended.
        if self.window.is_some() && self.link.send(message, 0).is_err() {
            eprintln!("warning: {NO_MAIN_THREAD}");
        }
    }
}

impl Connection for RemoteHost {
    fn has_window(&self) -> bool {
        self.window.is_some()
    }

    fn show_message(&mut self, text: &str) {
        self.show(Message::ShowText(text.into()));
    }

    fn show_saved(&mut self) {
        self.show(Message::ShowSaved);
    }

    fn end_frame(&mut self, machine: &mut Machine, status: Status) -> Result<Wishes> {
        if let Some(window) = &mut self.window {
            window.end_frame(&self.link, machine, status)?;
        }
        Ok(self.link.user.take_wishes()?)
    }

    fn hold(&mut self, machine: &Machine) -> Result<()> {
        if self.window.is_none() {
            return Ok(());
        }
        self.link.hold(Picture::from_memory(machine)?)
    }
}

impl RemoteWindow {
    /// The main thread shows the picture after all draws before it. The emulator does not wait for
    /// this, but it is never more than one frame earlier.
    fn end_frame(&mut self, link: &Link, machine: &mut Machine, status: Status) -> Result<()> {
        let frame = Frame {
            volume: Volume::new(machine.sound_levels()),
            sound: machine.take_sound(),
            status,
            picture: Picture::new(machine, self.uses_gpu)?,
        };
        let complete = self.start.elapsed();
        link.user
            .wait_for(self.sent_frames, link.messages.progress());
        let waited = self.start.elapsed().saturating_sub(complete);
        let bytes = frame.bytes();
        link.send(Message::Frame(Box::new(frame)), bytes)?;
        self.sent_frames += 1;
        let now = self.start.elapsed();
        thread::sleep(self.pace.delay_after_wait(now, waited));
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        bounded_queue::{Received, bounded},
        service::LIMITS,
    };
    use std::time::Duration;

    /// The main thread answers after this action.
    fn hold(action: impl FnOnce(&User) + Send) -> std::result::Result<(), String> {
        let (sender, receiver) = bounded(LIMITS);
        let user = Arc::new(User::default());
        let link = Link::new(sender, user.clone());
        thread::scope(|scope| {
            scope.spawn(move || {
                let message = receiver.receive(Duration::from_secs(60));
                let Received::Item(Message::Hold(_, answer)) = message else {
                    panic!("no hold");
                };
                action(&user);
                user.end();
                answer.send(()).unwrap();
            });
            let result = link.hold(Picture::Off);
            result.map_err(|error| error.to_string())
        })
    }

    /// The run ended, so no later frame can give the error.
    #[test]
    fn an_error_of_the_window_after_the_last_frame_is_not_lost() {
        assert_eq!(hold(|_| {}), Ok(()));
        let result = hold(|user| user.stop("no window".into()));
        assert_eq!(result, Err("no window".into()));
    }
}
