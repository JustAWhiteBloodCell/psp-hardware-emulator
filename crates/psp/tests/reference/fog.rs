use crate::{
    commands::{Commands, IDENTITY, VIEW},
    geometry::*,
};

const FOG: u32 = 0x1F;
const FOG_END: u32 = 0xCD;
const FOG_COLOR: u32 = 0xCF;

#[test]
fn the_fog_of_a_vertex_uses_the_depth_of_the_view() {
    let view = [1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 2.0, 0.0, 0.0, -5.0];
    let vertex = Vertex {
        position: [0.0, 0.0, 1.0],
        ..Vertex::default()
    };
    let commands = Commands::new()
        .matrix(VIEW, &view)
        .floats(FOG_END, &[5.0, 0.25]);
    let fog = |commands: Commands| transform(&vertex, commands.run().state()).fog;
    assert_eq!(fog(commands.clone().number(FOG, 1)), 128.0);
    assert_eq!(fog(commands), 255.0);
}

/// The sum loses the bits below the last bit of the end, which is 2^-3 here.
#[test]
fn the_fog_has_the_precision_of_the_ge() {
    let level = |depth: f32| {
        let vertex = Vertex {
            position: [0.0, 0.0, depth],
            ..Vertex::default()
        };
        let commands = Commands::new()
            .matrix(VIEW, &IDENTITY)
            .floats(FOG_END, &[-4096.0, 1.0])
            .number(FOG, 1);
        transform(&vertex, commands.run().state()).fog
    };
    assert_eq!(level(4096.125), 32.0);
    let below = f32::from_bits(4096.125_f32.to_bits() - 1);
    assert_eq!(level(below), 0.0);
}

#[test]
fn the_level_has_eight_bits() {
    for (fog, level) in [
        (-1.0, 0),
        (0.0, 0),
        (1.0 / 512.0, 0),
        (1.0 / 256.0, 1),
        (0.5, 128),
        (0.999, 255),
        (1.0, 255),
        (1000.0, 255),
        (f32::INFINITY, 255),
        (f32::NEG_INFINITY, 0),
        (f32::NAN, 255),
        (-f32::NAN, 0),
    ] {
        assert_eq!(fog_level(fog), level, "{fog}");
    }
}

#[test]
fn the_fog_color_replaces_the_color() {
    let commands = Commands::new().number(FOG_COLOR, 0x00_40_FF);
    let without_fog = commands.run();
    assert_eq!(
        add_fog([100, 0, 255], 0, without_fog.state()),
        [100, 0, 255]
    );
    let engine = commands.number(FOG, 1).run();
    let color = |level| add_fog([100, 0, 255], level, engine.state());
    assert_eq!(color(255), [100, 0, 255]);
    assert_eq!(color(0), [255, 64, 0]);
    // Red is (100 * 128 + 255 * 127 + 255) / 256 = 177.5, and the GE ignores the fraction.
    assert_eq!(color(128), [177, 32, 128]);
}
