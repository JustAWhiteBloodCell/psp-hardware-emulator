//! The side of the main thread. See docs/design.md#threads-of-the-program

use super::{Frame, Message, RendererNumber, user::User};
use crate::{
    bounded_queue::{Received, Receiver},
    graphics::Gpu,
    host::{Host, read_signals},
    menu::Status,
    renderer::{back::Back, remote::RemoteBack},
    window::{Picture, Window},
};
use std::{
    collections::HashMap,
    error::Error,
    sync::{Arc, atomic::AtomicBool, mpsc},
    time::{Duration, Instant},
};

/// The menu bar and the end must react also if the emulator is slow. The time is half a frame.
const EVENTS: Duration = Duration::from_millis(8);

pub struct MainThread {
    messages: Receiver<Message>,
    user: Arc<User>,
    backs: HashMap<RendererNumber, RemoteBack>,
    host: Option<Host>,
    /// The emulator waits for the end of the window.
    hold: Option<mpsc::Sender<()>>,
    last_events: Instant,
    /// The last field, because all others use the device.
    gpu: Gpu,
}

impl MainThread {
    /// It has the receiver, so the emulator cannot wait without an end after a panic here.
    pub fn new(messages: Receiver<Message>, user: Arc<User>) -> Self {
        Self {
            messages,
            user,
            backs: HashMap::new(),
            host: None,
            hold: None,
            last_events: Instant::now(),
            gpu: Gpu::default(),
        }
    }

    /// Works until the emulator ends.
    pub fn serve(mut self) {
        loop {
            let rest = EVENTS.saturating_sub(self.last_events.elapsed());
            match self.messages.receive(rest) {
                Received::Item(message) => self.handle(message),
                Received::Nothing => {}
                Received::Closed => return,
            }
            if self.last_events.elapsed() >= EVENTS {
                self.read_events();
            }
        }
    }

    fn handle(&mut self, message: Message) {
        match message {
            Message::AddRenderer(number, has_error, answer) => {
                let result = self.add_renderer(number, has_error);
                reply(&answer, result.map_err(|error| error.to_string()));
            }
            Message::Render(number, message) => {
                if let Some(back) = self.backs.get_mut(&number) {
                    back.handle(message);
                }
            }
            Message::EndRenderer(number) => drop(self.backs.remove(&number)),
            Message::OpenHost(options, answer) => {
                let result = options.open_host(&self.gpu).map(|host| {
                    let uses_gpu = matches!(&host, Host::Window(window, _) if window.uses_gpu());
                    self.host = Some(host);
                    uses_gpu
                });
                reply(&answer, result.map_err(|error| error.to_string()));
            }
            Message::Frame(frame) => self.show_frame(*frame),
            Message::ShowText(text) => self.change_window(|window| window.show_message(&text)),
            Message::ShowSaved => self.change_window(Window::show_saved),
            Message::Hold(picture, answer) => self.start_hold(picture, answer),
        }
    }

    fn add_renderer(
        &mut self,
        number: RendererNumber,
        has_error: Arc<AtomicBool>,
    ) -> Result<(), Box<dyn Error>> {
        let back = Back::with_screen(self.gpu.device()?, self.gpu.screen.clone())?;
        self.backs.insert(
            number,
            RemoteBack::new(back, has_error, self.messages.progress().clone()),
        );
        Ok(())
    }

    fn change_window(&mut self, change: impl FnOnce(&mut Window)) {
        if let Some(Host::Window(window, _)) = &mut self.host {
            change(window);
        }
    }

    fn show_frame(&mut self, frame: Frame) {
        if let Some(Host::Window(window, speaker)) = &mut self.host
            && !window.is_closed()
        {
            speaker.play(&frame.sound, frame.volume);
            window.show_status(frame.status);
            if let Err(error) = window.present(frame.picture) {
                self.user.stop(error.to_string());
            }
        }
        // A picture can need a long time, and the emulator possibly waits for its input.
        self.read_events();
        self.user.add_shown_frame();
    }

    fn start_hold(&mut self, picture: Picture, answer: mpsc::Sender<()>) {
        if let Some(Host::Window(window, speaker)) = &mut self.host {
            speaker.show_warning();
            window.set_picture(picture);
        }
        self.hold = Some(answer);
    }

    fn read_events(&mut self) {
        self.last_events = Instant::now();
        match &mut self.host {
            None => {}
            Some(Host::Signals(events)) => {
                if read_signals(events).is_break() {
                    self.user.end();
                }
            }
            Some(Host::Window(window, _)) => {
                let result = update(window, self.hold.is_some());
                self.user.add_input(window.take_input(), window.take_item());
                if let Err(error) = result {
                    self.user.stop(error.to_string());
                }
                if window.is_closed() {
                    window.hide();
                    self.user.end();
                    if let Some(answer) = self.hold.take() {
                        reply(&answer, ());
                    }
                }
            }
        }
    }
}

impl Drop for MainThread {
    /// The emulator can wait for a frame, also if a panic ends this thread.
    fn drop(&mut self) {
        self.user.end();
    }
}

/// Shows the last picture again if the menu or the window changed. After the run, no frame changes
/// the menu, so this does it.
fn update(window: &mut Window, is_after_run: bool) -> Result<(), Box<dyn Error>> {
    let has_change = window.read_events();
    if is_after_run {
        window.show_status(Status::default());
    }
    if (has_change || is_after_run) && !window.is_closed() {
        window.show_again()?;
    }
    Ok(())
}

/// The emulator possibly ended while it waited.
fn reply<T>(answer: &mpsc::Sender<T>, value: T) {
    drop(answer.send(value));
}
