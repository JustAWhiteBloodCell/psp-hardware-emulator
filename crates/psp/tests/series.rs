use psp::{boot, ppm, series::Series};
use psp_core::{
    graphics_engine::GraphicsEngine,
    kirk::keys::Keys,
    machine::Machine,
    nand::{IMAGE_SIZE, NandImage},
    screen::{HEIGHT, WIDTH},
};
use std::{
    env, fs,
    num::NonZeroU64,
    ops::ControlFlow,
    path::{Path, PathBuf},
};

/// A folder for one test. It does not exist at the start.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        Self(env::temp_dir().join(format!("psp-series-{name}-{}", std::process::id())))
    }

    fn series(&self, interval: u64) -> Series {
        Series::new(self.0.clone(), NonZeroU64::new(interval).unwrap())
    }

    /// The names in their sorted sequence.
    fn names(&self) -> Vec<String> {
        let Ok(files) = fs::read_dir(&self.0) else {
            return Vec::new();
        };
        let mut names: Vec<_> = files
            .map(|file| file.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        if Path::exists(&self.0) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }
}

/// A picture with one color.
fn gray(value: u8) -> Vec<u8> {
    vec![value; WIDTH * HEIGHT * 3]
}

#[test]
fn it_saves_one_picture_for_each_interval() {
    let folder = Folder::new("interval");
    let mut series = folder.series(4);
    for frame in 1..=12 {
        series.end_frame(|| Ok(Some(gray(frame)))).unwrap();
    }
    let names = [
        "frame-00000004.ppm",
        "frame-00000008.ppm",
        "frame-00000012.ppm",
    ];
    assert_eq!(folder.names(), names);
    let file = fs::read(folder.0.join(names[1])).unwrap();
    assert!(file == ppm::encode(&gray(8), WIDTH, HEIGHT));
    assert_eq!(
        series.to_string(),
        "frames: 12, pictures saved: 3, pictures missing because the scanout was off: 0"
    );
}

#[test]
fn it_counts_the_frames_without_a_picture() {
    let folder = Folder::new("off");
    let mut series = folder.series(1);
    series.end_frame(|| Ok(None)).unwrap();
    series.end_frame(|| Ok(Some(gray(2)))).unwrap();
    assert_eq!(folder.names(), ["frame-00000002.ppm"]);
    assert_eq!(
        series.to_string(),
        "frames: 2, pictures saved: 1, pictures missing because the scanout was off: 1"
    );
}

#[test]
fn it_does_not_overwrite_a_file() {
    let folder = Folder::new("overwrite");
    let mut first = folder.series(1);
    first.end_frame(|| Ok(Some(gray(1)))).unwrap();
    let mut second = folder.series(1);
    let error = second.end_frame(|| Ok(Some(gray(2)))).unwrap_err();
    assert!(error.to_string().contains("frame-00000001.ppm"), "{error}");
    let file = fs::read(folder.0.join("frame-00000001.ppm")).unwrap();
    assert!(file == ppm::encode(&gray(1), WIDTH, HEIGHT));
}

/// A load of a state can go back to an earlier frame.
#[test]
fn it_replaces_only_its_own_files_after_a_load() {
    let folder = Folder::new("load");
    let mut series = folder.series(1);
    for value in 1..=3 {
        series.end_frame(|| Ok(Some(gray(value)))).unwrap();
    }
    series.go_to(1);
    series.end_frame(|| Ok(Some(gray(9)))).unwrap();
    let file = |frame| fs::read(folder.0.join(format!("frame-{frame:08}.ppm"))).unwrap();
    assert!(file(2) == ppm::encode(&gray(9), WIDTH, HEIGHT));
    assert!(file(3) == ppm::encode(&gray(3), WIDTH, HEIGHT));
    assert_eq!(
        series.to_string(),
        "frames: 2, pictures saved: 4, pictures missing because the scanout was off: 0"
    );

    fs::write(folder.0.join("frame-00000008.ppm"), "a different run").unwrap();
    series.go_to(7);
    let error = series.end_frame(|| Ok(Some(gray(1)))).unwrap_err();
    assert!(error.to_string().contains("frame-00000008.ppm"), "{error}");
}

/// The boot ROM has an instruction that is not correct at step 25.
#[test]
fn a_fault_of_the_machine_keeps_the_pictures() {
    let folder = Folder::new("fault");
    let mut series = folder.series(1);
    let mut rom = [0; 0x1000];
    rom[25 * 4..][..4].copy_from_slice(&0x4FFF_FFFF_u32.to_le_bytes());
    let nand = NandImage::new(vec![0xFF; IMAGE_SIZE]).unwrap();
    let keys = Keys::parse("kirk1 = 11111111111111111111111111111111").unwrap();
    let mut machine = Machine::new(rom, nand, keys, GraphicsEngine::default());
    let result = boot::run(
        &mut machine,
        0..100,
        |step| step + 10,
        |_, _| {
            series.end_frame(|| Ok(Some(gray(1))))?;
            Ok(ControlFlow::Continue(()))
        },
    );
    assert!(result.unwrap_err().to_string().contains("25 steps"));
    assert_eq!(folder.names(), ["frame-00000001.ppm", "frame-00000002.ppm"]);
}
