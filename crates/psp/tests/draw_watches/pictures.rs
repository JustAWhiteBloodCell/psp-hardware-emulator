//! Writes the color buffer after each draw.

use crate::bench::{Bench, GREEN, LEFT, MIDDLE, RED, RIGHT, STRIDE};
use psp::draw_pictures::DrawPictures;
use std::{
    env, fs,
    path::{Path, PathBuf},
};

/// A folder for one test. It does not exist at the start.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        Self(env::temp_dir().join(format!("psp-draws-{name}-{}", std::process::id())))
    }

    /// Watches frame 2.
    fn bench(&self, most_files: usize) -> Bench {
        let pictures = DrawPictures::new(self.0.clone(), "2", most_files);
        Bench::new(pictures.unwrap())
    }

    /// The names in their sorted sequence.
    fn names(&self) -> Vec<String> {
        let Ok(files) = fs::read_dir(&self.0) else {
            return Vec::new();
        };
        let names = files.map(|file| file.unwrap().file_name().into_string().unwrap());
        let mut names: Vec<_> = names.collect();
        names.sort();
        names
    }

    fn pixel(&self, name: &str, x: usize, y: usize) -> [u8; 3] {
        let file = fs::read(self.0.join(name)).unwrap();
        let rgb = file.strip_prefix(b"P6\n512 272\n255\n").unwrap();
        assert_eq!(rgb.len(), 512 * 272 * 3);
        let at = (y * STRIDE as usize + x) * 3;
        rgb[at..at + 3].try_into().unwrap()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        if Path::exists(&self.0) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
}

#[test]
fn each_draw_of_the_frame_has_a_picture() {
    let folder = Folder::new("each");
    let mut bench = folder.bench(9);
    bench.draw(1, &[LEFT]);
    bench.draw(2, &[MIDDLE, RIGHT]);
    bench.draw(3, &[LEFT]);
    assert_eq!(folder.names(), ["draw-00001.ppm", "draw-00002.ppm"]);
    let pixels = |name| [folder.pixel(name, 1, 1), folder.pixel(name, 19, 7)];
    let [red, green, blue] = [[255, 0, 0], [0, 255, 0], [0, 0, 255]];
    assert_eq!(pixels("draw-00001.ppm"), [red, green]);
    assert_eq!(pixels("draw-00002.ppm"), [red, blue]);
    let expected = "draw pictures in frame 2: 2 draws, 2 of them changed the buffer, 2 files";
    assert_eq!(bench.report(), [expected]);
}

#[test]
fn a_draw_that_changes_nothing_has_no_picture() {
    let folder = Folder::new("nothing");
    let mut bench = folder.bench(9);
    bench.draw(2, &[LEFT, LEFT, MIDDLE]);
    assert_eq!(folder.names(), ["draw-00001.ppm", "draw-00003.ppm"]);
}

#[test]
fn the_number_of_files_has_a_limit() {
    let folder = Folder::new("limit");
    let mut bench = folder.bench(1);
    bench.draw(2, &[LEFT, MIDDLE, RIGHT]);
    assert_eq!(folder.names(), ["draw-00001.ppm"]);
    let expected = "draw pictures in frame 2: 3 draws, 3 of them changed the buffer, 1 files, \
                    which is the limit";
    assert_eq!(bench.report(), [expected]);
}

#[test]
fn a_file_of_a_different_run_stays() {
    let folder = Folder::new("old");
    fs::create_dir(&folder.0).unwrap();
    let old = folder.0.join("draw-00001.ppm");
    fs::write(&old, "old").unwrap();
    let mut bench = folder.bench(9);
    bench.draw(2, &[LEFT, MIDDLE]);
    assert_eq!(fs::read(&old).unwrap(), b"old");
    assert_eq!(
        folder.names(),
        ["draw-00001.ppm"],
        "no files after the error"
    );
    let report = bench.report();
    assert_eq!(report.len(), 2, "{report:?}");
    assert!(report[0].contains("draw-00001.ppm: "), "{report:?}");
}

#[test]
fn a_frame_without_pictures_gives_a_text() {
    let folder = Folder::new("none");
    let mut bench = folder.bench(9);
    bench.draw(1, &[LEFT]);
    let expected = "draw pictures in frame 2: this frame did not run";
    assert_eq!(bench.report(), [expected]);
    bench.watch.start_frame(2);
    let expected = "draw pictures in frame 2: there was no draw";
    assert_eq!(bench.report(), [expected]);
    assert_eq!(folder.names(), [""; 0]);
}

/// The last pixel of the memory is not in the picture if the buffer starts near the end.
#[test]
fn a_picture_ends_at_the_end_of_the_memory() {
    let folder = Folder::new("end");
    let mut bench = folder.bench(9);
    let lines = 20;
    bench.colors = 0x0420_0000 - lines * STRIDE * 4;
    bench.draw(2, &[([0, 0], [4, 4], RED), ([2, 2], [6, 6], GREEN)]);
    let file = fs::read(folder.0.join("draw-00002.ppm")).unwrap();
    assert!(file.starts_with(b"P6\n512 20\n255\n"));
}

#[test]
fn an_error_names_the_frame() {
    let error = DrawPictures::new(PathBuf::new(), "0", 1).err().unwrap();
    assert!(error.contains("FRAME is 0"), "{error}");
}
