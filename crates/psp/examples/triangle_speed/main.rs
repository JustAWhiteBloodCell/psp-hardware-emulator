//! Measures blended triangles with the GPU of this computer. It needs no files, and it prints only
//! text. See docs/testing.md#speed-of-blended-triangles

mod scenes;
mod screen;
#[cfg(test)]
#[path = "../../../gpu/tests/images/software_gpu.rs"]
mod software_gpu;

use scenes::Scene;
use screen::Screen;
use sdl3::{
    gpu::{Device, ShaderFormat},
    log::{self, Category, Priority},
};
use std::{error::Error, time::Instant};

const SCENES: [Scene; 3] = [
    Scene::Nets { layers: 1 },
    Scene::Nets { layers: 8 },
    Scene::Small,
];
const COUNTS: [u16; 9] = [1, 2, 4, 8, 16, 32, 64, 1000, 5000];
/// The number of draws for each measurement. The first one is not in the result.
const DRAWS: usize = 12;

struct Measurement {
    milliseconds: f64,
    pixels: Vec<[u8; 4]>,
    triangles: usize,
}

fn main() -> Result<(), Box<dyn Error>> {
    // SDL writes the names of the GPU and of its driver.
    log::set_output_function(|_, _, message| println!("{message}"));
    log::set_log_priority(Category::Gpu, Priority::Info);
    let video = sdl3::init()?.video()?;
    let device = Device::new(&video, ShaderFormat::SPIRV, false)?;
    println!("scene | triangles | a pass for each (ms) | read back (ms) | same pixels");
    for scene in SCENES {
        // A net cannot have less than two triangles in each layer.
        let has_count = |count: &u16| scene.corners(*count).len() / 3 <= usize::from(*count);
        for count in COUNTS.into_iter().filter(has_count) {
            println!("{}", compare(&device, scene, count)?);
        }
    }
    Ok(())
}

/// Draws the scene with the two methods.
fn compare(device: &Device, scene: Scene, count: u16) -> Result<String, Box<dyn Error>> {
    let each = measure(device, scene, count, usize::MAX)?;
    let read = measure(device, scene, count, 0)?;
    let is_same = if each.pixels == read.pixels {
        "yes"
    } else {
        "NO"
    };
    Ok(format!(
        "{} | {} | {:.2} | {:.2} | {is_same}",
        scene.name(),
        each.triangles,
        each.milliseconds,
        read.milliseconds,
    ))
}

/// The time is the median of all draws after the first one.
fn measure(
    device: &Device,
    scene: Scene,
    count: u16,
    fewest_to_read: usize,
) -> Result<Measurement, Box<dyn Error>> {
    let mut screen = Screen::new(device, scene, count, fewest_to_read)?;
    screen.draw()?;
    let mut times = Vec::new();
    for _ in 1..DRAWS {
        let start = Instant::now();
        screen.draw()?;
        times.push(start.elapsed().as_secs_f64() * 1000.0);
    }
    times.sort_by(f64::total_cmp);
    Ok(Measurement {
        milliseconds: times[times.len() / 2],
        pixels: screen.pixels(),
        triangles: screen.triangles,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scene_has_approximately_the_number_of_triangles() {
        for scene in SCENES {
            for count in [16, 1000, 5000] {
                let triangles = scene.corners(count).len() / 3;
                let missing = usize::from(count) - triangles;
                assert!(missing <= usize::from(count) / 10, "{scene:?}: {triangles}");
            }
        }
    }

    #[test]
    fn each_scene_changes_the_picture_and_has_the_same_pixels() {
        software_gpu::run(
            "tests::each_scene_changes_the_picture_and_has_the_same_pixels",
            |device| {
                for scene in SCENES {
                    let [each, read] =
                        [usize::MAX, 0].map(|fewest| measure(device, scene, 32, fewest).unwrap());
                    assert!(each.pixels == read.pixels, "{scene:?}");
                    let is_drawn = each.pixels.iter().any(|pixel| *pixel != [0; 4]);
                    assert!(is_drawn, "{scene:?}");
                }
            },
        );
    }
}
