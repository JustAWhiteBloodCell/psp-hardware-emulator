//! The texture of a draw and its settings, for the shader `texture.glsl`.

use super::{Error, switches::unsupported, texture::Source};
use gpu::{Image, Kind};
use psp_core::{
    fault::Fault,
    graphics_engine::state::{State, Texture},
    memory::Memory,
};
use sdl3::gpu::Device;

const AUTOMATIC_LEVEL: u32 = 0;
const LEVEL_FROM_SLOPE: u32 = 2;

pub struct Sampling {
    /// Nothing if the draw has no texture.
    pub image: Option<Image>,
    pub settings: Settings,
}

/// The block in the shader has the same sequence. Each number is 1 or 0 if it is a switch.
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub struct Settings {
    effect: i32,
    uses_alpha: i32,
    doubles_color: i32,
    is_level_automatic: i32,
    is_clamped: [i32; 2],
    is_linear: [i32; 2],
    environment: [i32; 3],
    level_bias: i32,
    is_textured: i32,
    has_perspective: i32,
}

impl Sampling {
    pub fn read(device: &Device, state: &State, memory: &Memory) -> Result<Self, Error> {
        let Some(texture) = state.texture().filter(|_| state.clear().is_none()) else {
            return Ok(Self {
                image: None,
                settings: Settings::default(),
            });
        };
        let settings = Settings {
            has_perspective: (!state.vertex_type().is_through).into(),
            ..settings(&texture)?
        };
        let texels = Source {
            format: texture.format,
            is_swizzled: texture.is_swizzled,
            level: state.texture_level(0),
            palette: state.palette(),
            colors: state.palette_data(),
        }
        .read(memory)?;
        let image = Image::new(device, Kind::Color, texels.width, texels.height)?;
        image.upload(&texels.rgba)?;
        Ok(Self {
            image: Some(image),
            settings,
        })
    }
}

fn settings(texture: &Texture) -> Result<Settings, Fault> {
    let is_linear = [texture.minify & 1, texture.magnify];
    if texture.last_level > 0 {
        return Err(unsupported(
            "more than one texture level",
            texture.last_level,
        ));
    }
    if texture.level_mode == LEVEL_FROM_SLOPE && is_linear[0] != is_linear[1] {
        return Err(unsupported("the texture level from the slope", 2));
    }
    let [red, green, blue, _] = texture.environment_color.to_le_bytes();
    Ok(Settings {
        effect: texture.effect as i32,
        uses_alpha: texture.uses_alpha.into(),
        doubles_color: texture.doubles_color.into(),
        is_level_automatic: (texture.level_mode == AUTOMATIC_LEVEL).into(),
        is_clamped: [texture.is_clamped.0.into(), texture.is_clamped.1.into()],
        is_linear: is_linear.map(|number| number as i32),
        environment: [red, green, blue].map(i32::from),
        level_bias: texture.level_bias.into(),
        is_textured: 1,
        has_perspective: 0,
    })
}
