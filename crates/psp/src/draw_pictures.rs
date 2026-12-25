//! Writes the color buffer after each draw of one frame. See docs/design.md#pictures-of-draws

use crate::{
    draw_watch::{DrawWatch, Record},
    ppm, presses,
};
use psp_core::{
    graphics_engine::{renderer::Draw, state::State},
    memory::Memory,
    screen::HEIGHT,
};
use std::{
    fmt,
    fs::{self, File},
    io::{self, Write},
    path::{Path, PathBuf},
};

pub struct DrawPictures {
    folder: PathBuf,
    most_files: usize,
    pictures: Record<Pictures>,
}

#[derive(Default)]
struct Pictures {
    /// The number of draws that changed the buffer.
    changes: usize,
    files: usize,
    /// After an error, there are no more files.
    error: Option<String>,
}

impl DrawPictures {
    pub fn new(folder: PathBuf, frame: &str, most_files: usize) -> Result<Self, String> {
        Ok(Self {
            folder,
            most_files,
            pictures: Record::new(presses::frame("FRAME", frame)?),
        })
    }

    fn add(&self, pictures: &mut Pictures, draw: u64, state: &State, pixels: &[u8]) {
        pictures.changes += 1;
        if pictures.error.is_some() || pictures.files == self.most_files {
            return;
        }
        let file = self.folder.join(format!("draw-{draw:05}.ppm"));
        match self.save(&file, state, pixels) {
            Ok(()) => pictures.files += 1,
            Err(error) => pictures.error = Some(format!("{}: {error}", file.display())),
        }
    }

    /// A file that exists is an error.
    fn save(&self, file: &Path, state: &State, pixels: &[u8]) -> io::Result<()> {
        let buffer = state.color_buffer();
        let size = buffer.format.size();
        let width = buffer.stride as usize;
        let rgb = pixels.chunks_exact(size).flat_map(|pixel| {
            let [red, green, blue, _] = buffer.format.rgba(pixel);
            [red, green, blue]
        });
        let rgb: Vec<u8> = rgb.collect();
        let height = pixels.len() / (width * size);
        fs::create_dir_all(&self.folder)?;
        File::create_new(file)?.write_all(&ppm::encode(&rgb, width, height))
    }
}

impl DrawWatch for DrawPictures {
    fn start_frame(&self, frame: u64) {
        self.pictures.start_frame(frame);
    }

    fn is_on(&self) -> bool {
        self.pictures.is_on()
    }

    /// All lines of the screen, or more if the drawing area is larger. The picture can end earlier, at
    /// the end of the memory.
    fn read(&self, state: &State, memory: &Memory) -> Option<Vec<u8>> {
        let buffer = state.color_buffer();
        let line = buffer.stride as usize * buffer.format.size();
        let last_line = state.scissor().end.1 as usize;
        let lines = (1..=HEIGHT.max(last_line + 1)).rev();
        let mut slices = lines.map(|lines| memory.slice(buffer.address, lines * line));
        slices.find_map(Result::ok).map(<[u8]>::to_vec)
    }

    fn add_draw(&self, _: &Draw<'_>, state: &State, bytes: Option<[Vec<u8>; 2]>) {
        self.pictures.add_draw(|draw, pictures| {
            if let Some([_, new]) = bytes.filter(|[old, new]| old != new) {
                self.add(pictures, draw, state, &new);
            }
        });
    }
}

impl fmt::Display for DrawPictures {
    fn fmt(&self, text: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.pictures.look(|pictures| match &pictures.error {
            Some(error) => writeln!(text, "{error}"),
            None => Ok(()),
        })?;
        self.pictures
            .write(text, "draw pictures", |text, draws, pictures| {
                let Pictures { changes, files, .. } = pictures;
                write!(
                    text,
                    "{draws} draws, {changes} of them changed the buffer, {files} files"
                )?;
                if *files == self.most_files && changes > files {
                    write!(text, ", which is the limit")?;
                }
                Ok(())
            })
    }
}
