//! The renderer in two threads gives the same bytes as in one thread, also if one of the threads is
//! slow. See docs/design.md#renderer-in-two-threads

use crate::{
    bench::{Bench, shared_programs},
    kept_targets::{random_step, store_random_data},
    model::{Random, with_depths},
    software_gpu,
};
use psp::{
    bounded_queue::{Limits, Received, Receiver, bounded},
    renderer::{
        back::Back,
        remote::{Message, RemoteBack, RemoteRenderer},
        screen_image::ScreenImage,
    },
};
use psp_core::{fault::Fault, graphics_engine::renderer::Renderer};
use sdl3::gpu::Device;
use std::{
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

const STEPS: u32 = 20;
const LONG: Duration = Duration::from_secs(60);
/// Small, so the emulator often waits.
const LIMITS: Limits = Limits {
    items: 2,
    bytes: 0x2000,
};

/// Sleeps before some of the works. `most` is the longest time in units of 100 microseconds.
struct Delays {
    random: Random,
    most: u32,
}

impl Delays {
    fn sleep(&mut self) {
        let time = self.random.below(4 * self.most + 1);
        if time < self.most {
            thread::sleep(Duration::from_micros(100) * time);
        }
    }
}

fn run_lists<R: Renderer + 'static>(bench: Bench<R>, seed: u32, mut delays: Delays) -> Vec<u8> {
    let mut bench = with_depths(bench);
    store_random_data(&mut bench, seed);
    let mut random = Random(seed);
    for _ in 0..STEPS {
        delays.sleep();
        random_step(&mut random)(&mut bench);
    }
    bench.save()
}

fn serve(
    device: &Device,
    messages: &Receiver<Message>,
    has_error: Arc<AtomicBool>,
    seed: u32,
    most: u32,
) {
    let (geometry, pipelines) = shared_programs(device);
    let back = Back::new(device.clone(), geometry, pipelines).unwrap();
    let mut back = RemoteBack::new(back, has_error, messages.progress().clone());
    let mut delays = Delays {
        random: Random(seed),
        most,
    };
    while let Received::Item(message) = messages.receive(LONG) {
        delays.sleep();
        back.handle(message);
    }
}

/// The delays are for the emulator and for the back.
fn run_in_two_threads(device: &Device, seed: u32, [emulator, back]: [u32; 2]) -> Vec<u8> {
    let (sender, receiver) = bounded(LIMITS);
    let has_error = Arc::new(AtomicBool::new(false));
    let front_error = has_error.clone();
    let progress = receiver.progress().clone();
    let thread = thread::spawn(move || {
        let send = move |message, bytes| sender.send(message, bytes);
        let renderer = RemoteRenderer::new(Box::new(send), front_error, progress);
        let delays = Delays {
            random: Random(seed + 1),
            most: emulator,
        };
        let bench = Bench::with_renderer(renderer, Rc::new(ScreenImage::default()));
        run_lists(bench, seed, delays)
    });
    serve(device, &receiver, has_error, seed + 2, back);
    thread.join().unwrap()
}

#[test]
fn two_threads_give_the_same_bytes_as_one() {
    software_gpu::run(
        "two_threads::two_threads_give_the_same_bytes_as_one",
        |device| {
            for seed in 1..=10 {
                let none = Delays {
                    random: Random(1),
                    most: 0,
                };
                let expected = run_lists(Bench::new(device), seed, none);
                for delays in [[0, 0], [20, 0], [0, 20], [20, 20]] {
                    let bytes = run_in_two_threads(device, seed, delays);
                    assert_eq!(bytes.len(), expected.len());
                    let pairs = bytes.iter().zip(&expected);
                    let different = pairs.filter(|(a, b)| a != b).count();
                    assert_eq!(different, 0, "seed {seed}, delays {delays:?}");
                }
            }
        },
    );
}

/// The renderer needs no GPU for this.
fn remote_bench(has_error: &Arc<AtomicBool>) -> (Bench<RemoteRenderer>, Receiver<Message>) {
    let (sender, receiver) = bounded(Limits {
        items: 1000,
        bytes: 1 << 30,
    });
    let send = move |message, bytes| sender.send(message, bytes);
    let renderer = RemoteRenderer::new(
        Box::new(send),
        has_error.clone(),
        receiver.progress().clone(),
    );
    let bench = Bench::with_renderer(renderer, Rc::new(ScreenImage::default()));
    (bench, receiver)
}

/// Draws and then reads the pixels.
fn draw(bench: &mut Bench<RemoteRenderer>) -> Result<(), Fault> {
    let corners = [(0, 0, 7), (16, 16, 7)];
    bench.draw(&[], crate::bench::RECTANGLES, &corners)
}

#[test]
fn an_error_of_the_gpu_stops_the_emulator() {
    let has_error = Arc::default();
    let (mut bench, _receiver) = remote_bench(&has_error);
    has_error.store(true, Ordering::Relaxed);
    assert_eq!(draw(&mut bench), Err(Fault::Renderer));
}

#[test]
fn the_end_of_the_other_thread_stops_the_emulator() {
    let (mut bench, receiver) = remote_bench(&Arc::default());
    drop(receiver);
    assert_eq!(draw(&mut bench), Err(Fault::Renderer));
}

/// The memory still has the old pixels, so no later save can succeed.
#[test]
fn each_save_after_an_error_of_the_gpu_fails() {
    let has_error = Arc::default();
    let (mut bench, _receiver) = remote_bench(&has_error);
    bench.store(0x0800_2000, &[7, 0, 0, 7, 16 << 16 | 16, 0]);
    let draw = [0x0100_2000, crate::bench::RECTANGLES | 2];
    bench.run_without_a_reader(&draw).unwrap();
    has_error.store(true, Ordering::Relaxed);
    let results = [(); 3].map(|()| bench.try_to_write_all());
    assert_eq!(results, [Err(Fault::Renderer); 3]);
}

/// 32 orders with large textures must not wait for each other.
#[test]
fn orders_with_many_bytes_go_away_early() {
    let (mut bench, receiver) = remote_bench(&Arc::default());
    let corners = [(0, 0, (0, 0, 7)), (16, 16, (16, 16, 7))];
    bench.store_textured(&corners);
    for texture in 0..5 {
        // The renderer keeps equal textures only one time.
        bench.store(0x0820_0000 + (texture << 20), &[texture]);
        let commands = [
            0x1280_011E,
            0xA020_0000 + (texture << 20),
            0xA808_0200, // the stride is 512
            0xB800_0909, // 512 x 512 texels
            0x1E00_0001,
            0xC200_0000,
            0xC300_0003, // 32 bits for each texel
            0x0100_2000,
            crate::bench::RECTANGLES | 2,
        ];
        bench.run_without_a_reader(&commands).unwrap();
    }
    let message = receiver.receive(Duration::ZERO);
    assert!(matches!(message, Received::Item(Message::Orders(_))));
}
