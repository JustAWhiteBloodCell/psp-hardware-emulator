//! The texture of a draw and its settings, for the shader `texture.glsl`.

use super::{
    Error,
    decoded_textures::DecodedTextures,
    texture::{Contents, Source, Texels},
};
use gpu::{Image, KeptUpload, Kind};
use psp_core::{
    fault::Fault,
    graphics_engine::state::{State, Texture},
    memory::Memory,
};
use sdl3::gpu::Device;
use std::rc::Rc;

/// Bits of the filter for a smaller picture.
const LINEAR: u32 = 1;
const MIXES_LEVELS: u32 = 2;
const USES_LEVELS: u32 = 4;
const MOST_LEVELS: usize = 8;

pub struct Sampling {
    /// Nothing if the draw has no texture.
    pub texture: Option<Rc<Decoded>>,
    pub settings: Settings,
}

/// A texture on the GPU. The renderer keeps it for the next draws.
pub struct Decoded {
    pub image: Image,
    /// The size of the image.
    pub bytes: usize,
    places: [Place; MOST_LEVELS],
}

/// The block in the shader has the same sequence. Each number is 1 or 0 if it is a switch.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Settings {
    effect: i32,
    uses_alpha: i32,
    doubles_color: i32,
    level_mode: i32,
    is_clamped: [i32; 2],
    is_linear: [i32; 2],
    environment: [i32; 3],
    level_bias: i32,
    is_textured: i32,
    has_perspective: i32,
    mixes_levels: i32,
    last_level: i32,
    level_slope: f32,
    unused: [i32; 3],
    levels: [Place; MOST_LEVELS],
}

/// The place of a level in the image.
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Place {
    size: [i32; 2],
    first_line: i32,
    unused: i32,
}

impl Sampling {
    pub fn read(
        device: &Device,
        state: &State,
        memory: &Memory,
        textures: &mut DecodedTextures<Decoded>,
        upload: &mut KeptUpload,
    ) -> Result<Self, Error> {
        let Some(texture) = state.texture().filter(|_| state.clear().is_none()) else {
            return Ok(Self {
                texture: None,
                settings: Settings::default(),
            });
        };
        let contents = read_levels(&texture, state, memory)?;
        let decoded = textures.get(contents, |contents| decode(device, upload, contents))?;
        let settings = Settings {
            has_perspective: (!state.vertex_type().is_through).into(),
            levels: decoded.places,
            ..settings(&texture)
        };
        Ok(Self {
            texture: Some(decoded),
            settings,
        })
    }
}

/// The GE uses only the first level if the filter does not use the others.
fn last_level(texture: &Texture) -> u32 {
    if texture.minify & USES_LEVELS == 0 {
        0
    } else {
        texture.last_level
    }
}

fn read_levels<'a>(
    texture: &Texture,
    state: &'a State,
    memory: &'a Memory,
) -> Result<Vec<Contents<'a>>, Fault> {
    let levels = 0..=last_level(texture);
    let contents = levels.map(|number| {
        let source = Source {
            format: texture.format,
            is_swizzled: texture.is_swizzled,
            level: state.texture_level(number as u8),
            palette: state.palette(),
            palette_level: if texture.has_palette_for_each_level {
                number
            } else {
                0
            },
            colors: state.palette_data(),
        };
        source.read(memory)
    });
    contents.collect()
}

/// Also gives the bytes of the image.
fn decode(
    device: &Device,
    upload: &mut KeptUpload,
    contents: &[Contents<'_>],
) -> Result<(Decoded, usize), Error> {
    let levels: Vec<Texels> = contents.iter().map(Contents::decode).collect();
    let rgba = lines(&levels);
    let decoded = Decoded {
        image: Image::new(device, Kind::Color, width(&levels), height(&levels))?,
        bytes: rgba.len(),
        places: places(&levels),
    };
    decoded.image.upload_with(upload, &rgba)?;
    Ok((decoded, rgba.len()))
}

fn places(levels: &[Texels]) -> [Place; MOST_LEVELS] {
    let mut places = [Place::default(); MOST_LEVELS];
    let mut first_line = 0;
    for (place, level) in places.iter_mut().zip(levels) {
        *place = Place {
            size: [level.width as i32, level.height as i32],
            first_line,
            unused: 0,
        };
        first_line += level.height as i32;
    }
    places
}

/// One image has all levels, one below the other. All its lines have the size of the widest level.
fn lines(levels: &[Texels]) -> Vec<u8> {
    let width = width(levels);
    let mut rgba = Vec::with_capacity((width * height(levels) * 4) as usize);
    for level in levels {
        let unused = (width - level.width) as usize * 4;
        for line in level.rgba.chunks_exact(level.width as usize * 4) {
            rgba.extend_from_slice(line);
            rgba.resize(rgba.len() + unused, 0);
        }
    }
    rgba
}

fn width(levels: &[Texels]) -> u32 {
    levels.iter().map(|level| level.width).max().unwrap_or(0)
}

fn height(levels: &[Texels]) -> u32 {
    levels.iter().map(|level| level.height).sum()
}

fn settings(texture: &Texture) -> Settings {
    let is_linear = [texture.minify & LINEAR, texture.magnify];
    let [red, green, blue, _] = texture.environment_color.to_le_bytes();
    Settings {
        effect: texture.effect as i32,
        uses_alpha: texture.uses_alpha.into(),
        doubles_color: texture.doubles_color.into(),
        level_mode: texture.level_mode as i32,
        is_clamped: [texture.is_clamped.0.into(), texture.is_clamped.1.into()],
        is_linear: is_linear.map(|number| number as i32),
        environment: [red, green, blue].map(i32::from),
        level_bias: texture.level_bias.into(),
        is_textured: 1,
        mixes_levels: i32::from(texture.minify & MIXES_LEVELS != 0),
        last_level: last_level(texture) as i32,
        level_slope: texture.level_slope,
        ..Settings::default()
    }
}
